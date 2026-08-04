//! Versioned HTTP routes for AgentGrid control-plane resources.

use agentgrid_db::{McpServer, NewMcpServer, NewPolicy, NewTool, Policy, Tool};
use agentgrid_mcp::validate_secret_refs;
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::get,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{AppState, error::ApiError};

/// Creates the versioned control-plane router.
pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/mcp-servers",
            get(list_mcp_servers).post(create_mcp_server),
        )
        .route(
            "/api/v1/mcp-servers/{server_id}",
            get(get_mcp_server)
                .patch(update_mcp_server)
                .delete(delete_mcp_server),
        )
        .route(
            "/api/v1/mcp-servers/{server_id}/tools",
            get(list_tools).post(create_tool),
        )
        .route(
            "/api/v1/mcp-servers/{server_id}/discover-tools",
            axum::routing::post(discover_tools),
        )
        .route("/api/v1/policies", get(list_policies).post(create_policy))
        .route(
            "/api/v1/policies/{policy_id}",
            get(get_policy).patch(update_policy).delete(delete_policy),
        )
}

/// Request body used to register an MCP server.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CreateMcpServerRequest {
    pub name: String,
    pub transport: String,
    #[serde(default)]
    pub configuration: Option<Value>,
    #[serde(default)]
    pub secret_refs: Option<Value>,
    #[serde(default)]
    pub enabled: Option<bool>,
}

impl CreateMcpServerRequest {
    fn validate(&self) -> Result<(), ApiError> {
        if self.name.trim().is_empty() {
            return Err(ApiError::invalid_request(
                "MCP server name must not be empty",
            ));
        }

        if self.transport.trim().is_empty() {
            return Err(ApiError::invalid_request(
                "MCP server transport must not be empty",
            ));
        }

        if let Some(configuration) = &self.configuration
            && !configuration.is_object()
        {
            return Err(ApiError::invalid_request(
                "configuration must be a JSON object",
            ));
        }

        if let Some(secret_refs) = &self.secret_refs {
            validate_secret_refs(secret_refs)
                .map_err(|error| ApiError::invalid_request(error.to_string()))?;
        }

        Ok(())
    }

    fn into_model(self) -> NewMcpServer {
        let mut server = NewMcpServer::new(self.name, self.transport);

        server.configuration = self.configuration.unwrap_or_else(|| json!({}));
        server.secret_refs = self.secret_refs.unwrap_or_else(|| json!([]));
        server.enabled = self.enabled.unwrap_or(true);

        server
    }
}

/// Request body used to partially update an MCP server.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct UpdateMcpServerRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub transport: Option<String>,
    #[serde(default)]
    pub configuration: Option<Value>,
    #[serde(default)]
    pub secret_refs: Option<Value>,
    #[serde(default)]
    pub enabled: Option<bool>,
}

impl UpdateMcpServerRequest {
    fn validate(&self) -> Result<(), ApiError> {
        if self.name.is_none()
            && self.transport.is_none()
            && self.configuration.is_none()
            && self.secret_refs.is_none()
            && self.enabled.is_none()
        {
            return Err(ApiError::invalid_request(
                "At least one MCP server field must be provided",
            ));
        }

        if let Some(name) = &self.name
            && name.trim().is_empty()
        {
            return Err(ApiError::invalid_request(
                "MCP server name must not be empty",
            ));
        }

        if let Some(transport) = &self.transport
            && transport.trim().is_empty()
        {
            return Err(ApiError::invalid_request(
                "MCP server transport must not be empty",
            ));
        }

        if let Some(configuration) = &self.configuration
            && !configuration.is_object()
        {
            return Err(ApiError::invalid_request(
                "configuration must be a JSON object",
            ));
        }

        if let Some(secret_refs) = &self.secret_refs {
            validate_secret_refs(secret_refs)
                .map_err(|error| ApiError::invalid_request(error.to_string()))?;
        }

        Ok(())
    }

    fn apply_to(self, server: McpServer) -> NewMcpServer {
        NewMcpServer {
            name: self
                .name
                .map(|name| name.trim().to_owned())
                .unwrap_or(server.name),
            transport: self
                .transport
                .map(|transport| transport.trim().to_owned())
                .unwrap_or(server.transport),
            configuration: self.configuration.unwrap_or(server.configuration),
            secret_refs: self.secret_refs.unwrap_or(server.secret_refs),
            enabled: self.enabled.unwrap_or(server.enabled),
        }
    }
}

/// Request body used to register a tool discovered from an MCP server.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CreateToolRequest {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub input_schema: Option<Value>,
    #[serde(default)]
    pub annotations: Option<Value>,
    #[serde(default)]
    pub enabled: Option<bool>,
}

impl CreateToolRequest {
    fn validate(&self) -> Result<(), ApiError> {
        if self.name.trim().is_empty() {
            return Err(ApiError::invalid_request("Tool name must not be empty"));
        }

        if let Some(input_schema) = &self.input_schema
            && !input_schema.is_object()
        {
            return Err(ApiError::invalid_request(
                "input_schema must be a JSON object",
            ));
        }

        if let Some(annotations) = &self.annotations
            && !annotations.is_object()
        {
            return Err(ApiError::invalid_request(
                "annotations must be a JSON object",
            ));
        }

        Ok(())
    }

    fn into_model(self, server_id: i64) -> NewTool {
        let mut tool = NewTool::new(server_id, self.name);

        tool.description = self.description;
        tool.input_schema = self.input_schema.unwrap_or_else(|| json!({}));
        tool.annotations = self.annotations.unwrap_or_else(|| json!({}));
        tool.enabled = self.enabled.unwrap_or(true);

        tool
    }
}

/// Request body used to create a control-plane policy.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CreatePolicyRequest {
    pub name: String,
    pub scope_kind: String,
    #[serde(default)]
    pub server_id: Option<i64>,
    #[serde(default)]
    pub tool_id: Option<i64>,
    pub effect: String,
    #[serde(default)]
    pub priority: Option<i32>,
    #[serde(default)]
    pub conditions: Option<Value>,
    #[serde(default)]
    pub enabled: Option<bool>,
}

impl CreatePolicyRequest {
    fn validate(&self) -> Result<(), ApiError> {
        if self.name.trim().is_empty() {
            return Err(ApiError::invalid_request("Policy name must not be empty"));
        }

        match self.scope_kind.as_str() {
            "global" => {
                if self.server_id.is_some() || self.tool_id.is_some() {
                    return Err(ApiError::invalid_request(
                        "Global policies must not include server_id or tool_id",
                    ));
                }
            }
            "server" => {
                if self.server_id.is_none() || self.tool_id.is_some() {
                    return Err(ApiError::invalid_request(
                        "Server policies require server_id and must not include tool_id",
                    ));
                }
            }
            "tool" => {
                if self.server_id.is_none() || self.tool_id.is_none() {
                    return Err(ApiError::invalid_request(
                        "Tool policies require both server_id and tool_id",
                    ));
                }
            }
            _ => {
                return Err(ApiError::invalid_request(
                    "scope_kind must be global, server, or tool",
                ));
            }
        }

        if let Some(server_id) = self.server_id
            && server_id <= 0
        {
            return Err(ApiError::invalid_request(
                "server_id must be greater than zero",
            ));
        }

        if let Some(tool_id) = self.tool_id
            && tool_id <= 0
        {
            return Err(ApiError::invalid_request(
                "tool_id must be greater than zero",
            ));
        }

        match self.effect.as_str() {
            "allow" | "deny" | "require_approval" => {}
            _ => {
                return Err(ApiError::invalid_request(
                    "effect must be allow, deny, or require_approval",
                ));
            }
        }

        if let Some(conditions) = &self.conditions
            && !conditions.is_object()
        {
            return Err(ApiError::invalid_request(
                "conditions must be a JSON object",
            ));
        }

        Ok(())
    }

    fn into_model(self) -> NewPolicy {
        NewPolicy {
            name: self.name.trim().to_owned(),
            scope_kind: self.scope_kind,
            server_id: self.server_id,
            tool_id: self.tool_id,
            effect: self.effect,
            priority: self.priority.unwrap_or(100),
            conditions: self.conditions.unwrap_or_else(|| json!({})),
            enabled: self.enabled.unwrap_or(true),
        }
    }
}

/// Request body used to partially update a policy.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct UpdatePolicyRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub scope_kind: Option<String>,
    #[serde(default)]
    pub server_id: Option<i64>,
    #[serde(default)]
    pub tool_id: Option<i64>,
    #[serde(default)]
    pub effect: Option<String>,
    #[serde(default)]
    pub priority: Option<i32>,
    #[serde(default)]
    pub conditions: Option<Value>,
    #[serde(default)]
    pub enabled: Option<bool>,
}

impl UpdatePolicyRequest {
    fn validate(&self) -> Result<(), ApiError> {
        if self.name.is_none()
            && self.scope_kind.is_none()
            && self.server_id.is_none()
            && self.tool_id.is_none()
            && self.effect.is_none()
            && self.priority.is_none()
            && self.conditions.is_none()
            && self.enabled.is_none()
        {
            return Err(ApiError::invalid_request(
                "At least one policy field must be provided",
            ));
        }

        if let Some(name) = &self.name
            && name.trim().is_empty()
        {
            return Err(ApiError::invalid_request("Policy name must not be empty"));
        }

        if let Some(scope_kind) = &self.scope_kind
            && !matches!(scope_kind.as_str(), "global" | "server" | "tool")
        {
            return Err(ApiError::invalid_request(
                "scope_kind must be global, server, or tool",
            ));
        }

        if let Some(server_id) = self.server_id
            && server_id <= 0
        {
            return Err(ApiError::invalid_request(
                "server_id must be greater than zero",
            ));
        }

        if let Some(tool_id) = self.tool_id
            && tool_id <= 0
        {
            return Err(ApiError::invalid_request(
                "tool_id must be greater than zero",
            ));
        }

        if let Some(effect) = &self.effect
            && !matches!(effect.as_str(), "allow" | "deny" | "require_approval")
        {
            return Err(ApiError::invalid_request(
                "effect must be allow, deny, or require_approval",
            ));
        }

        if let Some(conditions) = &self.conditions
            && !conditions.is_object()
        {
            return Err(ApiError::invalid_request(
                "conditions must be a JSON object",
            ));
        }

        Ok(())
    }

    fn apply_to(self, policy: Policy) -> CreatePolicyRequest {
        let scope_kind = self.scope_kind.unwrap_or(policy.scope_kind);

        let mut server_id = self.server_id.or(policy.server_id);

        let mut tool_id = self.tool_id.or(policy.tool_id);

        match scope_kind.as_str() {
            "global" => {
                server_id = None;
                tool_id = None;
            }
            "server" => {
                tool_id = None;
            }
            _ => {}
        }

        CreatePolicyRequest {
            name: self.name.unwrap_or(policy.name),
            scope_kind,
            server_id,
            tool_id,
            effect: self.effect.unwrap_or(policy.effect),
            priority: Some(self.priority.unwrap_or(policy.priority)),
            conditions: Some(self.conditions.unwrap_or(policy.conditions)),
            enabled: Some(self.enabled.unwrap_or(policy.enabled)),
        }
    }
}

async fn create_mcp_server(
    State(state): State<AppState>,
    Json(request): Json<CreateMcpServerRequest>,
) -> Result<(StatusCode, Json<McpServer>), ApiError> {
    request.validate()?;

    let repository = state.repository()?;
    let server = repository
        .create_mcp_server(&request.into_model())
        .await
        .map_err(ApiError::database)?;

    Ok((StatusCode::CREATED, Json(server)))
}

async fn list_mcp_servers(State(state): State<AppState>) -> Result<Json<Vec<McpServer>>, ApiError> {
    let repository = state.repository()?;
    let servers = repository
        .list_mcp_servers()
        .await
        .map_err(ApiError::database)?;

    Ok(Json(servers))
}

async fn get_mcp_server(
    State(state): State<AppState>,
    Path(server_id): Path<i64>,
) -> Result<Json<McpServer>, ApiError> {
    let repository = state.repository()?;

    let server = repository
        .get_mcp_server(server_id)
        .await
        .map_err(ApiError::database)?
        .ok_or_else(|| ApiError::not_found("MCP server", server_id))?;

    Ok(Json(server))
}

async fn update_mcp_server(
    State(state): State<AppState>,
    Path(server_id): Path<i64>,
    Json(request): Json<UpdateMcpServerRequest>,
) -> Result<Json<McpServer>, ApiError> {
    request.validate()?;

    let invalidates_session = request.transport.is_some()
        || request.configuration.is_some()
        || request.secret_refs.is_some()
        || request.enabled.is_some();

    let repository = state.repository()?;

    let existing_server = repository
        .get_mcp_server(server_id)
        .await
        .map_err(ApiError::database)?
        .ok_or_else(|| ApiError::not_found("MCP server", server_id))?;

    let update = request.apply_to(existing_server);

    let server = repository
        .update_mcp_server(server_id, &update)
        .await
        .map_err(ApiError::database)?
        .ok_or_else(|| ApiError::not_found("MCP server", server_id))?;

    if invalidates_session && let Err(error) = state.mcp_sessions().invalidate(server_id).await {
        tracing::warn!(
            server_id,
            %error,
            "failed to close MCP session after server update"
        );
    }

    Ok(Json(server))
}

async fn delete_mcp_server(
    State(state): State<AppState>,
    Path(server_id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let repository = state.repository()?;

    let deleted = repository
        .delete_mcp_server(server_id)
        .await
        .map_err(ApiError::database)?;

    if !deleted {
        return Err(ApiError::not_found("MCP server", server_id));
    }

    if let Err(error) = state.mcp_sessions().invalidate(server_id).await {
        tracing::warn!(
            server_id,
            %error,
            "failed to close MCP session after server deletion"
        );
    }

    Ok(StatusCode::NO_CONTENT)
}

async fn discover_tools(
    State(state): State<AppState>,
    Path(server_id): Path<i64>,
) -> Result<Json<Vec<Tool>>, ApiError> {
    let repository = state.repository()?;

    let server = repository
        .get_mcp_server(server_id)
        .await
        .map_err(ApiError::database)?
        .ok_or_else(|| ApiError::not_found("MCP server", server_id))?;

    if !server.enabled {
        return Err(ApiError::conflict(
            "Disabled MCP servers cannot discover tools",
        ));
    }

    if server.transport.trim() != "stdio" {
        return Err(ApiError::invalid_request(
            "Tool discovery currently supports only stdio MCP servers",
        ));
    }

    let discovered_tools = state
        .mcp_sessions()
        .discover_tools(server_id, &server.configuration, &server.secret_refs)
        .await
        .map_err(ApiError::mcp_gateway)?;

    let tools = discovered_tools
        .into_iter()
        .map(|tool| NewTool {
            server_id,
            name: tool.name,
            description: tool.description,
            input_schema: tool.input_schema,
            annotations: tool.annotations,
            enabled: true,
        })
        .collect::<Vec<_>>();

    let synchronized_tools = repository
        .synchronize_tools(server_id, &tools)
        .await
        .map_err(ApiError::database)?
        .ok_or_else(|| ApiError::not_found("MCP server", server_id))?;

    Ok(Json(synchronized_tools))
}

async fn create_tool(
    State(state): State<AppState>,
    Path(server_id): Path<i64>,
    Json(request): Json<CreateToolRequest>,
) -> Result<(StatusCode, Json<Tool>), ApiError> {
    request.validate()?;

    let repository = state.repository()?;

    let server_exists = repository
        .get_mcp_server(server_id)
        .await
        .map_err(ApiError::database)?
        .is_some();

    if !server_exists {
        return Err(ApiError::not_found("MCP server", server_id));
    }

    let tool = repository
        .create_tool(&request.into_model(server_id))
        .await
        .map_err(ApiError::database)?;

    Ok((StatusCode::CREATED, Json(tool)))
}

async fn list_tools(
    State(state): State<AppState>,
    Path(server_id): Path<i64>,
) -> Result<Json<Vec<Tool>>, ApiError> {
    let repository = state.repository()?;

    let server_exists = repository
        .get_mcp_server(server_id)
        .await
        .map_err(ApiError::database)?
        .is_some();

    if !server_exists {
        return Err(ApiError::not_found("MCP server", server_id));
    }

    let tools = repository
        .list_tools_by_server(server_id)
        .await
        .map_err(ApiError::database)?;

    Ok(Json(tools))
}

async fn create_policy(
    State(state): State<AppState>,
    Json(request): Json<CreatePolicyRequest>,
) -> Result<(StatusCode, Json<Policy>), ApiError> {
    request.validate()?;

    let repository = state.repository()?;

    if let Some(server_id) = request.server_id {
        let server_exists = repository
            .get_mcp_server(server_id)
            .await
            .map_err(ApiError::database)?
            .is_some();

        if !server_exists {
            return Err(ApiError::not_found("MCP server", server_id));
        }
    }

    if let (Some(server_id), Some(tool_id)) = (request.server_id, request.tool_id) {
        let tools = repository
            .list_tools_by_server(server_id)
            .await
            .map_err(ApiError::database)?;

        let tool_exists = tools.iter().any(|tool| tool.id == tool_id);

        if !tool_exists {
            return Err(ApiError::not_found("Tool", tool_id));
        }
    }

    let policy = repository
        .create_policy(&request.into_model())
        .await
        .map_err(ApiError::database)?;

    Ok((StatusCode::CREATED, Json(policy)))
}

async fn list_policies(State(state): State<AppState>) -> Result<Json<Vec<Policy>>, ApiError> {
    let repository = state.repository()?;

    let policies = repository
        .list_policies()
        .await
        .map_err(ApiError::database)?;

    Ok(Json(policies))
}

async fn get_policy(
    State(state): State<AppState>,
    Path(policy_id): Path<i64>,
) -> Result<Json<Policy>, ApiError> {
    let repository = state.repository()?;

    let policy = repository
        .get_policy(policy_id)
        .await
        .map_err(ApiError::database)?
        .ok_or_else(|| ApiError::not_found("Policy", policy_id))?;

    Ok(Json(policy))
}

async fn update_policy(
    State(state): State<AppState>,
    Path(policy_id): Path<i64>,
    Json(request): Json<UpdatePolicyRequest>,
) -> Result<Json<Policy>, ApiError> {
    request.validate()?;

    let repository = state.repository()?;

    let existing_policy = repository
        .get_policy(policy_id)
        .await
        .map_err(ApiError::database)?
        .ok_or_else(|| ApiError::not_found("Policy", policy_id))?;

    let merged_request = request.apply_to(existing_policy);

    merged_request.validate()?;

    if let Some(server_id) = merged_request.server_id {
        let server_exists = repository
            .get_mcp_server(server_id)
            .await
            .map_err(ApiError::database)?
            .is_some();

        if !server_exists {
            return Err(ApiError::not_found("MCP server", server_id));
        }
    }

    if let (Some(server_id), Some(tool_id)) = (merged_request.server_id, merged_request.tool_id) {
        let tools = repository
            .list_tools_by_server(server_id)
            .await
            .map_err(ApiError::database)?;

        let tool_exists = tools.iter().any(|tool| tool.id == tool_id);

        if !tool_exists {
            return Err(ApiError::not_found("Tool", tool_id));
        }
    }

    let policy = repository
        .update_policy(policy_id, &merged_request.into_model())
        .await
        .map_err(ApiError::database)?
        .ok_or_else(|| ApiError::not_found("Policy", policy_id))?;

    Ok(Json(policy))
}

async fn delete_policy(
    State(state): State<AppState>,
    Path(policy_id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    let repository = state.repository()?;

    let deleted = repository
        .delete_policy(policy_id)
        .await
        .map_err(ApiError::database)?;

    if !deleted {
        return Err(ApiError::not_found("Policy", policy_id));
    }

    Ok(StatusCode::NO_CONTENT)
}
