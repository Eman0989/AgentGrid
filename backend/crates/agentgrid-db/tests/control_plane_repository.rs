use std::{
    env,
    error::Error,
    time::{SystemTime, UNIX_EPOCH},
};

use agentgrid_db::{
    ApprovalDecision, Database, NewApproval, NewAuditEvent, NewExecution, NewMcpServer, NewPolicy,
    NewTool, PolicyResolution,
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

        let list_actor = format!("execution-list-test-{unique_suffix}");

        let older_list_execution = repository
            .create_execution(&NewExecution::pending(
                server.id,
                tool.id,
                list_actor.clone(),
            ))
            .await?;

        let newer_list_execution = repository
            .create_execution(&NewExecution::pending(
                server.id,
                tool.id,
                list_actor.clone(),
            ))
            .await?;

        let listed_executions = repository.list_executions(10_000).await?;

        let matching_execution_ids = listed_executions
            .iter()
            .filter(|execution| execution.requested_by == list_actor)
            .map(|execution| execution.id)
            .collect::<Vec<_>>();

        assert_eq!(
            matching_execution_ids,
            vec![newer_list_execution.id, older_list_execution.id,],
        );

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

#[tokio::test]
#[ignore = "requires the local AgentGrid PostgreSQL database"]
async fn policy_resolved_execution_round_trip() -> Result<(), Box<dyn Error>> {
    let database_url = env::var("DATABASE_URL")?;

    let database = Database::connect(&database_url).await?;
    database.run_migrations().await?;

    let repository = database.repository();

    let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();

    let server_name = format!("policy-resolution-server-{unique_suffix}");

    let server = repository
        .create_mcp_server(&NewMcpServer::new(&server_name, "stdio"))
        .await?;

    let workflow_result: Result<(), Box<dyn Error>> = async {
        let tool = repository
            .create_tool(&NewTool::new(server.id, "policy_resolution_tool"))
            .await?;

        let allow_policy_request = NewPolicy {
            name: format!("policy-resolution-allow-{unique_suffix}"),
            scope_kind: "tool".to_owned(),
            server_id: Some(server.id),
            tool_id: Some(tool.id),
            effect: "allow".to_owned(),
            priority: 10,
            conditions: serde_json::json!({}),
            enabled: true,
        };

        let deny_policy_request = NewPolicy {
            name: format!("policy-resolution-deny-{unique_suffix}"),
            scope_kind: "tool".to_owned(),
            server_id: Some(server.id),
            tool_id: Some(tool.id),
            effect: "deny".to_owned(),
            priority: 20,
            conditions: serde_json::json!({}),
            enabled: true,
        };

        let approval_policy_request = NewPolicy {
            name: format!("policy-resolution-approval-{unique_suffix}"),
            scope_kind: "tool".to_owned(),
            server_id: Some(server.id),
            tool_id: Some(tool.id),
            effect: "require_approval".to_owned(),
            priority: 30,
            conditions: serde_json::json!({}),
            enabled: true,
        };

        let allow_policy = repository.create_policy(&allow_policy_request).await?;

        let deny_policy = repository.create_policy(&deny_policy_request).await?;

        let approval_policy = repository.create_policy(&approval_policy_request).await?;

        let mut allow_request = NewExecution::pending(server.id, tool.id, "policy-test-user");

        allow_request.policy_id = Some(allow_policy.id);
        allow_request.status = "denied".to_owned();
        allow_request.input = serde_json::json!({
            "operation": "allow"
        });

        let allowed = repository
            .create_policy_resolved_execution(&allow_request, &PolicyResolution::Allow)
            .await?;

        assert_eq!(allowed.execution.status, "pending");
        assert_eq!(allowed.execution.policy_id, Some(allow_policy.id));
        assert!(allowed.execution.completed_at.is_none());
        assert!(allowed.execution.error_message.is_none());
        assert!(allowed.approval.is_none());

        let allowed_events = repository
            .list_audit_events_for_execution(allowed.execution.id)
            .await?;

        assert!(
            allowed_events
                .iter()
                .any(|event| { event.event_type == "policy.allowed" })
        );

        let denial_reason = "Denied by the policy integration test";

        let mut deny_request = NewExecution::pending(server.id, tool.id, "policy-test-user");

        deny_request.policy_id = Some(deny_policy.id);
        deny_request.input = serde_json::json!({
            "operation": "deny"
        });

        let denied = repository
            .create_policy_resolved_execution(
                &deny_request,
                &PolicyResolution::Deny {
                    reason: denial_reason.to_owned(),
                },
            )
            .await?;

        assert_eq!(denied.execution.status, "denied");
        assert_eq!(denied.execution.policy_id, Some(deny_policy.id));
        assert_eq!(
            denied.execution.error_message.as_deref(),
            Some(denial_reason)
        );
        assert!(denied.execution.completed_at.is_some());
        assert!(denied.approval.is_none());

        let denied_events = repository
            .list_audit_events_for_execution(denied.execution.id)
            .await?;

        assert!(
            denied_events
                .iter()
                .any(|event| { event.event_type == "policy.denied" })
        );

        let mut approval_request = NewExecution::pending(server.id, tool.id, "policy-test-user");

        approval_request.policy_id = Some(approval_policy.id);

        approval_request.input = serde_json::json!({
            "operation": "require-approval"
        });

        let awaiting = repository
            .create_policy_resolved_execution(&approval_request, &PolicyResolution::RequireApproval)
            .await?;

        assert_eq!(awaiting.execution.status, "awaiting_approval");
        assert_eq!(awaiting.execution.policy_id, Some(approval_policy.id));
        assert!(awaiting.execution.completed_at.is_none());
        assert!(awaiting.execution.error_message.is_none());

        let approval = awaiting
            .approval
            .as_ref()
            .ok_or("pending approval was not returned")?;

        assert_eq!(approval.status, "pending");
        assert_eq!(approval.execution_id, awaiting.execution.id);

        let stored_approval = repository
            .get_approval_for_execution(awaiting.execution.id)
            .await?
            .ok_or("stored approval was not found")?;

        assert_eq!(stored_approval.id, approval.id);
        assert_eq!(stored_approval.status, "pending");

        let approval_events = repository
            .list_audit_events_for_execution(awaiting.execution.id)
            .await?;

        assert!(
            approval_events
                .iter()
                .any(|event| { event.event_type == "approval.requested" })
        );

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

#[tokio::test]
#[ignore = "requires the local AgentGrid PostgreSQL database"]
async fn tool_synchronization_preserves_identifiers() -> Result<(), Box<dyn Error>> {
    let database_url = env::var("DATABASE_URL")?;

    let database = Database::connect(&database_url).await?;
    database.run_migrations().await?;

    let repository = database.repository();

    let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();

    let server = repository
        .create_mcp_server(&NewMcpServer::new(
            format!("tool-sync-server-{unique_suffix}"),
            "stdio",
        ))
        .await?;

    let workflow_result: Result<(), Box<dyn Error>> = async {
        let mut alpha = NewTool::new(server.id, "alpha_tool");

        alpha.description = Some("Initial alpha description".to_owned());

        alpha.input_schema = serde_json::json!({
            "type": "object",
            "properties": {
                "value": {
                    "type": "string"
                }
            }
        });

        let beta = NewTool::new(server.id, "beta_tool");

        let initial_tools = vec![alpha.clone(), beta];

        let first_sync = repository
            .synchronize_tools(server.id, &initial_tools)
            .await?
            .ok_or("server was not found during first sync")?;

        assert_eq!(first_sync.len(), 2);

        let alpha_id = first_sync
            .iter()
            .find(|tool| tool.name == "alpha_tool")
            .ok_or("alpha tool was not synchronized")?
            .id;

        let beta_id = first_sync
            .iter()
            .find(|tool| tool.name == "beta_tool")
            .ok_or("beta tool was not synchronized")?
            .id;

        alpha.description = Some("Updated alpha description".to_owned());

        alpha.annotations = serde_json::json!({
            "readOnlyHint": true
        });

        let gamma = NewTool::new(server.id, "gamma_tool");

        let second_tools = vec![alpha.clone(), gamma];

        let second_sync = repository
            .synchronize_tools(server.id, &second_tools)
            .await?
            .ok_or("server was not found during second sync")?;

        assert_eq!(second_sync.len(), 3);

        let synchronized_alpha = second_sync
            .iter()
            .find(|tool| tool.name == "alpha_tool")
            .ok_or("updated alpha tool was not found")?;

        assert_eq!(synchronized_alpha.id, alpha_id);
        assert!(synchronized_alpha.enabled);
        assert_eq!(
            synchronized_alpha.description.as_deref(),
            Some("Updated alpha description"),
        );
        assert_eq!(
            synchronized_alpha.annotations,
            serde_json::json!({
                "readOnlyHint": true
            }),
        );

        let disabled_beta = second_sync
            .iter()
            .find(|tool| tool.name == "beta_tool")
            .ok_or("disabled beta tool was not retained")?;

        assert_eq!(disabled_beta.id, beta_id);
        assert!(!disabled_beta.enabled);

        let beta_reappeared = NewTool::new(server.id, "beta_tool");

        let third_tools = vec![alpha, beta_reappeared];

        let third_sync = repository
            .synchronize_tools(server.id, &third_tools)
            .await?
            .ok_or("server was not found during third sync")?;

        let reenabled_beta = third_sync
            .iter()
            .find(|tool| tool.name == "beta_tool")
            .ok_or("reappearing beta tool was not found")?;

        assert_eq!(reenabled_beta.id, beta_id);
        assert!(reenabled_beta.enabled);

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

#[tokio::test]
#[ignore = "requires the local AgentGrid PostgreSQL database"]
async fn mcp_server_update_round_trip() -> Result<(), Box<dyn Error>> {
    let database_url = env::var("DATABASE_URL")?;

    let database = Database::connect(&database_url).await?;
    database.run_migrations().await?;

    let repository = database.repository();

    let unique_suffix = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();

    let server = repository
        .create_mcp_server(&NewMcpServer::new(
            format!("server-update-{unique_suffix}"),
            "stdio",
        ))
        .await?;

    let workflow_result: Result<(), Box<dyn Error>> = async {
        let updated_name = format!("server-updated-{unique_suffix}");

        let updated_request = NewMcpServer {
            name: updated_name.clone(),
            transport: "stdio".to_owned(),
            configuration: serde_json::json!({
                "command": "/usr/bin/python3",
                "args": ["server.py"]
            }),
            secret_refs: serde_json::json!(["MCP_API_KEY"]),
            enabled: false,
        };

        let updated = repository
            .update_mcp_server(server.id, &updated_request)
            .await?
            .ok_or("updated server was not returned")?;

        assert_eq!(updated.id, server.id);
        assert_eq!(updated.name, updated_name);
        assert_eq!(updated.transport, "stdio");
        assert_eq!(
            updated.configuration,
            serde_json::json!({
                "command": "/usr/bin/python3",
                "args": ["server.py"]
            }),
        );
        assert_eq!(updated.secret_refs, serde_json::json!(["MCP_API_KEY"]),);
        assert!(!updated.enabled);
        assert_eq!(updated.created_at, server.created_at);

        let fetched = repository
            .get_mcp_server(server.id)
            .await?
            .ok_or("updated server was not persisted")?;

        assert_eq!(fetched, updated);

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
