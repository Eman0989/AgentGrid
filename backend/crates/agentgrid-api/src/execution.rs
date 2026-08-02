//! Execution lifecycle routes for the AgentGrid control plane.

use agentgrid_db::{AuditEvent, ControlPlaneRepository, Execution, NewExecution};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{AppState, error::ApiError};

/// Creates the versioned execution router.
pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/executions", post(create_execution))
        .route("/api/v1/executions/{execution_id}", get(get_execution))
        .route(
            "/api/v1/executions/{execution_id}/start",
            post(start_execution),
        )
        .route(
            "/api/v1/executions/{execution_id}/complete",
            post(complete_execution),
        )
        .route(
            "/api/v1/executions/{execution_id}/fail",
            post(fail_execution),
        )
        .route(
            "/api/v1/executions/{execution_id}/audit-events",
            get(list_audit_events),
        )
}

/// Request body used to create a pending execution.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CreateExecutionRequest {
    pub server_id: i64,
    pub tool_id: i64,
    #[serde(default)]
    pub policy_id: Option<i64>,
    pub requested_by: String,
    #[serde(default)]
    pub input: Option<Value>,
}

impl CreateExecutionRequest {
    fn validate(&self) -> Result<(), ApiError> {
        if self.server_id <= 0 {
            return Err(ApiError::invalid_request(
                "server_id must be greater than zero",
            ));
        }

        if self.tool_id <= 0 {
            return Err(ApiError::invalid_request(
                "tool_id must be greater than zero",
            ));
        }

        if let Some(policy_id) = self.policy_id
            && policy_id <= 0
        {
            return Err(ApiError::invalid_request(
                "policy_id must be greater than zero",
            ));
        }

        if self.requested_by.trim().is_empty() {
            return Err(ApiError::invalid_request("requested_by must not be empty"));
        }

        if let Some(input) = &self.input
            && !input.is_object()
        {
            return Err(ApiError::invalid_request("input must be a JSON object"));
        }

        Ok(())
    }

    fn into_model(self) -> NewExecution {
        let mut execution = NewExecution::pending(
            self.server_id,
            self.tool_id,
            self.requested_by.trim().to_owned(),
        );

        execution.policy_id = self.policy_id;
        execution.input = self.input.unwrap_or_else(|| json!({}));

        execution
    }
}

/// Request body used to mark an execution as successful.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CompleteExecutionRequest {
    pub output: Value,
}

/// Request body used to mark an execution as failed.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FailExecutionRequest {
    pub error_message: String,
}

impl FailExecutionRequest {
    fn validate(&self) -> Result<(), ApiError> {
        if self.error_message.trim().is_empty() {
            return Err(ApiError::invalid_request("error_message must not be empty"));
        }

        Ok(())
    }
}

async fn load_execution(
    repository: &ControlPlaneRepository,
    execution_id: i64,
) -> Result<Execution, ApiError> {
    repository
        .get_execution(execution_id)
        .await
        .map_err(ApiError::database)?
        .ok_or_else(|| ApiError::not_found("Execution", execution_id))
}

async fn create_execution(
    State(state): State<AppState>,
    Json(request): Json<CreateExecutionRequest>,
) -> Result<(StatusCode, Json<Execution>), ApiError> {
    request.validate()?;

    let repository = state.repository()?;

    let server = repository
        .get_mcp_server(request.server_id)
        .await
        .map_err(ApiError::database)?
        .ok_or_else(|| ApiError::not_found("MCP server", request.server_id))?;

    if !server.enabled {
        return Err(ApiError::conflict("The selected MCP server is disabled"));
    }

    let tools = repository
        .list_tools_by_server(request.server_id)
        .await
        .map_err(ApiError::database)?;

    let tool = tools
        .iter()
        .find(|tool| tool.id == request.tool_id)
        .ok_or_else(|| ApiError::not_found("Tool", request.tool_id))?;

    if !tool.enabled {
        return Err(ApiError::conflict("The selected tool is disabled"));
    }

    if let Some(policy_id) = request.policy_id {
        let policies = repository
            .list_active_policies()
            .await
            .map_err(ApiError::database)?;

        let policy = policies
            .iter()
            .find(|policy| policy.id == policy_id)
            .ok_or_else(|| ApiError::not_found("Active policy", policy_id))?;

        let scope_matches = match policy.scope_kind.as_str() {
            "global" => true,
            "server" => policy.server_id == Some(request.server_id),
            "tool" => {
                policy.server_id == Some(request.server_id)
                    && policy.tool_id == Some(request.tool_id)
            }
            _ => false,
        };

        if !scope_matches {
            return Err(ApiError::invalid_request(
                "The selected policy does not apply to this server and tool",
            ));
        }
    }

    let execution = repository
        .create_execution(&request.into_model())
        .await
        .map_err(ApiError::database)?;

    Ok((StatusCode::CREATED, Json(execution)))
}

async fn get_execution(
    State(state): State<AppState>,
    Path(execution_id): Path<i64>,
) -> Result<Json<Execution>, ApiError> {
    let repository = state.repository()?;
    let execution = load_execution(&repository, execution_id).await?;

    Ok(Json(execution))
}

async fn start_execution(
    State(state): State<AppState>,
    Path(execution_id): Path<i64>,
) -> Result<Json<Execution>, ApiError> {
    let repository = state.repository()?;

    load_execution(&repository, execution_id).await?;

    let execution = repository
        .start_execution(execution_id)
        .await
        .map_err(ApiError::database)?
        .ok_or_else(|| ApiError::conflict("Only a pending execution can be started"))?;

    Ok(Json(execution))
}

async fn complete_execution(
    State(state): State<AppState>,
    Path(execution_id): Path<i64>,
    Json(request): Json<CompleteExecutionRequest>,
) -> Result<Json<Execution>, ApiError> {
    let repository = state.repository()?;

    load_execution(&repository, execution_id).await?;

    let execution = repository
        .complete_execution(execution_id, &request.output)
        .await
        .map_err(ApiError::database)?
        .ok_or_else(|| ApiError::conflict("Only a running execution can be completed"))?;

    Ok(Json(execution))
}

async fn fail_execution(
    State(state): State<AppState>,
    Path(execution_id): Path<i64>,
    Json(request): Json<FailExecutionRequest>,
) -> Result<Json<Execution>, ApiError> {
    request.validate()?;

    let repository = state.repository()?;

    load_execution(&repository, execution_id).await?;

    let execution = repository
        .fail_execution(execution_id, request.error_message.trim())
        .await
        .map_err(ApiError::database)?
        .ok_or_else(|| ApiError::conflict("Only a running execution can be marked as failed"))?;

    Ok(Json(execution))
}

async fn list_audit_events(
    State(state): State<AppState>,
    Path(execution_id): Path<i64>,
) -> Result<Json<Vec<AuditEvent>>, ApiError> {
    let repository = state.repository()?;

    load_execution(&repository, execution_id).await?;

    let events = repository
        .list_audit_events_for_execution(execution_id)
        .await
        .map_err(ApiError::database)?;

    Ok(Json(events))
}

#[cfg(test)]
mod tests {
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    use crate::{AppState, ErrorResponse, app};

    #[tokio::test]
    async fn invalid_execution_request_returns_validation_error()
    -> Result<(), Box<dyn std::error::Error>> {
        let response = app(AppState::without_database())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/executions")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{
                            "server_id": 0,
                            "tool_id": 1,
                            "requested_by": "test-user",
                            "input": {}
                        }"#,
                    ))?,
            )
            .await?;

        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let body = response.into_body().collect().await?.to_bytes();

        let payload: ErrorResponse = serde_json::from_slice(&body)?;

        assert_eq!(payload.code, "invalid_request");

        Ok(())
    }
}
