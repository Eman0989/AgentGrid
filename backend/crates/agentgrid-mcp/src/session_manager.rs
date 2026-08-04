//! Persistent stdio MCP session ownership.

use std::{
    collections::{BTreeSet, HashMap},
    sync::Arc,
    time::Duration,
};

use rmcp::{
    RoleClient, ServiceExt, model::CallToolRequestParams, service::RunningService,
    transport::TokioChildProcess,
};
use serde_json::{Map, Value};
use tokio::{process::Command, sync::Mutex, time::timeout};

use crate::{
    DiscoveredTool, McpCallOutcome, McpDispatchError, StdioServerConfig, ToolCallRequest,
    configure_child_process_environment,
    secrets::{resolve_secret_environment, validate_secret_refs},
};

#[derive(Debug, Clone, PartialEq, Eq)]
struct SessionFingerprint {
    configuration: StdioServerConfig,
    secret_refs: Vec<String>,
}

impl SessionFingerprint {
    fn new(configuration: StdioServerConfig, secret_refs: Vec<String>) -> Self {
        Self {
            configuration,
            secret_refs,
        }
    }
}

#[derive(Debug)]
struct ActiveStdioSession {
    fingerprint: SessionFingerprint,
    service: RunningService<RoleClient, ()>,
}

type SharedSession = Arc<Mutex<Option<ActiveStdioSession>>>;

/// Owns reusable stdio MCP sessions by database server identifier.
///
/// Operations for one MCP server are serialized during this initial
/// implementation. Different servers may still execute concurrently.
#[derive(Debug, Clone, Default)]
pub struct StdioSessionManager {
    sessions: Arc<Mutex<HashMap<i64, SharedSession>>>,
}

impl StdioSessionManager {
    /// Creates an empty session manager.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of active stdio MCP sessions.
    pub async fn session_count(&self) -> usize {
        let sessions = self
            .sessions
            .lock()
            .await
            .values()
            .cloned()
            .collect::<Vec<_>>();

        let mut active_count = 0;

        for session in sessions {
            if session.lock().await.is_some() {
                active_count += 1;
            }
        }

        active_count
    }

    /// Calls one tool through a reusable stdio MCP session.
    ///
    /// Failed or timed-out calls are never retried automatically because
    /// the remote tool may already have performed a side effect.
    pub async fn call_tool(
        &self,
        server_id: i64,
        configuration: &Value,
        secret_refs: &Value,
        request: &ToolCallRequest,
    ) -> Result<McpCallOutcome, McpDispatchError> {
        let configuration = StdioServerConfig::from_value(configuration)?;
        let secret_names = validate_secret_refs(secret_refs)?;

        let fingerprint = SessionFingerprint::new(configuration.clone(), secret_names);

        let operation_timeout = Duration::from_millis(configuration.timeout_ms);

        let session = self.session_slot(server_id).await;
        let mut session = session.lock().await;

        prepare_session(&mut session, fingerprint, &configuration, secret_refs).await?;

        let peer = session
            .as_ref()
            .ok_or_else(|| {
                McpDispatchError::Initialize("persistent MCP session was not created".to_owned())
            })?
            .service
            .peer()
            .clone();

        let parameters = CallToolRequestParams::new(request.name.clone())
            .with_arguments(request.arguments.clone());

        let call_result = timeout(operation_timeout, peer.call_tool(parameters)).await;

        let result = match call_result {
            Err(_) => {
                discard_active_session(&mut session).await;

                return Err(McpDispatchError::Timeout {
                    stage: "tool call",
                    timeout_ms: configuration.timeout_ms,
                });
            }
            Ok(Err(error)) => {
                if peer.is_transport_closed() {
                    discard_active_session(&mut session).await;
                }

                return Err(McpDispatchError::Call(error.to_string()));
            }
            Ok(Ok(result)) => result,
        };

        let is_error = result.is_error.unwrap_or(false);

        let output = serde_json::to_value(&result)
            .map_err(|error| McpDispatchError::Serialize(error.to_string()))?;

        Ok(McpCallOutcome { output, is_error })
    }

    /// Discovers tools through a reusable stdio MCP session.
    pub async fn discover_tools(
        &self,
        server_id: i64,
        configuration: &Value,
        secret_refs: &Value,
    ) -> Result<Vec<DiscoveredTool>, McpDispatchError> {
        let configuration = StdioServerConfig::from_value(configuration)?;
        let secret_names = validate_secret_refs(secret_refs)?;

        let fingerprint = SessionFingerprint::new(configuration.clone(), secret_names);

        let operation_timeout = Duration::from_millis(configuration.timeout_ms);

        let session = self.session_slot(server_id).await;
        let mut session = session.lock().await;

        prepare_session(&mut session, fingerprint, &configuration, secret_refs).await?;

        let peer = session
            .as_ref()
            .ok_or_else(|| {
                McpDispatchError::Initialize("persistent MCP session was not created".to_owned())
            })?
            .service
            .peer()
            .clone();

        let list_result = timeout(operation_timeout, peer.list_all_tools()).await;

        let tools = match list_result {
            Err(_) => {
                discard_active_session(&mut session).await;

                return Err(McpDispatchError::Timeout {
                    stage: "tool discovery",
                    timeout_ms: configuration.timeout_ms,
                });
            }
            Ok(Err(error)) => {
                if peer.is_transport_closed() {
                    discard_active_session(&mut session).await;
                }

                return Err(McpDispatchError::List(error.to_string()));
            }
            Ok(Ok(tools)) => tools,
        };

        convert_discovered_tools(tools)
    }

    /// Removes and gracefully closes one server session.
    ///
    /// Returns `true` when a tracked session slot existed.
    pub async fn invalidate(&self, server_id: i64) -> Result<bool, McpDispatchError> {
        let session = self.sessions.lock().await.remove(&server_id);

        let Some(session) = session else {
            return Ok(false);
        };

        close_session(session).await?;

        Ok(true)
    }

    /// Removes and gracefully closes every tracked session.
    ///
    /// Returns the number of session slots removed.
    pub async fn shutdown_all(&self) -> Result<usize, McpDispatchError> {
        let sessions = {
            let mut sessions = self.sessions.lock().await;

            sessions
                .drain()
                .map(|(_, session)| session)
                .collect::<Vec<_>>()
        };

        let session_count = sessions.len();
        let mut first_error = None;

        for session in sessions {
            match close_session(session).await {
                Ok(()) => {}
                Err(error) if first_error.is_none() => {
                    first_error = Some(error);
                }
                Err(_) => {}
            }
        }

        match first_error {
            Some(error) => Err(error),
            None => Ok(session_count),
        }
    }

    async fn session_slot(&self, server_id: i64) -> SharedSession {
        let mut sessions = self.sessions.lock().await;

        Arc::clone(
            sessions
                .entry(server_id)
                .or_insert_with(|| Arc::new(Mutex::new(None))),
        )
    }
}

async fn prepare_session(
    session: &mut Option<ActiveStdioSession>,
    fingerprint: SessionFingerprint,
    configuration: &StdioServerConfig,
    secret_refs: &Value,
) -> Result<(), McpDispatchError> {
    let requires_replacement = match session.as_ref() {
        Some(active) => {
            active.fingerprint != fingerprint
                || active.service.is_closed()
                || active.service.peer().is_transport_closed()
        }
        None => false,
    };

    if requires_replacement {
        close_active_session(session).await?;
    }

    if session.is_none() {
        let service = start_stdio_session(configuration, secret_refs).await?;

        *session = Some(ActiveStdioSession {
            fingerprint,
            service,
        });
    }

    Ok(())
}

async fn start_stdio_session(
    configuration: &StdioServerConfig,
    secret_refs: &Value,
) -> Result<RunningService<RoleClient, ()>, McpDispatchError> {
    let secret_environment = resolve_secret_environment(secret_refs, &configuration.env)?;

    let operation_timeout = Duration::from_millis(configuration.timeout_ms);

    let mut command = Command::new(&configuration.command);

    command.args(&configuration.args);

    configure_child_process_environment(&mut command, &configuration.env, &secret_environment);

    if let Some(cwd) = &configuration.cwd {
        command.current_dir(cwd);
    }

    let transport = TokioChildProcess::new(command)
        .map_err(|error| McpDispatchError::Spawn(error.to_string()))?;

    match timeout(operation_timeout, ().serve(transport)).await {
        Err(_) => Err(McpDispatchError::Timeout {
            stage: "initialization",
            timeout_ms: configuration.timeout_ms,
        }),
        Ok(Err(error)) => Err(McpDispatchError::Initialize(error.to_string())),
        Ok(Ok(service)) => Ok(service),
    }
}

fn convert_discovered_tools(
    tools: Vec<rmcp::model::Tool>,
) -> Result<Vec<DiscoveredTool>, McpDispatchError> {
    let mut names = BTreeSet::new();
    let mut discovered = Vec::with_capacity(tools.len());

    for tool in tools {
        let name = tool.name.trim().to_owned();

        if name.is_empty() {
            return Err(McpDispatchError::InvalidToolDefinition(
                "tool name must not be empty".to_owned(),
            ));
        }

        if !names.insert(name.clone()) {
            return Err(McpDispatchError::InvalidToolDefinition(format!(
                "duplicate tool name {name}"
            )));
        }

        let annotations = match tool.annotations {
            Some(annotations) => serde_json::to_value(annotations)
                .map_err(|error| McpDispatchError::Serialize(error.to_string()))?,
            None => Value::Object(Map::new()),
        };

        discovered.push(DiscoveredTool {
            name,
            description: tool.description.map(|description| description.into_owned()),
            input_schema: Value::Object((*tool.input_schema).clone()),
            annotations,
        });
    }

    Ok(discovered)
}

async fn close_session(session: SharedSession) -> Result<(), McpDispatchError> {
    let mut session = session.lock().await;

    close_active_session(&mut session).await
}

async fn close_active_session(
    session: &mut Option<ActiveStdioSession>,
) -> Result<(), McpDispatchError> {
    let Some(mut active) = session.take() else {
        return Ok(());
    };

    active
        .service
        .close()
        .await
        .map_err(|error| McpDispatchError::Shutdown(error.to_string()))?;

    Ok(())
}

async fn discard_active_session(session: &mut Option<ActiveStdioSession>) {
    let Some(mut active) = session.take() else {
        return;
    };

    match active.service.close().await {
        Ok(_) | Err(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::StdioSessionManager;
    use crate::McpDispatchError;

    #[tokio::test]
    async fn manager_starts_empty_and_shutdown_is_a_noop() -> Result<(), McpDispatchError> {
        let manager = StdioSessionManager::new();

        assert_eq!(manager.session_count().await, 0);
        assert_eq!(manager.shutdown_all().await?, 0);

        Ok(())
    }

    #[tokio::test]
    async fn invalidating_an_unknown_server_is_a_noop() -> Result<(), McpDispatchError> {
        let manager = StdioSessionManager::new();

        assert!(!manager.invalidate(42).await?);
        assert_eq!(manager.session_count().await, 0);

        Ok(())
    }
}
