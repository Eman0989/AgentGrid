//! Versioned HTTP routes for AgentGrid control-plane resources.

use agentgrid_db::{McpServer, NewMcpServer, NewTool, Tool};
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
            get(get_mcp_server).delete(delete_mcp_server),
        )
        .route(
            "/api/v1/mcp-servers/{server_id}/tools",
            get(list_tools).post(create_tool),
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

        if let Some(secret_refs) = &self.secret_refs
            && !secret_refs.is_array()
        {
            return Err(ApiError::invalid_request(
                "secret_refs must be a JSON array",
            ));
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

    Ok(StatusCode::NO_CONTENT)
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
