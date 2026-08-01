//! HTTP routes and response models for the AgentGrid API.

use agentgrid_core::ExecutionState;
use axum::{Json, Router, routing::get};
use serde::{Deserialize, Serialize};
use tower_http::trace::TraceLayer;

/// Default development address used by the AgentGrid API.
pub const DEFAULT_ADDRESS: &str = "127.0.0.1:8080";

/// Response returned by the health-check endpoint.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HealthResponse {
    pub status: String,
    pub service: String,
    pub version: String,
}

/// Response returned by the versioned API status endpoint.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApiStatusResponse {
    pub status: String,
    pub service: String,
    pub api_version: String,
    pub accepting_requests: bool,
}

/// Creates the AgentGrid HTTP router.
pub fn app() -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/api/v1/status", get(api_status))
        .layer(TraceLayer::new_for_http())
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_owned(),
        service: "agentgrid-api".to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
    })
}

async fn api_status() -> Json<ApiStatusResponse> {
    let initial_state = ExecutionState::Pending;

    Json(ApiStatusResponse {
        status: "operational".to_owned(),
        service: "agentgrid-api".to_owned(),
        api_version: "v1".to_owned(),
        accepting_requests: !initial_state.is_terminal(),
    })
}

#[cfg(test)]
mod tests {
    use super::{ApiStatusResponse, HealthResponse, app};
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    #[tokio::test]
    async fn health_route_returns_ok() -> Result<(), Box<dyn std::error::Error>> {
        let response = app()
            .oneshot(Request::builder().uri("/health").body(Body::empty())?)
            .await?;

        assert_eq!(response.status(), StatusCode::OK);

        let body = response.into_body().collect().await?.to_bytes();
        let payload: HealthResponse = serde_json::from_slice(&body)?;

        assert_eq!(payload.status, "ok");
        assert_eq!(payload.service, "agentgrid-api");
        assert_eq!(payload.version, env!("CARGO_PKG_VERSION"));

        Ok(())
    }

    #[tokio::test]
    async fn status_route_returns_operational_state() -> Result<(), Box<dyn std::error::Error>> {
        let response = app()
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
        assert!(payload.accepting_requests);

        Ok(())
    }

    #[tokio::test]
    async fn unknown_route_returns_not_found() -> Result<(), Box<dyn std::error::Error>> {
        let response = app()
            .oneshot(Request::builder().uri("/unknown").body(Body::empty())?)
            .await?;

        assert_eq!(response.status(), StatusCode::NOT_FOUND);

        Ok(())
    }
}
