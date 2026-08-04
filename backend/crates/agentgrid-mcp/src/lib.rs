//! MCP client configuration, transport, and tool-call dispatch.

use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt::{Display, Formatter},
    path::PathBuf,
    time::Duration,
};

use rmcp::{ServiceExt, model::CallToolRequestParams, transport::TokioChildProcess};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tokio::{process::Command, time::timeout};

mod secrets;
mod session_manager;

use secrets::resolve_secret_environment;
pub use secrets::validate_secret_refs;
pub use session_manager::{
    StdioSessionCountersSnapshot, StdioSessionManager, StdioSessionManagerSnapshot,
    StdioSessionSnapshot,
};

/// Default timeout used for MCP initialization and tool calls.
pub const DEFAULT_STDIO_TIMEOUT_MS: u64 = 30_000;

/// Maximum configurable timeout for one MCP operation.
pub const MAX_STDIO_TIMEOUT_MS: u64 = 300_000;

/// Transport mechanisms supported by AgentGrid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportKind {
    Stdio,
    StreamableHttp,
}

impl TransportKind {
    /// Returns a stable display name for the transport.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Stdio => "stdio",
            Self::StreamableHttp => "streamable-http",
        }
    }
}

/// Typed configuration for a child-process MCP server.
///
/// The corresponding JSON object has this shape:
///
/// ```json
/// {
///   "command": "npx",
///   "args": ["-y", "@modelcontextprotocol/server-everything"],
///   "env": {},
///   "cwd": null,
///   "timeout_ms": 30000
/// }
/// ```
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct StdioServerConfig {
    pub command: String,

    #[serde(default)]
    pub args: Vec<String>,

    #[serde(default)]
    pub env: BTreeMap<String, String>,

    #[serde(default)]
    pub cwd: Option<PathBuf>,

    #[serde(default = "default_stdio_timeout_ms")]
    pub timeout_ms: u64,
}

impl StdioServerConfig {
    /// Parses and validates an MCP server configuration object.
    pub fn from_value(value: &Value) -> Result<Self, McpDispatchError> {
        let mut configuration: Self = serde_json::from_value(value.clone())
            .map_err(|error| McpDispatchError::InvalidConfiguration(error.to_string()))?;

        configuration.command = configuration.command.trim().to_owned();

        if configuration.command.is_empty() {
            return Err(McpDispatchError::InvalidConfiguration(
                "command must not be empty".to_owned(),
            ));
        }

        if configuration.timeout_ms == 0 {
            return Err(McpDispatchError::InvalidConfiguration(
                "timeout_ms must be greater than zero".to_owned(),
            ));
        }

        if configuration.timeout_ms > MAX_STDIO_TIMEOUT_MS {
            return Err(McpDispatchError::InvalidConfiguration(format!(
                "timeout_ms must not exceed \
                         {MAX_STDIO_TIMEOUT_MS}"
            )));
        }

        if configuration
            .cwd
            .as_ref()
            .is_some_and(|cwd| cwd.as_os_str().is_empty())
        {
            return Err(McpDispatchError::InvalidConfiguration(
                "cwd must not be empty".to_owned(),
            ));
        }

        if configuration.env.keys().any(|key| key.trim().is_empty()) {
            return Err(McpDispatchError::InvalidConfiguration(
                "environment variable names must not be empty".to_owned(),
            ));
        }

        Ok(configuration)
    }
}

/// One normalized MCP tool invocation.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolCallRequest {
    pub name: String,
    pub arguments: Map<String, Value>,
}

impl ToolCallRequest {
    /// Creates a tool call from a name and JSON object.
    pub fn new(name: impl Into<String>, arguments: &Value) -> Result<Self, McpDispatchError> {
        let name = name.into().trim().to_owned();

        if name.is_empty() {
            return Err(McpDispatchError::InvalidToolCall(
                "tool name must not be empty".to_owned(),
            ));
        }

        let arguments = arguments.as_object().cloned().ok_or_else(|| {
            McpDispatchError::InvalidToolCall("tool arguments must be a JSON object".to_owned())
        })?;

        Ok(Self { name, arguments })
    }
}

/// Serializable result returned by the MCP dispatcher.
///
/// `output` contains the complete protocol-level
/// `CallToolResult`. An in-band MCP tool failure is represented
/// by `is_error = true`, not by returning `McpDispatchError`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct McpCallOutcome {
    pub output: Value,
    pub is_error: bool,
}

/// A normalized MCP tool definition ready for persistence.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DiscoveredTool {
    pub name: String,
    pub description: Option<String>,
    pub input_schema: Value,
    pub annotations: Value,
}

/// A controlled failure produced while preparing or performing
/// an MCP tool call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpDispatchError {
    InvalidConfiguration(String),
    SecretUnavailable(String),
    InvalidToolCall(String),
    InvalidToolDefinition(String),
    Spawn(String),
    Initialize(String),
    Call(String),
    List(String),
    Timeout {
        stage: &'static str,
        timeout_ms: u64,
    },
    Shutdown(String),
    Serialize(String),
}

impl Display for McpDispatchError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidConfiguration(message) => {
                write!(formatter, "invalid MCP server configuration: {message}")
            }
            Self::SecretUnavailable(name) => {
                write!(
                    formatter,
                    "required MCP secret environment variable {name} is unavailable"
                )
            }
            Self::InvalidToolCall(message) => {
                write!(formatter, "invalid MCP tool call: {message}")
            }
            Self::InvalidToolDefinition(message) => {
                write!(formatter, "invalid MCP tool definition: {message}")
            }
            Self::Spawn(message) => {
                write!(formatter, "could not start MCP server: {message}")
            }
            Self::Initialize(message) => {
                write!(formatter, "could not initialize MCP client: {message}")
            }
            Self::Call(message) => {
                write!(formatter, "MCP tool call failed: {message}")
            }
            Self::List(message) => {
                write!(formatter, "MCP tool discovery failed: {message}")
            }
            Self::Timeout { stage, timeout_ms } => {
                write!(
                    formatter,
                    "MCP {stage} timed out after \
                     {timeout_ms} milliseconds"
                )
            }
            Self::Shutdown(message) => {
                write!(formatter, "MCP client shutdown failed: {message}")
            }
            Self::Serialize(message) => {
                write!(formatter, "MCP result serialization failed: {message}")
            }
        }
    }
}

impl Error for McpDispatchError {}

fn configure_child_process_environment(
    command: &mut Command,
    configured_environment: &BTreeMap<String, String>,
    secret_environment: &BTreeMap<String, String>,
) {
    // MCP child processes must not inherit arbitrary AgentGrid secrets.
    command.env_clear();

    // Preserve executable lookup without exposing the rest of the host
    // environment.
    if let Some(path) = std::env::var_os("PATH") {
        command.env("PATH", path);
    }

    #[cfg(windows)]
    for name in ["SystemRoot", "COMSPEC", "PATHEXT"] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }

    command.envs(configured_environment);
    command.envs(secret_environment);
}

/// Starts one disposable stdio MCP server, performs one tool call,
/// and shuts the server down.
///
/// AgentGrid API routes use [`StdioSessionManager`] for persistent
/// session reuse. This function remains available for callers that
/// require strict process isolation for one operation.
pub async fn call_stdio_tool(
    configuration: &Value,
    secret_refs: &Value,
    request: &ToolCallRequest,
) -> Result<McpCallOutcome, McpDispatchError> {
    let configuration = StdioServerConfig::from_value(configuration)?;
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

    let initialization = timeout(operation_timeout, ().serve(transport)).await;

    let client = match initialization {
        Err(_) => {
            return Err(McpDispatchError::Timeout {
                stage: "initialization",
                timeout_ms: configuration.timeout_ms,
            });
        }
        Ok(Err(error)) => {
            return Err(McpDispatchError::Initialize(error.to_string()));
        }
        Ok(Ok(client)) => client,
    };

    let parameters =
        CallToolRequestParams::new(request.name.clone()).with_arguments(request.arguments.clone());

    let peer = client.peer().clone();

    let call_result = timeout(operation_timeout, peer.call_tool(parameters)).await;

    let shutdown_result = client.cancel().await;

    let result = match call_result {
        Err(_) => {
            return Err(McpDispatchError::Timeout {
                stage: "tool call",
                timeout_ms: configuration.timeout_ms,
            });
        }
        Ok(Err(error)) => {
            return Err(McpDispatchError::Call(error.to_string()));
        }
        Ok(Ok(result)) => result,
    };

    if let Err(error) = shutdown_result {
        return Err(McpDispatchError::Shutdown(error.to_string()));
    }

    let is_error = result.is_error.unwrap_or(false);

    let output = serde_json::to_value(&result)
        .map_err(|error| McpDispatchError::Serialize(error.to_string()))?;

    Ok(McpCallOutcome { output, is_error })
}

/// Starts one disposable stdio MCP server, retrieves every
/// advertised tool, and shuts the server down.
///
/// AgentGrid API routes use [`StdioSessionManager`] for persistent
/// discovery and execution sessions.
pub async fn discover_stdio_tools(
    configuration: &Value,
    secret_refs: &Value,
) -> Result<Vec<DiscoveredTool>, McpDispatchError> {
    let configuration = StdioServerConfig::from_value(configuration)?;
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

    let initialization = timeout(operation_timeout, ().serve(transport)).await;

    let client = match initialization {
        Err(_) => {
            return Err(McpDispatchError::Timeout {
                stage: "initialization",
                timeout_ms: configuration.timeout_ms,
            });
        }
        Ok(Err(error)) => {
            return Err(McpDispatchError::Initialize(error.to_string()));
        }
        Ok(Ok(client)) => client,
    };

    let peer = client.peer().clone();
    let list_result = timeout(operation_timeout, peer.list_all_tools()).await;
    let shutdown_result = client.cancel().await;

    let tools = match list_result {
        Err(_) => {
            return Err(McpDispatchError::Timeout {
                stage: "tool discovery",
                timeout_ms: configuration.timeout_ms,
            });
        }
        Ok(Err(error)) => {
            return Err(McpDispatchError::List(error.to_string()));
        }
        Ok(Ok(tools)) => tools,
    };

    if let Err(error) = shutdown_result {
        return Err(McpDispatchError::Shutdown(error.to_string()));
    }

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

const fn default_stdio_timeout_ms() -> u64 {
    DEFAULT_STDIO_TIMEOUT_MS
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{
        DEFAULT_STDIO_TIMEOUT_MS, DiscoveredTool, MAX_STDIO_TIMEOUT_MS, McpDispatchError,
        StdioServerConfig, ToolCallRequest, TransportKind,
    };

    #[test]
    fn discovered_tool_has_database_ready_shape() {
        let tool = DiscoveredTool {
            name: "get_forecast".to_owned(),
            description: Some("Gets a forecast".to_owned()),
            input_schema: json!({
                "type": "object"
            }),
            annotations: json!({}),
        };

        assert_eq!(tool.name, "get_forecast");
        assert!(tool.input_schema.is_object());
        assert!(tool.annotations.is_object());
    }

    #[test]
    fn stdio_has_expected_name() {
        assert_eq!(TransportKind::Stdio.as_str(), "stdio");
    }

    #[test]
    fn stdio_configuration_applies_defaults() -> Result<(), McpDispatchError> {
        let configuration = StdioServerConfig::from_value(&json!({
            "command": "node"
        }))?;

        assert_eq!(configuration.command, "node");
        assert!(configuration.args.is_empty());
        assert!(configuration.env.is_empty());
        assert!(configuration.cwd.is_none());
        assert_eq!(configuration.timeout_ms, DEFAULT_STDIO_TIMEOUT_MS);

        Ok(())
    }

    #[test]
    fn stdio_configuration_rejects_empty_command() {
        let result = StdioServerConfig::from_value(&json!({
            "command": "  "
        }));

        assert!(matches!(
            result,
            Err(McpDispatchError::InvalidConfiguration(_))
        ));
    }

    #[test]
    fn stdio_configuration_rejects_excessive_timeout() {
        let result = StdioServerConfig::from_value(&json!({
            "command": "node",
            "timeout_ms":
                MAX_STDIO_TIMEOUT_MS + 1
        }));

        assert!(matches!(
            result,
            Err(McpDispatchError::InvalidConfiguration(_))
        ));
    }

    #[test]
    fn stdio_configuration_rejects_unknown_fields() {
        let result = StdioServerConfig::from_value(&json!({
            "command": "node",
            "unsupported": true
        }));

        assert!(matches!(
            result,
            Err(McpDispatchError::InvalidConfiguration(_))
        ));
    }

    #[test]
    fn tool_call_requires_object_arguments() {
        let result = ToolCallRequest::new("get_forecast", &json!(["Warsaw"]));

        assert!(matches!(result, Err(McpDispatchError::InvalidToolCall(_))));
    }

    #[test]
    fn tool_call_accepts_object_arguments() -> Result<(), McpDispatchError> {
        let request = ToolCallRequest::new(
            "get_forecast",
            &json!({
                "city": "Warsaw"
            }),
        )?;

        assert_eq!(request.name, "get_forecast");
        assert_eq!(request.arguments.get("city"), Some(&json!("Warsaw")));

        Ok(())
    }
}
