//! Human approval routes for AgentGrid executions.

use agentgrid_db::{Approval, ApprovalDecision, NewApproval};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};

use crate::{AppState, error::ApiError};

/// Creates the versioned approval router.
pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/executions/{execution_id}/approval",
            get(get_approval).post(request_approval),
        )
        .route(
            "/api/v1/executions/{execution_id}/approval/decision",
            post(decide_approval),
        )
}

/// Request body used to approve or reject an execution.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DecideApprovalRequest {
    pub decision: ApprovalDecision,
    pub decided_by: String,
    #[serde(default)]
    pub decision_reason: Option<String>,
}

impl DecideApprovalRequest {
    fn validate(&self) -> Result<(), ApiError> {
        if self.decided_by.trim().is_empty() {
            return Err(ApiError::invalid_request("decided_by must not be empty"));
        }

        if let Some(reason) = &self.decision_reason
            && reason.trim().is_empty()
        {
            return Err(ApiError::invalid_request(
                "decision_reason must not be empty when provided",
            ));
        }

        Ok(())
    }
}

async fn request_approval(
    State(state): State<AppState>,
    Path(execution_id): Path<i64>,
) -> Result<(StatusCode, Json<Approval>), ApiError> {
    let repository = state.repository()?;

    let execution = repository
        .get_execution(execution_id)
        .await
        .map_err(ApiError::database)?
        .ok_or_else(|| ApiError::not_found("Execution", execution_id))?;

    if execution.status != "pending" {
        return Err(ApiError::conflict(
            "Only a pending execution can request approval",
        ));
    }

    let approval_request = NewApproval::pending(execution_id);

    let approval = repository
        .request_approval(&approval_request)
        .await
        .map_err(ApiError::database)?
        .ok_or_else(|| ApiError::conflict("The execution could not enter approval review"))?;

    Ok((StatusCode::CREATED, Json(approval)))
}

async fn get_approval(
    State(state): State<AppState>,
    Path(execution_id): Path<i64>,
) -> Result<Json<Approval>, ApiError> {
    let repository = state.repository()?;

    repository
        .get_execution(execution_id)
        .await
        .map_err(ApiError::database)?
        .ok_or_else(|| ApiError::not_found("Execution", execution_id))?;

    let approval = repository
        .get_approval_for_execution(execution_id)
        .await
        .map_err(ApiError::database)?
        .ok_or_else(|| ApiError::not_found("Approval for execution", execution_id))?;

    Ok(Json(approval))
}

async fn decide_approval(
    State(state): State<AppState>,
    Path(execution_id): Path<i64>,
    Json(request): Json<DecideApprovalRequest>,
) -> Result<Json<Approval>, ApiError> {
    request.validate()?;

    let repository = state.repository()?;

    let execution = repository
        .get_execution(execution_id)
        .await
        .map_err(ApiError::database)?
        .ok_or_else(|| ApiError::not_found("Execution", execution_id))?;

    if execution.status != "awaiting_approval" {
        return Err(ApiError::conflict(
            "Only an execution awaiting approval can be decided",
        ));
    }

    let DecideApprovalRequest {
        decision,
        decided_by,
        decision_reason,
    } = request;

    let decided_by = decided_by.trim().to_owned();

    let decision_reason = decision_reason.as_deref().map(str::trim);

    let approval = repository
        .decide_approval(execution_id, decision, &decided_by, decision_reason)
        .await
        .map_err(ApiError::database)?
        .ok_or_else(|| ApiError::conflict("The approval is no longer pending"))?;

    Ok(Json(approval))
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
    async fn invalid_approval_decision_returns_validation_error()
    -> Result<(), Box<dyn std::error::Error>> {
        let response = app(AppState::without_database())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/executions/1/approval/decision")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{
                            "decision": "approved",
                            "decided_by": "   "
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
