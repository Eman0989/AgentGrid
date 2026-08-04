//! HTTP routes and response models for the AgentGrid API.

use agentgrid_core::ExecutionState;
use agentgrid_db::{ControlPlaneRepository, Database};
use agentgrid_mcp::StdioSessionManager;
use axum::{Json, Router, extract::State, http::StatusCode, response::IntoResponse, routing::get};
use serde::{Deserialize, Serialize};
use tower_http::trace::TraceLayer;

mod approval;
mod control_plane;
mod error;
mod execution;

pub use approval::DecideApprovalRequest;
pub use control_plane::{CreateMcpServerRequest, CreatePolicyRequest, CreateToolRequest};
pub use error::ErrorResponse;
pub use execution::{CompleteExecutionRequest, CreateExecutionRequest, FailExecutionRequest};

use error::ApiError;

/// Default development address used by the AgentGrid API.
pub const DEFAULT_ADDRESS: &str = "127.0.0.1:8080";

/// Shared state available to HTTP route handlers.
#[derive(Debug, Clone)]
pub struct AppState {
    database: Option<Database>,
    mcp_sessions: StdioSessionManager,
}

impl AppState {
    /// Creates application state with an active PostgreSQL connection.
    #[must_use]
    pub fn new(database: Database) -> Self {
        Self {
            database: Some(database),
            mcp_sessions: StdioSessionManager::new(),
        }
    }

    /// Creates application state without a database for isolated route tests.
    #[must_use]
    pub fn without_database() -> Self {
        Self {
            database: None,
            mcp_sessions: StdioSessionManager::new(),
        }
    }

    /// Returns the shared stdio MCP session manager.
    #[must_use]
    pub const fn mcp_sessions(&self) -> &StdioSessionManager {
        &self.mcp_sessions
    }

    pub(crate) fn repository(&self) -> Result<ControlPlaneRepository, ApiError> {
        self.database
            .as_ref()
            .map(Database::repository)
            .ok_or_else(ApiError::database_unavailable)
    }
}

/// Response returned by the health-check endpoint.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HealthResponse {
    pub status: String,
    pub service: String,
    pub version: String,
    pub database: String,
}

/// Response returned by the versioned API status endpoint.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApiStatusResponse {
    pub status: String,
    pub service: String,
    pub api_version: String,
    pub accepting_requests: bool,
    pub database: String,
}

/// Creates the AgentGrid HTTP router.
pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/api/v1/status", get(api_status))
        .route("/api/v1/mcp-sessions/status", get(mcp_session_status))
        .merge(control_plane::router())
        .merge(execution::router())
        .merge(approval::router())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn database_health(state: &AppState) -> (&'static str, bool) {
    match &state.database {
        Some(database) => match database.ping().await {
            Ok(()) => ("connected", true),
            Err(_) => ("unhealthy", false),
        },
        None => ("not_configured", true),
    }
}

async fn health(State(state): State<AppState>) -> impl IntoResponse {
    let (database_status, database_available) = database_health(&state).await;

    let (http_status, service_status) = if database_available {
        (StatusCode::OK, "ok")
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, "degraded")
    };

    (
        http_status,
        Json(HealthResponse {
            status: service_status.to_owned(),
            service: "agentgrid-api".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            database: database_status.to_owned(),
        }),
    )
}

async fn api_status(State(state): State<AppState>) -> Json<ApiStatusResponse> {
    let initial_state = ExecutionState::Pending;
    let (database_status, database_available) = database_health(&state).await;

    Json(ApiStatusResponse {
        status: if database_available {
            "operational".to_owned()
        } else {
            "degraded".to_owned()
        },
        service: "agentgrid-api".to_owned(),
        api_version: "v1".to_owned(),
        accepting_requests: database_available && !initial_state.is_terminal(),
        database: database_status.to_owned(),
    })
}

async fn mcp_session_status(
    State(state): State<AppState>,
) -> Json<agentgrid_mcp::StdioSessionManagerSnapshot> {
    Json(state.mcp_sessions().snapshot().await)
}

#[cfg(test)]
mod tests {
    use super::{ApiStatusResponse, AppState, ErrorResponse, HealthResponse, app};
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    #[tokio::test]
    async fn health_route_returns_ok() -> Result<(), Box<dyn std::error::Error>> {
        let response = app(AppState::without_database())
            .oneshot(Request::builder().uri("/health").body(Body::empty())?)
            .await?;

        assert_eq!(response.status(), StatusCode::OK);

        let body = response.into_body().collect().await?.to_bytes();
        let payload: HealthResponse = serde_json::from_slice(&body)?;

        assert_eq!(payload.status, "ok");
        assert_eq!(payload.service, "agentgrid-api");
        assert_eq!(payload.version, env!("CARGO_PKG_VERSION"));
        assert_eq!(payload.database, "not_configured");

        Ok(())
    }

    #[tokio::test]
    async fn status_route_returns_operational_state() -> Result<(), Box<dyn std::error::Error>> {
        let response = app(AppState::without_database())
            .oneshot(
                Request::builder()
                    .uri("/api/v1/status")
                    .body(Body::empty())?,
            )
            .await?;

        assert_eq!(response.status(), StatusCode::OK);

        let body = response.into_body().collect().await?.to_bytes();
        let payload: ApiStatusResponse = serde_json::from_slice(&body)?;

        assert_eq!(payload.status, "operational");
        assert_eq!(payload.api_version, "v1");
        assert_eq!(payload.database, "not_configured");
        assert!(payload.accepting_requests);

        Ok(())
    }

    #[tokio::test]
    async fn session_status_route_returns_empty_snapshot() -> Result<(), Box<dyn std::error::Error>>
    {
        let response = app(AppState::without_database())
            .oneshot(
                Request::builder()
                    .uri("/api/v1/mcp-sessions/status")
                    .body(Body::empty())?,
            )
            .await?;

        assert_eq!(response.status(), StatusCode::OK);

        let body = response.into_body().collect().await?.to_bytes();

        let payload: agentgrid_mcp::StdioSessionManagerSnapshot = serde_json::from_slice(&body)?;

        assert_eq!(payload.tracked_slots, 0);
        assert_eq!(payload.active_sessions, 0);
        assert_eq!(payload.counters.starts, 0);
        assert_eq!(payload.counters.reuses, 0);
        assert_eq!(payload.counters.invalidations, 0);
        assert_eq!(payload.counters.crashes, 0);
        assert_eq!(payload.counters.timeouts, 0);
        assert!(payload.sessions.is_empty());

        Ok(())
    }

    #[tokio::test]
    async fn control_plane_route_requires_database() -> Result<(), Box<dyn std::error::Error>> {
        let response = app(AppState::without_database())
            .oneshot(
                Request::builder()
                    .uri("/api/v1/mcp-servers")
                    .body(Body::empty())?,
            )
            .await?;

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);

        let body = response.into_body().collect().await?.to_bytes();
        let payload: ErrorResponse = serde_json::from_slice(&body)?;

        assert_eq!(payload.code, "database_unavailable");

        Ok(())
    }

    #[tokio::test]
    async fn invalid_policy_scope_returns_validation_error()
    -> Result<(), Box<dyn std::error::Error>> {
        let response = app(AppState::without_database())
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/policies")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{
                            "name": "Invalid global policy",
                            "scope_kind": "global",
                            "server_id": 1,
                            "effect": "allow"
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

    #[tokio::test]
    async fn execution_list_route_requires_database() -> Result<(), Box<dyn std::error::Error>> {
        let response = app(AppState::without_database())
            .oneshot(
                Request::builder()
                    .uri("/api/v1/executions?limit=20")
                    .body(Body::empty())?,
            )
            .await?;

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE,);

        let body = response.into_body().collect().await?.to_bytes();

        let payload: ErrorResponse = serde_json::from_slice(&body)?;

        assert_eq!(payload.code, "database_unavailable",);

        Ok(())
    }

    #[tokio::test]
    async fn invalid_execution_list_limit_returns_validation_error()
    -> Result<(), Box<dyn std::error::Error>> {
        let response = app(AppState::without_database())
            .oneshot(
                Request::builder()
                    .uri("/api/v1/executions?limit=0")
                    .body(Body::empty())?,
            )
            .await?;

        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY,);

        let body = response.into_body().collect().await?.to_bytes();

        let payload: ErrorResponse = serde_json::from_slice(&body)?;

        assert_eq!(payload.code, "invalid_request",);

        Ok(())
    }

    #[tokio::test]
    async fn unknown_route_returns_not_found() -> Result<(), Box<dyn std::error::Error>> {
        let response = app(AppState::without_database())
            .oneshot(Request::builder().uri("/unknown").body(Body::empty())?)
            .await?;

        assert_eq!(response.status(), StatusCode::NOT_FOUND);

        Ok(())
    }
}
