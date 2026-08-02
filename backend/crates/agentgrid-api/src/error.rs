//! Structured HTTP errors returned by the AgentGrid API.

use std::fmt::Display;

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

/// JSON error body returned by API endpoints.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ErrorResponse {
    pub code: String,
    pub message: String,
}

/// Internal API error containing an HTTP status and public error body.
#[derive(Debug)]
pub(crate) struct ApiError {
    status: StatusCode,
    body: ErrorResponse,
}

impl ApiError {
    /// Returned when a route requires PostgreSQL but no database is configured.
    pub(crate) fn database_unavailable() -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            body: ErrorResponse {
                code: "database_unavailable".to_owned(),
                message: "The AgentGrid database is not available".to_owned(),
            },
        }
    }

    /// Returned when a requested resource does not exist.
    pub(crate) fn not_found(resource: &str, resource_id: i64) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            body: ErrorResponse {
                code: "not_found".to_owned(),
                message: format!("{resource} {resource_id} was not found"),
            },
        }
    }

    /// Returned when a request contains invalid data.
    pub(crate) fn invalid_request(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            body: ErrorResponse {
                code: "invalid_request".to_owned(),
                message: message.into(),
            },
        }
    }

    /// Returned when a resource cannot perform the requested transition.
    pub(crate) fn conflict(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::CONFLICT,
            body: ErrorResponse {
                code: "conflict".to_owned(),
                message: message.into(),
            },
        }
    }

    /// Converts a database failure into a controlled API response.
    pub(crate) fn database(error: impl Display) -> Self {
        tracing::error!(%error, "control-plane database operation failed");

        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            body: ErrorResponse {
                code: "database_error".to_owned(),
                message: "The database operation could not be completed".to_owned(),
            },
        }
    }

    /// Converts an MCP gateway failure into a controlled API response.
    pub(crate) fn mcp_gateway(error: impl Display) -> Self {
        tracing::error!(%error, "MCP gateway operation failed");

        Self {
            status: StatusCode::BAD_GATEWAY,
            body: ErrorResponse {
                code: "mcp_gateway_error".to_owned(),
                message: "The MCP server operation could not be completed".to_owned(),
            },
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(self.body)).into_response()
    }
}
