//! Typed SQL operations for AgentGrid control-plane records.

use sqlx::PgPool;

use crate::{
    Approval, AuditEvent, Execution, McpServer, NewApproval, NewAuditEvent, NewExecution,
    NewMcpServer, NewPolicy, NewTool, Policy, PolicyResolution, PolicyResolvedExecution, Tool,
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

    /// Updates an existing MCP server registration.
    pub async fn update_mcp_server(
        &self,
        server_id: i64,
        server: &NewMcpServer,
    ) -> Result<Option<McpServer>, sqlx::Error> {
        sqlx::query_as::<_, McpServer>(
            r#"
            UPDATE agentgrid.mcp_servers
            SET
                name = $2,
                transport = $3,
                configuration = $4,
                secret_refs = $5,
                enabled = $6
            WHERE id = $1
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
        .bind(server_id)
        .bind(server.name.trim())
        .bind(server.transport.trim())
        .bind(&server.configuration)
        .bind(&server.secret_refs)
        .bind(server.enabled)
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

    /// Synchronizes the tools currently advertised by an MCP server.
    ///
    /// Existing rows are updated in place so tool identifiers remain stable.
    /// Tools no longer advertised by the server are retained but disabled.
    pub async fn synchronize_tools(
        &self,
        server_id: i64,
        tools: &[NewTool],
    ) -> Result<Option<Vec<Tool>>, sqlx::Error> {
        let mut transaction = self.pool.begin().await?;

        let server_exists = sqlx::query_scalar::<_, i64>(
            r#"
            SELECT id
            FROM agentgrid.mcp_servers
            WHERE id = $1
            FOR UPDATE
            "#,
        )
        .bind(server_id)
        .fetch_optional(&mut *transaction)
        .await?;

        if server_exists.is_none() {
            transaction.rollback().await?;
            return Ok(None);
        }

        sqlx::query(
            r#"
            UPDATE agentgrid.tools
            SET enabled = FALSE
            WHERE server_id = $1
            "#,
        )
        .bind(server_id)
        .execute(&mut *transaction)
        .await?;

        for tool in tools {
            sqlx::query(
                r#"
                INSERT INTO agentgrid.tools (
                    server_id,
                    name,
                    description,
                    input_schema,
                    annotations,
                    enabled
                )
                VALUES ($1, $2, $3, $4, $5, TRUE)
                ON CONFLICT (server_id, name)
                DO UPDATE SET
                    description = EXCLUDED.description,
                    input_schema = EXCLUDED.input_schema,
                    annotations = EXCLUDED.annotations,
                    enabled = TRUE
                "#,
            )
            .bind(server_id)
            .bind(tool.name.trim())
            .bind(&tool.description)
            .bind(&tool.input_schema)
            .bind(&tool.annotations)
            .execute(&mut *transaction)
            .await?;
        }

        let synchronized_tools = sqlx::query_as::<_, Tool>(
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
        .fetch_all(&mut *transaction)
        .await?;

        transaction.commit().await?;

        Ok(Some(synchronized_tools))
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

    /// Retrieves a policy by its identifier.
    pub async fn get_policy(&self, policy_id: i64) -> Result<Option<Policy>, sqlx::Error> {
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
            WHERE id = $1
            "#,
        )
        .bind(policy_id)
        .fetch_optional(&self.pool)
        .await
    }

    /// Lists all policies in evaluation order.
    pub async fn list_policies(&self) -> Result<Vec<Policy>, sqlx::Error> {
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
            ORDER BY priority, id
            "#,
        )
        .fetch_all(&self.pool)
        .await
    }

    /// Updates an existing control-plane policy.
    pub async fn update_policy(
        &self,
        policy_id: i64,
        policy: &NewPolicy,
    ) -> Result<Option<Policy>, sqlx::Error> {
        sqlx::query_as::<_, Policy>(
            r#"
            UPDATE agentgrid.policies
            SET
                name = $2,
                scope_kind = $3,
                server_id = $4,
                tool_id = $5,
                effect = $6,
                priority = $7,
                conditions = $8,
                enabled = $9
            WHERE id = $1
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
        .bind(policy_id)
        .bind(policy.name.trim())
        .bind(&policy.scope_kind)
        .bind(policy.server_id)
        .bind(policy.tool_id)
        .bind(&policy.effect)
        .bind(policy.priority)
        .bind(&policy.conditions)
        .bind(policy.enabled)
        .fetch_optional(&self.pool)
        .await
    }

    /// Deletes a control-plane policy.
    pub async fn delete_policy(&self, policy_id: i64) -> Result<bool, sqlx::Error> {
        let result = sqlx::query(
            r#"
            DELETE FROM agentgrid.policies
            WHERE id = $1
            "#,
        )
        .bind(policy_id)
        .execute(&self.pool)
        .await?;

        Ok(result.rows_affected() == 1)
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

    /// Lists executions from newest to oldest.
    pub async fn list_executions(&self, limit: i64) -> Result<Vec<Execution>, sqlx::Error> {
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
            ORDER BY requested_at DESC, id DESC
            LIMIT $1
            "#,
        )
        .bind(limit)
        .fetch_all(&self.pool)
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

impl ControlPlaneRepository {
    /// Moves a pending execution into approval review.
    ///
    /// The execution update, approval creation, and audit event are committed
    /// atomically.
    pub async fn request_approval(
        &self,
        request: &NewApproval,
    ) -> Result<Option<Approval>, sqlx::Error> {
        let mut transaction = self.pool.begin().await?;

        let execution = sqlx::query_as::<_, Execution>(
            r#"
            UPDATE agentgrid.executions
            SET status = 'awaiting_approval'
            WHERE id = $1
              AND status = 'pending'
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
        .bind(request.execution_id)
        .fetch_optional(&mut *transaction)
        .await?;

        let Some(execution) = execution else {
            transaction.rollback().await?;
            return Ok(None);
        };

        let approval = sqlx::query_as::<_, Approval>(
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
        .bind(request.execution_id)
        .bind(request.expires_at)
        .fetch_one(&mut *transaction)
        .await?;

        let details = serde_json::json!({
            "approval_id": approval.id,
            "expires_at": approval.expires_at.as_ref(),
        });

        sqlx::query(
            r#"
            INSERT INTO agentgrid.audit_events (
                execution_id,
                actor,
                event_type,
                details
            )
            VALUES ($1, $2, 'approval.requested', $3)
            "#,
        )
        .bind(execution.id)
        .bind(&execution.requested_by)
        .bind(details)
        .execute(&mut *transaction)
        .await?;

        transaction.commit().await?;

        Ok(Some(approval))
    }

    /// Applies an approval or rejection decision atomically.
    pub async fn decide_approval(
        &self,
        execution_id: i64,
        decision: crate::ApprovalDecision,
        decided_by: &str,
        decision_reason: Option<&str>,
    ) -> Result<Option<Approval>, sqlx::Error> {
        let mut transaction = self.pool.begin().await?;

        let approval = sqlx::query_as::<_, Approval>(
            r#"
            UPDATE agentgrid.approvals
            SET
                status = $2,
                decided_at = NOW(),
                decided_by = $3,
                decision_reason = $4
            WHERE execution_id = $1
              AND status = 'pending'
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
        .bind(execution_id)
        .bind(decision.as_str())
        .bind(decided_by)
        .bind(decision_reason)
        .fetch_optional(&mut *transaction)
        .await?;

        let Some(approval) = approval else {
            transaction.rollback().await?;
            return Ok(None);
        };

        let execution_update = sqlx::query(
            r#"
            UPDATE agentgrid.executions
            SET
                status = $2,
                completed_at = CASE
                    WHEN $2 = 'denied' THEN NOW()
                    ELSE NULL
                END,
                error_message = CASE
                    WHEN $2 = 'denied'
                    THEN COALESCE(
                        $3,
                        'Execution rejected during approval'
                    )
                    ELSE NULL
                END
            WHERE id = $1
              AND status = 'awaiting_approval'
            "#,
        )
        .bind(execution_id)
        .bind(decision.execution_status())
        .bind(decision_reason)
        .execute(&mut *transaction)
        .await?;

        if execution_update.rows_affected() != 1 {
            transaction.rollback().await?;
            return Ok(None);
        }

        let details = serde_json::json!({
            "approval_id": approval.id,
            "decision": decision.as_str(),
            "reason": decision_reason,
        });

        sqlx::query(
            r#"
            INSERT INTO agentgrid.audit_events (
                execution_id,
                actor,
                event_type,
                details
            )
            VALUES ($1, $2, $3, $4)
            "#,
        )
        .bind(execution_id)
        .bind(decided_by)
        .bind(decision.audit_event_type())
        .bind(details)
        .execute(&mut *transaction)
        .await?;

        transaction.commit().await?;

        Ok(Some(approval))
    }

    /// Starts an approved or otherwise pending execution.
    pub async fn start_execution(
        &self,
        execution_id: i64,
    ) -> Result<Option<Execution>, sqlx::Error> {
        let mut transaction = self.pool.begin().await?;

        let execution = sqlx::query_as::<_, Execution>(
            r#"
            UPDATE agentgrid.executions
            SET
                status = 'running',
                started_at = COALESCE(started_at, NOW()),
                completed_at = NULL,
                error_message = NULL
            WHERE id = $1
              AND status = 'pending'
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
        .bind(execution_id)
        .fetch_optional(&mut *transaction)
        .await?;

        let Some(execution) = execution else {
            transaction.rollback().await?;
            return Ok(None);
        };

        sqlx::query(
            r#"
            INSERT INTO agentgrid.audit_events (
                execution_id,
                actor,
                event_type,
                details
            )
            VALUES (
                $1,
                'system',
                'execution.started',
                '{"status":"running"}'::jsonb
            )
            "#,
        )
        .bind(execution_id)
        .execute(&mut *transaction)
        .await?;

        transaction.commit().await?;

        Ok(Some(execution))
    }

    /// Marks a running execution as successful.
    pub async fn complete_execution(
        &self,
        execution_id: i64,
        output: &serde_json::Value,
    ) -> Result<Option<Execution>, sqlx::Error> {
        let mut transaction = self.pool.begin().await?;

        let execution = sqlx::query_as::<_, Execution>(
            r#"
            UPDATE agentgrid.executions
            SET
                status = 'succeeded',
                output = $2,
                error_message = NULL,
                completed_at = NOW(),
                duration_ms = GREATEST(
                    0,
                    (
                        EXTRACT(
                            EPOCH FROM (NOW() - started_at)
                        ) * 1000
                    )::BIGINT
                )
            WHERE id = $1
              AND status = 'running'
              AND started_at IS NOT NULL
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
        .bind(execution_id)
        .bind(output)
        .fetch_optional(&mut *transaction)
        .await?;

        let Some(execution) = execution else {
            transaction.rollback().await?;
            return Ok(None);
        };

        sqlx::query(
            r#"
            INSERT INTO agentgrid.audit_events (
                execution_id,
                actor,
                event_type,
                details
            )
            VALUES (
                $1,
                'system',
                'execution.succeeded',
                '{"status":"succeeded"}'::jsonb
            )
            "#,
        )
        .bind(execution_id)
        .execute(&mut *transaction)
        .await?;

        transaction.commit().await?;

        Ok(Some(execution))
    }

    /// Marks a running execution as failed.
    pub async fn fail_execution(
        &self,
        execution_id: i64,
        error_message: &str,
    ) -> Result<Option<Execution>, sqlx::Error> {
        let mut transaction = self.pool.begin().await?;

        let execution = sqlx::query_as::<_, Execution>(
            r#"
            UPDATE agentgrid.executions
            SET
                status = 'failed',
                output = NULL,
                error_message = $2,
                completed_at = NOW(),
                duration_ms = GREATEST(
                    0,
                    (
                        EXTRACT(
                            EPOCH FROM (NOW() - started_at)
                        ) * 1000
                    )::BIGINT
                )
            WHERE id = $1
              AND status = 'running'
              AND started_at IS NOT NULL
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
        .bind(execution_id)
        .bind(error_message)
        .fetch_optional(&mut *transaction)
        .await?;

        let Some(execution) = execution else {
            transaction.rollback().await?;
            return Ok(None);
        };

        let details = serde_json::json!({
            "status": "failed",
            "error": error_message,
        });

        sqlx::query(
            r#"
            INSERT INTO agentgrid.audit_events (
                execution_id,
                actor,
                event_type,
                details
            )
            VALUES ($1, 'system', 'execution.failed', $2)
            "#,
        )
        .bind(execution_id)
        .bind(details)
        .execute(&mut *transaction)
        .await?;

        transaction.commit().await?;

        Ok(Some(execution))
    }
}

impl ControlPlaneRepository {
    /// Creates an execution and persists its policy outcome atomically.
    ///
    /// An approval record is created only when the policy resolution
    /// requires human review. The execution, approval, and audit event
    /// are committed together.
    pub async fn create_policy_resolved_execution(
        &self,
        request: &NewExecution,
        resolution: &PolicyResolution,
    ) -> Result<PolicyResolvedExecution, sqlx::Error> {
        let mut transaction = self.pool.begin().await?;

        let (status, event_type, error_message, audit_actor): (&str, &str, Option<&str>, &str) =
            match resolution {
                PolicyResolution::Allow => ("pending", "policy.allowed", None, "policy-engine"),
                PolicyResolution::Deny { reason } => (
                    "denied",
                    "policy.denied",
                    Some(reason.as_str()),
                    "policy-engine",
                ),
                PolicyResolution::RequireApproval => (
                    "awaiting_approval",
                    "approval.requested",
                    None,
                    request.requested_by.as_str(),
                ),
            };

        let execution = sqlx::query_as::<_, Execution>(
            r#"
            INSERT INTO agentgrid.executions (
                server_id,
                tool_id,
                policy_id,
                status,
                requested_by,
                input,
                error_message,
                completed_at
            )
            VALUES (
                $1,
                $2,
                $3,
                $4,
                $5,
                $6,
                $7,
                CASE
                    WHEN $4 = 'denied' THEN NOW()
                    ELSE NULL
                END
            )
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
        .bind(request.server_id)
        .bind(request.tool_id)
        .bind(request.policy_id)
        .bind(status)
        .bind(&request.requested_by)
        .bind(&request.input)
        .bind(error_message)
        .fetch_one(&mut *transaction)
        .await?;

        let approval = match resolution {
            PolicyResolution::RequireApproval => {
                let approval = sqlx::query_as::<_, Approval>(
                    r#"
                    INSERT INTO agentgrid.approvals (
                        execution_id
                    )
                    VALUES ($1)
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
                .bind(execution.id)
                .fetch_one(&mut *transaction)
                .await?;

                Some(approval)
            }
            PolicyResolution::Allow | PolicyResolution::Deny { .. } => None,
        };

        let details = match resolution {
            PolicyResolution::Allow => serde_json::json!({
                "policy_id": execution.policy_id,
                "decision": "allow",
                "status": execution.status,
                "requested_by": execution.requested_by,
            }),
            PolicyResolution::Deny { reason } => serde_json::json!({
                "policy_id": execution.policy_id,
                "decision": "deny",
                "status": execution.status,
                "reason": reason,
                "requested_by": execution.requested_by,
            }),
            PolicyResolution::RequireApproval => serde_json::json!({
                "policy_id": execution.policy_id,
                "decision": "require_approval",
                "status": execution.status,
                "approval_id": approval
                    .as_ref()
                    .map(|approval| approval.id),
                "expires_at": approval
                    .as_ref()
                    .and_then(|approval| approval.expires_at.as_ref()),
                "requested_by": execution.requested_by,
            }),
        };

        sqlx::query(
            r#"
            INSERT INTO agentgrid.audit_events (
                execution_id,
                actor,
                event_type,
                details
            )
            VALUES ($1, $2, $3, $4)
            "#,
        )
        .bind(execution.id)
        .bind(audit_actor)
        .bind(event_type)
        .bind(details)
        .execute(&mut *transaction)
        .await?;

        transaction.commit().await?;

        Ok(PolicyResolvedExecution {
            execution,
            approval,
        })
    }
}
