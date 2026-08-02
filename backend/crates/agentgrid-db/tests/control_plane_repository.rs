use std::{
    env,
    error::Error,
    time::{SystemTime, UNIX_EPOCH},
};

use agentgrid_db::{
    ApprovalDecision, Database, NewApproval, NewAuditEvent, NewExecution, NewMcpServer, NewPolicy,
    NewTool,
};
use sqlx::PgPool;

#[tokio::test]
#[ignore = "requires the local AgentGrid PostgreSQL database"]
async fn repository_round_trip() -> Result<(), Box<dyn Error>> {
    let database_url = env::var("DATABASE_URL")?;

    let database = Database::connect(&database_url).await?;
    database.run_migrations().await?;

    let repository = database.repository();

    let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();

    let server_name = format!("repository-test-{unique_suffix}");
    let policy_name = format!("repository-policy-{unique_suffix}");

    let server = repository
        .create_mcp_server(&NewMcpServer::new(&server_name, "stdio"))
        .await?;

    let workflow_result: Result<(), Box<dyn Error>> = async {
        let fetched_server = repository
            .get_mcp_server(server.id)
            .await?
            .ok_or("created server was not found")?;

        assert_eq!(fetched_server.name, server_name);

        let tool = repository
            .create_tool(&NewTool::new(server.id, "test_tool"))
            .await?;

        let policy = NewPolicy {
            name: policy_name.clone(),
            scope_kind: "tool".to_owned(),
            server_id: Some(server.id),
            tool_id: Some(tool.id),
            effect: "require_approval".to_owned(),
            priority: 50,
            conditions: serde_json::json!({}),
            enabled: true,
        };

        let policy = repository.create_policy(&policy).await?;

        let mut execution_request = NewExecution::pending(server.id, tool.id, "test-user");

        execution_request.policy_id = Some(policy.id);
        execution_request.input = serde_json::json!({
            "path": "/tmp/agentgrid-test"
        });

        let execution = repository.create_execution(&execution_request).await?;

        let approval = repository
            .request_approval(&NewApproval::pending(execution.id))
            .await?
            .ok_or("approval request was not created")?;

        assert_eq!(approval.status, "pending");

        let awaiting_execution = repository
            .get_execution(execution.id)
            .await?
            .ok_or("awaiting execution was not found")?;

        assert_eq!(awaiting_execution.status, "awaiting_approval");

        let approved = repository
            .decide_approval(
                execution.id,
                ApprovalDecision::Approved,
                "test-reviewer",
                Some("approved during repository test"),
            )
            .await?
            .ok_or("approval decision was not applied")?;

        assert_eq!(approved.status, "approved");

        let approved_execution = repository
            .get_execution(execution.id)
            .await?
            .ok_or("approved execution was not found")?;

        assert_eq!(approved_execution.status, "pending");

        let running = repository
            .start_execution(execution.id)
            .await?
            .ok_or("execution did not start")?;

        assert_eq!(running.status, "running");
        assert!(running.started_at.is_some());

        let mut observed_event = NewAuditEvent::new("test-observer", "execution.observed");

        observed_event.execution_id = Some(execution.id);
        observed_event.details = serde_json::json!({
            "source": "integration-test"
        });

        repository.append_audit_event(&observed_event).await?;

        let completed = repository
            .complete_execution(
                execution.id,
                &serde_json::json!({
                    "result": "success"
                }),
            )
            .await?
            .ok_or("execution did not complete")?;

        assert_eq!(completed.status, "succeeded");
        assert!(completed.completed_at.is_some());
        assert!(completed.duration_ms.is_some());
        assert_eq!(
            completed.output,
            Some(serde_json::json!({
                "result": "success"
            }))
        );

        let audit_events = repository
            .list_audit_events_for_execution(execution.id)
            .await?;

        let event_types: Vec<&str> = audit_events
            .iter()
            .map(|event| event.event_type.as_str())
            .collect();

        assert!(event_types.contains(&"approval.requested"));
        assert!(event_types.contains(&"approval.approved"));
        assert!(event_types.contains(&"execution.started"));
        assert!(event_types.contains(&"execution.observed"));
        assert!(event_types.contains(&"execution.succeeded"));

        let mut rejected_request = NewExecution::pending(server.id, tool.id, "test-user");

        rejected_request.policy_id = Some(policy.id);

        let rejected_execution = repository.create_execution(&rejected_request).await?;

        repository
            .request_approval(&NewApproval::pending(rejected_execution.id))
            .await?
            .ok_or("rejection approval request was not created")?;

        let rejected = repository
            .decide_approval(
                rejected_execution.id,
                ApprovalDecision::Rejected,
                "test-reviewer",
                Some("rejected during repository test"),
            )
            .await?
            .ok_or("rejection decision was not applied")?;

        assert_eq!(rejected.status, "rejected");

        let denied_execution = repository
            .get_execution(rejected_execution.id)
            .await?
            .ok_or("denied execution was not found")?;

        assert_eq!(denied_execution.status, "denied");
        assert!(denied_execution.completed_at.is_some());

        let mut failing_request = NewExecution::pending(server.id, tool.id, "test-user");

        failing_request.policy_id = Some(policy.id);

        let failing_execution = repository.create_execution(&failing_request).await?;

        repository
            .start_execution(failing_execution.id)
            .await?
            .ok_or("failing execution did not start")?;

        let failed = repository
            .fail_execution(failing_execution.id, "simulated execution failure")
            .await?
            .ok_or("execution was not marked as failed")?;

        assert_eq!(failed.status, "failed");
        assert_eq!(
            failed.error_message.as_deref(),
            Some("simulated execution failure")
        );
        assert!(failed.completed_at.is_some());

        Ok(())
    }
    .await;

    let cleanup_result = cleanup_test_server(database.pool(), server.id).await;

    match (workflow_result, cleanup_result) {
        (Err(workflow_error), _) => Err(workflow_error),
        (Ok(()), Err(cleanup_error)) => Err(Box::new(cleanup_error) as Box<dyn Error>),
        (Ok(()), Ok(())) => Ok(()),
    }
}

async fn cleanup_test_server(pool: &PgPool, server_id: i64) -> Result<(), sqlx::Error> {
    let mut transaction = pool.begin().await?;

    sqlx::query(
        r#"
        DELETE FROM agentgrid.audit_events
        WHERE execution_id IN (
            SELECT id
            FROM agentgrid.executions
            WHERE server_id = $1
        )
        "#,
    )
    .bind(server_id)
    .execute(&mut *transaction)
    .await?;

    sqlx::query(
        r#"
        DELETE FROM agentgrid.executions
        WHERE server_id = $1
        "#,
    )
    .bind(server_id)
    .execute(&mut *transaction)
    .await?;

    sqlx::query(
        r#"
        DELETE FROM agentgrid.mcp_servers
        WHERE id = $1
        "#,
    )
    .bind(server_id)
    .execute(&mut *transaction)
    .await?;

    transaction.commit().await
}
