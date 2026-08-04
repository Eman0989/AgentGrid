//! Execution lifecycle routes for the AgentGrid control plane.

use agentgrid_db::{
    AuditEvent, ControlPlaneRepository, Execution, NewExecution, Policy, PolicyResolution,
};
use agentgrid_mcp::ToolCallRequest;
use agentgrid_policy::{PolicyDecision, PolicyRule, PolicyScope, evaluate_policies};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{AppState, error::ApiError};

/// Creates the versioned execution router.
pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/executions",
            get(list_executions).post(create_execution),
        )
        .route("/api/v1/executions/{execution_id}", get(get_execution))
        .route(
            "/api/v1/executions/{execution_id}/start",
            post(start_execution),
        )
        .route(
            "/api/v1/executions/{execution_id}/dispatch",
            post(dispatch_execution),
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

const DEFAULT_EXECUTION_LIST_LIMIT: i64 = 20;
const MAX_EXECUTION_LIST_LIMIT: i64 = 100;

#[derive(Debug, Clone, Copy, Deserialize)]
struct ListExecutionsQuery {
    limit: Option<i64>,
}

impl ListExecutionsQuery {
    fn validated_limit(self) -> Result<i64, ApiError> {
        let limit = self.limit.unwrap_or(DEFAULT_EXECUTION_LIST_LIMIT);

        if !(1..=MAX_EXECUTION_LIST_LIMIT).contains(&limit) {
            return Err(ApiError::invalid_request(
                "Execution list limit must be between 1 and 100",
            ));
        }

        Ok(limit)
    }
}

/// Request body used to create a policy-evaluated execution.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CreateExecutionRequest {
    pub server_id: i64,
    pub tool_id: i64,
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

    fn into_model(self, policy_id: Option<i64>) -> NewExecution {
        let mut execution = NewExecution::pending(
            self.server_id,
            self.tool_id,
            self.requested_by.trim().to_owned(),
        );

        execution.policy_id = policy_id;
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

fn normalize_policy(policy: &Policy) -> Result<PolicyRule, ApiError> {
    let scope = match policy.scope_kind.as_str() {
        "global" => PolicyScope::Global,
        "server" => PolicyScope::Server {
            server_id: policy.server_id.ok_or_else(|| {
                ApiError::database(format!("Policy {} is missing server_id", policy.id,))
            })?,
        },
        "tool" => {
            let server_id = policy.server_id.ok_or_else(|| {
                ApiError::database(format!("Policy {} is missing server_id", policy.id,))
            })?;

            let tool_id = policy.tool_id.ok_or_else(|| {
                ApiError::database(format!("Policy {} is missing tool_id", policy.id,))
            })?;

            PolicyScope::Tool { server_id, tool_id }
        }
        invalid_scope => {
            return Err(ApiError::database(format!(
                "Policy {} has invalid scope_kind {invalid_scope}",
                policy.id,
            )));
        }
    };

    let decision = match policy.effect.as_str() {
        "allow" => PolicyDecision::Allow,
        "deny" => PolicyDecision::Deny,
        "require_approval" => PolicyDecision::RequireApproval,
        invalid_effect => {
            return Err(ApiError::database(format!(
                "Policy {} has invalid effect {invalid_effect}",
                policy.id,
            )));
        }
    };

    let conditions = policy.conditions.as_object().ok_or_else(|| {
        ApiError::database(format!("Policy {} has non-object conditions", policy.id,))
    })?;

    Ok(PolicyRule {
        id: policy.id,
        scope,
        decision,
        priority: policy.priority,
        has_conditions: !conditions.is_empty(),
    })
}

fn validate_tool_input(schema: &Value, input: &Value) -> Result<(), ApiError> {
    jsonschema::meta::validate(schema).map_err(|error| {
        tracing::error!(
            %error,
            "stored MCP tool input schema is invalid"
        );

        ApiError::conflict("The selected tool has an invalid input schema")
    })?;

    let validator = jsonschema::validator_for(schema).map_err(|error| {
        tracing::error!(
            %error,
            "MCP tool input schema could not be compiled"
        );

        ApiError::conflict("The selected tool has an invalid input schema")
    })?;

    validator.validate(input).map_err(|error| {
        tracing::debug!(
            %error,
            "execution input failed tool schema validation"
        );

        ApiError::invalid_request("Execution input does not match the selected tool's input schema")
    })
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

    let default_input = Value::Object(Default::default());

    let input = request.input.as_ref().unwrap_or(&default_input);

    validate_tool_input(&tool.input_schema, input)?;

    let active_policies = repository
        .list_active_policies()
        .await
        .map_err(ApiError::database)?;

    let policy_rules = active_policies
        .iter()
        .map(normalize_policy)
        .collect::<Result<Vec<_>, _>>()?;

    let evaluation = evaluate_policies(&policy_rules, request.server_id, request.tool_id);

    let resolution = match evaluation.decision {
        PolicyDecision::Allow => PolicyResolution::Allow,
        PolicyDecision::Deny => {
            let reason = match evaluation.policy_id {
                Some(policy_id) => {
                    format!(
                        "Execution denied by policy {policy_id}"
                    )
                }
                None => (
                    "Execution denied because no active policy matched the selected server and tool"
                )
                    .to_owned(),
            };

            PolicyResolution::Deny { reason }
        }
        PolicyDecision::RequireApproval => PolicyResolution::RequireApproval,
    };

    let execution_request = request.into_model(evaluation.policy_id);

    let resolved = repository
        .create_policy_resolved_execution(&execution_request, &resolution)
        .await
        .map_err(ApiError::database)?;

    Ok((StatusCode::CREATED, Json(resolved.execution)))
}

async fn list_executions(
    State(state): State<AppState>,
    Query(query): Query<ListExecutionsQuery>,
) -> Result<Json<Vec<Execution>>, ApiError> {
    let limit = query.validated_limit()?;
    let repository = state.repository()?;

    let executions = repository
        .list_executions(limit)
        .await
        .map_err(ApiError::database)?;

    Ok(Json(executions))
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

async fn dispatch_execution(
    State(state): State<AppState>,
    Path(execution_id): Path<i64>,
) -> Result<Json<Execution>, ApiError> {
    let repository = state.repository()?;

    let execution = load_execution(&repository, execution_id).await?;

    if execution.status != "pending" {
        return Err(ApiError::conflict(
            "Only a pending execution can be dispatched",
        ));
    }

    let server = repository
        .get_mcp_server(execution.server_id)
        .await
        .map_err(ApiError::database)?
        .ok_or_else(|| ApiError::not_found("MCP server", execution.server_id))?;

    if !server.enabled {
        return Err(ApiError::conflict("The execution's MCP server is disabled"));
    }

    if server.transport.trim() != "stdio" {
        return Err(ApiError::conflict(
            "Only stdio MCP servers can currently be dispatched",
        ));
    }

    let tools = repository
        .list_tools_by_server(execution.server_id)
        .await
        .map_err(ApiError::database)?;

    let tool = tools
        .iter()
        .find(|tool| tool.id == execution.tool_id)
        .ok_or_else(|| ApiError::not_found("Tool", execution.tool_id))?;

    if !tool.enabled {
        return Err(ApiError::conflict("The execution's tool is disabled"));
    }

    validate_tool_input(&tool.input_schema, &execution.input)?;

    let tool_call = ToolCallRequest::new(tool.name.clone(), &execution.input)
        .map_err(|error| ApiError::invalid_request(error.to_string()))?;

    repository
        .start_execution(execution_id)
        .await
        .map_err(ApiError::database)?
        .ok_or_else(|| ApiError::conflict("Only a pending execution can be dispatched"))?;

    let result = state
        .mcp_sessions()
        .call_tool(
            server.id,
            &server.configuration,
            &server.secret_refs,
            &tool_call,
        )
        .await;

    match result {
        Ok(outcome) if outcome.is_error => {
            let failed = repository
                .fail_execution(execution_id, "MCP tool returned an error response")
                .await
                .map_err(ApiError::database)?
                .ok_or_else(|| ApiError::conflict("The execution could not be marked as failed"))?;

            Ok(Json(failed))
        }
        Ok(outcome) => {
            let completed = repository
                .complete_execution(execution_id, &outcome.output)
                .await
                .map_err(ApiError::database)?
                .ok_or_else(|| ApiError::conflict("The execution could not be completed"))?;

            Ok(Json(completed))
        }
        Err(error) => {
            let error_message = format!("MCP dispatch failed: {error}");

            let failed = repository
                .fail_execution(execution_id, &error_message)
                .await
                .map_err(ApiError::database)?
                .ok_or_else(|| ApiError::conflict("The execution could not be marked as failed"))?;

            Ok(Json(failed))
        }
    }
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
mod tool_input_validation_tests {
    use super::validate_tool_input;
    use axum::{http::StatusCode, response::IntoResponse};
    use serde_json::json;

    #[test]
    fn valid_tool_input_matches_schema() {
        let schema = json!({
            "type": "object",
            "properties": {
                "city": {
                    "type": "string"
                },
                "days": {
                    "type": "integer",
                    "minimum": 1
                }
            },
            "required": ["city"],
            "additionalProperties": false
        });

        let input = json!({
            "city": "Warsaw",
            "days": 3
        });

        assert!(validate_tool_input(&schema, &input).is_ok());
    }

    #[test]
    fn missing_required_argument_is_rejected() {
        let schema = json!({
            "type": "object",
            "properties": {
                "city": {
                    "type": "string"
                }
            },
            "required": ["city"]
        });

        let result = validate_tool_input(&schema, &json!({}));

        let Err(error) = result else {
            panic!("missing required argument was accepted");
        };

        assert_eq!(
            error.into_response().status(),
            StatusCode::UNPROCESSABLE_ENTITY,
        );
    }

    #[test]
    fn argument_with_wrong_type_is_rejected() {
        let schema = json!({
            "type": "object",
            "properties": {
                "days": {
                    "type": "integer"
                }
            },
            "required": ["days"]
        });

        let result = validate_tool_input(
            &schema,
            &json!({
                "days": "three"
            }),
        );

        let Err(error) = result else {
            panic!("incorrect argument type was accepted");
        };

        assert_eq!(
            error.into_response().status(),
            StatusCode::UNPROCESSABLE_ENTITY,
        );
    }

    #[test]
    fn forbidden_additional_argument_is_rejected() {
        let schema = json!({
            "type": "object",
            "properties": {
                "city": {
                    "type": "string"
                }
            },
            "required": ["city"],
            "additionalProperties": false
        });

        let result = validate_tool_input(
            &schema,
            &json!({
                "city": "Warsaw",
                "unexpected": true
            }),
        );

        let Err(error) = result else {
            panic!("forbidden additional argument was accepted");
        };

        assert_eq!(
            error.into_response().status(),
            StatusCode::UNPROCESSABLE_ENTITY,
        );
    }

    #[test]
    fn invalid_tool_schema_blocks_execution() {
        let schema = json!({
            "type": "not-a-valid-json-schema-type"
        });

        let result = validate_tool_input(&schema, &json!({}));

        let Err(error) = result else {
            panic!("invalid tool schema was accepted");
        };

        assert_eq!(error.into_response().status(), StatusCode::CONFLICT,);
    }
}

#[cfg(test)]
mod tests {
    use super::CreateExecutionRequest;
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    use crate::{AppState, ErrorResponse, app};

    #[test]
    fn client_policy_id_is_rejected() {
        let result = serde_json::from_str::<CreateExecutionRequest>(
            r#"{
                    "server_id": 1,
                    "tool_id": 2,
                    "policy_id": 99,
                    "requested_by": "test-user",
                    "input": {}
                }"#,
        );

        assert!(result.is_err());
    }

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
