//! Typed SQL operations for AgentGrid control-plane records.

use sqlx::PgPool;

use crate::{
    Approval, AuditEvent, Execution, McpServer, NewApproval, NewAuditEvent, NewExecution,
    NewMcpServer, NewPolicy, NewTool, Policy, Tool,
};

/// Repository for AgentGrid control-plane persistence.
#[derive(Debug, Clone)]
pub struct ControlPlaneRepository {
    pool: PgPool,
}

impl ControlPlaneRepository {
    /// Creates a repository backed by a PostgreSQL connection pool.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Registers an MCP server.
    pub async fn create_mcp_server(&self, server: &NewMcpServer) -> Result<McpServer, sqlx::Error> {
        sqlx::query_as::<_, McpServer>(
            r#"
            INSERT INTO agentgrid.mcp_servers (
                name,
                transport,
                configuration,
                secret_refs,
                enabled
            )
            VALUES ($1, $2, $3, $4, $5)
            RETURNING
                id,
                name,
                transport,
                configuration,
                secret_refs,
                enabled,
                created_at,
                updated_at
            "#,
        )
        .bind(&server.name)
        .bind(&server.transport)
        .bind(&server.configuration)
        .bind(&server.secret_refs)
        .bind(server.enabled)
        .fetch_one(&self.pool)
        .await
    }

    /// Retrieves an MCP server by its identifier.
    pub async fn get_mcp_server(&self, server_id: i64) -> Result<Option<McpServer>, sqlx::Error> {
        sqlx::query_as::<_, McpServer>(
            r#"
            SELECT
                id,
                name,
                transport,
                configuration,
                secret_refs,
                enabled,
                created_at,
                updated_at
            FROM agentgrid.mcp_servers
            WHERE id = $1
            "#,
        )
        .bind(server_id)
        .fetch_optional(&self.pool)
        .await
    }

    /// Lists registered MCP servers in creation order.
    pub async fn list_mcp_servers(&self) -> Result<Vec<McpServer>, sqlx::Error> {
        sqlx::query_as::<_, McpServer>(
            r#"
            SELECT
                id,
                name,
                transport,
                configuration,
                secret_refs,
                enabled,
                created_at,
                updated_at
            FROM agentgrid.mcp_servers
            ORDER BY id
            "#,
        )
        .fetch_all(&self.pool)
        .await
    }

    /// Deletes an MCP server.
    ///
    /// Related tools and policies are deleted by database constraints.
    pub async fn delete_mcp_server(&self, server_id: i64) -> Result<bool, sqlx::Error> {
        let result = sqlx::query(
            r#"
            DELETE FROM agentgrid.mcp_servers
            WHERE id = $1
            "#,
        )
        .bind(server_id)
        .execute(&self.pool)
        .await?;

        Ok(result.rows_affected() == 1)
    }

    /// Registers a tool discovered from an MCP server.
    pub async fn create_tool(&self, tool: &NewTool) -> Result<Tool, sqlx::Error> {
        sqlx::query_as::<_, Tool>(
            r#"
            INSERT INTO agentgrid.tools (
                server_id,
                name,
                description,
                input_schema,
                annotations,
                enabled
            )
            VALUES ($1, $2, $3, $4, $5, $6)
            RETURNING
                id,
                server_id,
                name,
                description,
                input_schema,
                annotations,
                enabled,
                discovered_at,
                updated_at
            "#,
        )
        .bind(tool.server_id)
        .bind(&tool.name)
        .bind(&tool.description)
        .bind(&tool.input_schema)
        .bind(&tool.annotations)
        .bind(tool.enabled)
        .fetch_one(&self.pool)
        .await
    }

    /// Lists tools registered for an MCP server.
    pub async fn list_tools_by_server(&self, server_id: i64) -> Result<Vec<Tool>, sqlx::Error> {
        sqlx::query_as::<_, Tool>(
            r#"
            SELECT
                id,
                server_id,
                name,
                description,
                input_schema,
                annotations,
                enabled,
                discovered_at,
                updated_at
            FROM agentgrid.tools
            WHERE server_id = $1
            ORDER BY id
            "#,
        )
        .bind(server_id)
        .fetch_all(&self.pool)
        .await
    }

    /// Creates a control-plane policy.
    pub async fn create_policy(&self, policy: &NewPolicy) -> Result<Policy, sqlx::Error> {
        sqlx::query_as::<_, Policy>(
            r#"
            INSERT INTO agentgrid.policies (
                name,
                scope_kind,
                server_id,
                tool_id,
                effect,
                priority,
                conditions,
                enabled
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            RETURNING
                id,
                name,
                scope_kind,
                server_id,
                tool_id,
                effect,
                priority,
                conditions,
                enabled,
                created_at,
                updated_at
            "#,
        )
        .bind(&policy.name)
        .bind(&policy.scope_kind)
        .bind(policy.server_id)
        .bind(policy.tool_id)
        .bind(&policy.effect)
        .bind(policy.priority)
        .bind(&policy.conditions)
        .bind(policy.enabled)
        .fetch_one(&self.pool)
        .await
    }

    /// Lists enabled policies in evaluation order.
    pub async fn list_active_policies(&self) -> Result<Vec<Policy>, sqlx::Error> {
        sqlx::query_as::<_, Policy>(
            r#"
            SELECT
                id,
                name,
                scope_kind,
                server_id,
                tool_id,
                effect,
                priority,
                conditions,
                enabled,
                created_at,
                updated_at
            FROM agentgrid.policies
            WHERE enabled = TRUE
            ORDER BY priority, id
            "#,
        )
        .fetch_all(&self.pool)
        .await
    }

    /// Creates a pending or policy-resolved execution record.
    pub async fn create_execution(
        &self,
        execution: &NewExecution,
    ) -> Result<Execution, sqlx::Error> {
        sqlx::query_as::<_, Execution>(
            r#"
            INSERT INTO agentgrid.executions (
                server_id,
                tool_id,
                policy_id,
                status,
                requested_by,
                input
            )
            VALUES ($1, $2, $3, $4, $5, $6)
            RETURNING
                id,
                server_id,
                tool_id,
                policy_id,
                status,
                requested_by,
                input,
                output,
                error_message,
                requested_at,
                started_at,
                completed_at,
                duration_ms,
                updated_at
            "#,
        )
        .bind(execution.server_id)
        .bind(execution.tool_id)
        .bind(execution.policy_id)
        .bind(&execution.status)
        .bind(&execution.requested_by)
        .bind(&execution.input)
        .fetch_one(&self.pool)
        .await
    }

    /// Retrieves an execution by its identifier.
    pub async fn get_execution(&self, execution_id: i64) -> Result<Option<Execution>, sqlx::Error> {
        sqlx::query_as::<_, Execution>(
            r#"
            SELECT
                id,
                server_id,
                tool_id,
                policy_id,
                status,
                requested_by,
                input,
                output,
                error_message,
                requested_at,
                started_at,
                completed_at,
                duration_ms,
                updated_at
            FROM agentgrid.executions
            WHERE id = $1
            "#,
        )
        .bind(execution_id)
        .fetch_optional(&self.pool)
        .await
    }

    /// Creates a pending approval request.
    pub async fn create_approval(&self, approval: &NewApproval) -> Result<Approval, sqlx::Error> {
        sqlx::query_as::<_, Approval>(
            r#"
            INSERT INTO agentgrid.approvals (
                execution_id,
                expires_at
            )
            VALUES ($1, $2)
            RETURNING
                id,
                execution_id,
                status,
                requested_at,
                decided_at,
                decided_by,
                decision_reason,
                expires_at,
                updated_at
            "#,
        )
        .bind(approval.execution_id)
        .bind(approval.expires_at)
        .fetch_one(&self.pool)
        .await
    }

    /// Retrieves the approval request for an execution.
    pub async fn get_approval_for_execution(
        &self,
        execution_id: i64,
    ) -> Result<Option<Approval>, sqlx::Error> {
        sqlx::query_as::<_, Approval>(
            r#"
            SELECT
                id,
                execution_id,
                status,
                requested_at,
                decided_at,
                decided_by,
                decision_reason,
                expires_at,
                updated_at
            FROM agentgrid.approvals
            WHERE execution_id = $1
            "#,
        )
        .bind(execution_id)
        .fetch_optional(&self.pool)
        .await
    }

    /// Appends an immutable audit event.
    pub async fn append_audit_event(
        &self,
        event: &NewAuditEvent,
    ) -> Result<AuditEvent, sqlx::Error> {
        sqlx::query_as::<_, AuditEvent>(
            r#"
            INSERT INTO agentgrid.audit_events (
                execution_id,
                actor,
                event_type,
                details
            )
            VALUES ($1, $2, $3, $4)
            RETURNING
                id,
                execution_id,
                actor,
                event_type,
                details,
                created_at
            "#,
        )
        .bind(event.execution_id)
        .bind(&event.actor)
        .bind(&event.event_type)
        .bind(&event.details)
        .fetch_one(&self.pool)
        .await
    }

    /// Lists audit events for an execution in chronological order.
    pub async fn list_audit_events_for_execution(
        &self,
        execution_id: i64,
    ) -> Result<Vec<AuditEvent>, sqlx::Error> {
        sqlx::query_as::<_, AuditEvent>(
            r#"
            SELECT
                id,
                execution_id,
                actor,
                event_type,
                details,
                created_at
            FROM agentgrid.audit_events
            WHERE execution_id = $1
            ORDER BY created_at, id
            "#,
        )
        .bind(execution_id)
        .fetch_all(&self.pool)
        .await
    }
}
