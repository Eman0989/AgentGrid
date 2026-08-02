//! Typed database models for the AgentGrid control plane.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;

/// A registered MCP server.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, PartialEq)]
pub struct McpServer {
    pub id: i64,
    pub name: String,
    pub transport: String,
    pub configuration: Value,
    pub secret_refs: Value,
    pub enabled: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Data required to register an MCP server.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NewMcpServer {
    pub name: String,
    pub transport: String,
    pub configuration: Value,
    pub secret_refs: Value,
    pub enabled: bool,
}

impl NewMcpServer {
    /// Creates a new enabled MCP server registration.
    #[must_use]
    pub fn new(name: impl Into<String>, transport: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            transport: transport.into(),
            configuration: Value::Object(Default::default()),
            secret_refs: Value::Array(Vec::new()),
            enabled: true,
        }
    }
}

/// A tool discovered from an MCP server.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, PartialEq)]
pub struct Tool {
    pub id: i64,
    pub server_id: i64,
    pub name: String,
    pub description: Option<String>,
    pub input_schema: Value,
    pub annotations: Value,
    pub enabled: bool,
    pub discovered_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Data required to register a discovered tool.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NewTool {
    pub server_id: i64,
    pub name: String,
    pub description: Option<String>,
    pub input_schema: Value,
    pub annotations: Value,
    pub enabled: bool,
}

impl NewTool {
    /// Creates a new enabled tool registration.
    #[must_use]
    pub fn new(server_id: i64, name: impl Into<String>) -> Self {
        Self {
            server_id,
            name: name.into(),
            description: None,
            input_schema: Value::Object(Default::default()),
            annotations: Value::Object(Default::default()),
            enabled: true,
        }
    }
}

/// An allow, deny, or approval policy.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, PartialEq)]
pub struct Policy {
    pub id: i64,
    pub name: String,
    pub scope_kind: String,
    pub server_id: Option<i64>,
    pub tool_id: Option<i64>,
    pub effect: String,
    pub priority: i32,
    pub conditions: Value,
    pub enabled: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Data required to create a policy.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NewPolicy {
    pub name: String,
    pub scope_kind: String,
    pub server_id: Option<i64>,
    pub tool_id: Option<i64>,
    pub effect: String,
    pub priority: i32,
    pub conditions: Value,
    pub enabled: bool,
}

impl NewPolicy {
    /// Creates a global policy with the default priority.
    #[must_use]
    pub fn global(name: impl Into<String>, effect: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            scope_kind: "global".to_owned(),
            server_id: None,
            tool_id: None,
            effect: effect.into(),
            priority: 100,
            conditions: Value::Object(Default::default()),
            enabled: true,
        }
    }
}

/// A requested MCP tool execution.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, PartialEq)]
pub struct Execution {
    pub id: i64,
    pub server_id: i64,
    pub tool_id: i64,
    pub policy_id: Option<i64>,
    pub status: String,
    pub requested_by: String,
    pub input: Value,
    pub output: Option<Value>,
    pub error_message: Option<String>,
    pub requested_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub duration_ms: Option<i64>,
    pub updated_at: DateTime<Utc>,
}

/// Data required to request a tool execution.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NewExecution {
    pub server_id: i64,
    pub tool_id: i64,
    pub policy_id: Option<i64>,
    pub status: String,
    pub requested_by: String,
    pub input: Value,
}

impl NewExecution {
    /// Creates a pending execution request.
    #[must_use]
    pub fn pending(server_id: i64, tool_id: i64, requested_by: impl Into<String>) -> Self {
        Self {
            server_id,
            tool_id,
            policy_id: None,
            status: "pending".to_owned(),
            requested_by: requested_by.into(),
            input: Value::Object(Default::default()),
        }
    }
}

/// The policy-engine outcome applied while creating an execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolicyResolution {
    /// The execution may proceed without human review.
    Allow,
    /// The execution is rejected before it can start.
    Deny { reason: String },
    /// The execution must wait for an approval decision.
    RequireApproval,
}

/// An execution and any approval created by one atomic policy decision.
#[derive(Debug, Clone, PartialEq)]
pub struct PolicyResolvedExecution {
    pub execution: Execution,
    pub approval: Option<Approval>,
}

/// An approval request associated with an execution.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, PartialEq)]
pub struct Approval {
    pub id: i64,
    pub execution_id: i64,
    pub status: String,
    pub requested_at: DateTime<Utc>,
    pub decided_at: Option<DateTime<Utc>>,
    pub decided_by: Option<String>,
    pub decision_reason: Option<String>,
    pub expires_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
}

/// Data required to request approval for an execution.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NewApproval {
    pub execution_id: i64,
    pub expires_at: Option<DateTime<Utc>>,
}

impl NewApproval {
    /// Creates a pending approval request.
    #[must_use]
    pub const fn pending(execution_id: i64) -> Self {
        Self {
            execution_id,
            expires_at: None,
        }
    }
}

/// An immutable operational or security audit event.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, PartialEq)]
pub struct AuditEvent {
    pub id: i64,
    pub execution_id: Option<i64>,
    pub actor: String,
    pub event_type: String,
    pub details: Value,
    pub created_at: DateTime<Utc>,
}

/// Data required to append an audit event.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NewAuditEvent {
    pub execution_id: Option<i64>,
    pub actor: String,
    pub event_type: String,
    pub details: Value,
}

impl NewAuditEvent {
    /// Creates an audit event without execution-specific details.
    #[must_use]
    pub fn new(actor: impl Into<String>, event_type: impl Into<String>) -> Self {
        Self {
            execution_id: None,
            actor: actor.into(),
            event_type: event_type.into(),
            details: Value::Object(Default::default()),
        }
    }
}

/// A final human or automated approval decision.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalDecision {
    Approved,
    Rejected,
}

impl ApprovalDecision {
    /// Returns the database representation of the decision.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Approved => "approved",
            Self::Rejected => "rejected",
        }
    }

    /// Returns the execution state produced by the decision.
    #[must_use]
    pub const fn execution_status(self) -> &'static str {
        match self {
            Self::Approved => "pending",
            Self::Rejected => "denied",
        }
    }

    /// Returns the audit-event type for the decision.
    #[must_use]
    pub const fn audit_event_type(self) -> &'static str {
        match self {
            Self::Approved => "approval.approved",
            Self::Rejected => "approval.rejected",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{NewApproval, NewAuditEvent, NewExecution, NewMcpServer, NewPolicy, NewTool};

    #[test]
    fn new_server_is_enabled_by_default() {
        let server = NewMcpServer::new("filesystem", "stdio");

        assert_eq!(server.name, "filesystem");
        assert_eq!(server.transport, "stdio");
        assert!(server.enabled);
        assert!(server.configuration.is_object());
        assert!(server.secret_refs.is_array());
    }

    #[test]
    fn new_tool_is_enabled_by_default() {
        let tool = NewTool::new(42, "read_file");

        assert_eq!(tool.server_id, 42);
        assert_eq!(tool.name, "read_file");
        assert!(tool.enabled);
        assert!(tool.input_schema.is_object());
    }

    #[test]
    fn global_policy_has_valid_scope() {
        let policy = NewPolicy::global("default deny", "deny");

        assert_eq!(policy.scope_kind, "global");
        assert_eq!(policy.effect, "deny");
        assert!(policy.server_id.is_none());
        assert!(policy.tool_id.is_none());
    }

    #[test]
    fn execution_starts_pending() {
        let execution = NewExecution::pending(1, 2, "user@example.com");

        assert_eq!(execution.status, "pending");
        assert_eq!(execution.requested_by, "user@example.com");
    }

    #[test]
    fn approval_starts_without_expiration() {
        let approval = NewApproval::pending(7);

        assert_eq!(approval.execution_id, 7);
        assert!(approval.expires_at.is_none());
    }

    #[test]
    fn audit_event_uses_object_details() {
        let event = NewAuditEvent::new("system", "server.registered");

        assert_eq!(event.actor, "system");
        assert_eq!(event.event_type, "server.registered");
        assert!(event.details.is_object());
    }
}
