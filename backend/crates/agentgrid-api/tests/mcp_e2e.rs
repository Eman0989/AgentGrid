use std::{env, error::Error, io, path::Path};

use agentgrid_api::{AppState, app};
use agentgrid_db::Database;
use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

#[tokio::test]
#[ignore = "requires an isolated PostgreSQL database and the built AgentGrid demo MCP server"]
async fn real_stdio_mcp_dispatch_succeeds_end_to_end() -> Result<(), Box<dyn Error>> {
    let database_url = required_env("DATABASE_URL")?;
    let demo_path = required_env("AGENTGRID_DEMO_MCP_PATH")?;

    if !Path::new(&demo_path).is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("demo MCP binary does not exist at {demo_path}"),
        )
        .into());
    }

    let database = Database::connect(&database_url).await?;
    database.run_migrations().await?;

    let router = app(AppState::new(database));

    let server = expect_json(
        &router,
        Method::POST,
        "/api/v1/mcp-servers",
        Some(json!({
            "name": "AgentGrid MCP E2E Demo",
            "transport": "stdio",
            "configuration": {
                "command": demo_path,
                "args": [],
                "env": {},
                "timeout_ms": 30000
            },
            "secret_refs": [],
            "enabled": true
        })),
        StatusCode::CREATED,
    )
    .await?;

    let server_id = id(&server)?;

    let tools = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/mcp-servers/{server_id}/discover-tools"),
        None,
        StatusCode::OK,
    )
    .await?;

    let echo_tool = tools
        .as_array()
        .and_then(|tools| {
            tools
                .iter()
                .find(|tool| tool.get("name").and_then(Value::as_str) == Some("echo"))
        })
        .ok_or_else(|| invalid_data(format!("echo tool was not discovered: {tools}")))?;

    let tool_id = id(echo_tool)?;

    let policy = expect_json(
        &router,
        Method::POST,
        "/api/v1/policies",
        Some(json!({
            "name": "Allow MCP E2E echo",
            "scope_kind": "tool",
            "server_id": server_id,
            "tool_id": tool_id,
            "effect": "allow",
            "priority": 1,
            "conditions": {},
            "enabled": true
        })),
        StatusCode::CREATED,
    )
    .await?;

    let policy_id = id(&policy)?;
    let message = "AgentGrid deterministic MCP E2E";

    let execution = expect_json(
        &router,
        Method::POST,
        "/api/v1/executions",
        Some(json!({
            "server_id": server_id,
            "tool_id": tool_id,
            "requested_by": "agentgrid-e2e-test",
            "input": {
                "message": message
            }
        })),
        StatusCode::CREATED,
    )
    .await?;

    assert_eq!(
        execution.get("status").and_then(Value::as_str),
        Some("pending")
    );

    assert_eq!(
        execution.get("policy_id").and_then(Value::as_i64),
        Some(policy_id)
    );

    let execution_id = id(&execution)?;

    let dispatched = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{execution_id}/dispatch"),
        None,
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        dispatched.get("status").and_then(Value::as_str),
        Some("succeeded"),
        "unexpected dispatch response: {dispatched}"
    );

    let output = dispatched
        .get("output")
        .filter(|value| !value.is_null())
        .ok_or_else(|| invalid_data(format!("missing MCP output: {dispatched}")))?;

    let structured = output
        .get("structuredContent")
        .or_else(|| output.get("structured_content"))
        .ok_or_else(|| invalid_data(format!("missing structured MCP output: {output}")))?;

    assert_eq!(
        structured.get("message").and_then(Value::as_str),
        Some(message),
        "the real MCP echo result was not persisted: {output}"
    );

    let events = expect_json(
        &router,
        Method::GET,
        &format!("/api/v1/executions/{execution_id}/audit-events"),
        None,
        StatusCode::OK,
    )
    .await?;

    let events = events
        .as_array()
        .ok_or_else(|| invalid_data(format!("audit response was not an array: {events}")))?;

    assert!(
        events.len() >= 3,
        "expected lifecycle audit events: {events:?}"
    );

    assert!(
        events.iter().all(|event| {
            event.get("execution_id").and_then(Value::as_i64) == Some(execution_id)
        }),
        "audit events belonged to another execution: {events:?}"
    );

    Ok(())
}

#[tokio::test]
#[ignore = "requires an isolated PostgreSQL database and the built AgentGrid demo MCP server"]
async fn deny_policy_blocks_execution_before_dispatch() -> Result<(), Box<dyn Error>> {
    let demo_path = required_env("AGENTGRID_DEMO_MCP_PATH")?;
    let router = test_router().await?;

    let (server_id, tools) =
        register_demo_server(&router, &demo_path, "AgentGrid MCP Deny E2E").await?;

    let tool_id = tool_id_by_name(&tools, "echo")?;

    let policy_id =
        create_tool_policy(&router, server_id, tool_id, "Deny MCP E2E echo", "deny").await?;

    let execution = create_execution(
        &router,
        server_id,
        tool_id,
        "agentgrid-deny-e2e",
        json!({
            "message": "This request must not reach the MCP process"
        }),
    )
    .await?;

    assert_eq!(
        execution.get("status").and_then(Value::as_str),
        Some("denied"),
        "deny policy did not block the execution: {execution}"
    );

    assert_eq!(
        execution.get("policy_id").and_then(Value::as_i64),
        Some(policy_id)
    );

    assert!(
        execution
            .get("completed_at")
            .is_some_and(|value| !value.is_null()),
        "denied execution did not receive a completion timestamp: {execution}"
    );

    assert!(
        execution
            .get("error_message")
            .and_then(Value::as_str)
            .is_some_and(|message| message.contains("denied")),
        "deny reason was not persisted: {execution}"
    );

    let execution_id = id(&execution)?;

    let conflict = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{execution_id}/dispatch"),
        None,
        StatusCode::CONFLICT,
    )
    .await?;

    assert_eq!(
        conflict.get("code").and_then(Value::as_str),
        Some("conflict")
    );

    let events = load_audit_events(&router, execution_id).await?;

    assert_event_type(&events, "policy.denied");

    assert!(
        !events.iter().any(|event| {
            event.get("event_type").and_then(Value::as_str) == Some("execution.started")
        }),
        "a denied execution unexpectedly started: {events:?}"
    );

    Ok(())
}

#[tokio::test]
#[ignore = "requires an isolated PostgreSQL database and the built AgentGrid demo MCP server"]
async fn approval_policy_supports_approval_and_rejection() -> Result<(), Box<dyn Error>> {
    let demo_path = required_env("AGENTGRID_DEMO_MCP_PATH")?;
    let router = test_router().await?;

    let (server_id, tools) =
        register_demo_server(&router, &demo_path, "AgentGrid MCP Approval E2E").await?;

    let tool_id = tool_id_by_name(&tools, "echo")?;

    let policy_id = create_tool_policy(
        &router,
        server_id,
        tool_id,
        "Require approval for MCP E2E echo",
        "require_approval",
    )
    .await?;

    let approved_execution = create_execution(
        &router,
        server_id,
        tool_id,
        "agentgrid-approval-e2e",
        json!({
            "message": "Approved MCP request"
        }),
    )
    .await?;

    assert_eq!(
        approved_execution.get("status").and_then(Value::as_str),
        Some("awaiting_approval")
    );

    assert_eq!(
        approved_execution.get("policy_id").and_then(Value::as_i64),
        Some(policy_id)
    );

    let approved_execution_id = id(&approved_execution)?;

    let pending_approval = expect_json(
        &router,
        Method::GET,
        &format!("/api/v1/executions/{approved_execution_id}/approval"),
        None,
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        pending_approval.get("status").and_then(Value::as_str),
        Some("pending")
    );

    let approved = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{approved_execution_id}/approval/decision"),
        Some(json!({
            "decision": "approved",
            "decided_by": "agentgrid-e2e-reviewer",
            "decision_reason": "Approved by the deterministic E2E test"
        })),
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        approved.get("status").and_then(Value::as_str),
        Some("approved")
    );

    let pending_execution = expect_json(
        &router,
        Method::GET,
        &format!("/api/v1/executions/{approved_execution_id}"),
        None,
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        pending_execution.get("status").and_then(Value::as_str),
        Some("pending")
    );

    let dispatched = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{approved_execution_id}/dispatch"),
        None,
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        dispatched.get("status").and_then(Value::as_str),
        Some("succeeded"),
        "approved execution did not dispatch successfully: {dispatched}"
    );

    let approved_events = load_audit_events(&router, approved_execution_id).await?;

    assert_event_type(&approved_events, "approval.requested");
    assert_event_type(&approved_events, "approval.approved");
    assert_event_type(&approved_events, "execution.started");
    assert_event_type(&approved_events, "execution.succeeded");

    let rejected_execution = create_execution(
        &router,
        server_id,
        tool_id,
        "agentgrid-rejection-e2e",
        json!({
            "message": "Rejected MCP request"
        }),
    )
    .await?;

    assert_eq!(
        rejected_execution.get("status").and_then(Value::as_str),
        Some("awaiting_approval")
    );

    let rejected_execution_id = id(&rejected_execution)?;
    let rejection_reason = "Rejected by the deterministic E2E reviewer";

    let rejected = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{rejected_execution_id}/approval/decision"),
        Some(json!({
            "decision": "rejected",
            "decided_by": "agentgrid-e2e-reviewer",
            "decision_reason": rejection_reason
        })),
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        rejected.get("status").and_then(Value::as_str),
        Some("rejected")
    );

    let denied_execution = expect_json(
        &router,
        Method::GET,
        &format!("/api/v1/executions/{rejected_execution_id}"),
        None,
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        denied_execution.get("status").and_then(Value::as_str),
        Some("denied")
    );

    assert_eq!(
        denied_execution
            .get("error_message")
            .and_then(Value::as_str),
        Some(rejection_reason)
    );

    expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{rejected_execution_id}/dispatch"),
        None,
        StatusCode::CONFLICT,
    )
    .await?;

    let rejected_events = load_audit_events(&router, rejected_execution_id).await?;

    assert_event_type(&rejected_events, "approval.requested");
    assert_event_type(&rejected_events, "approval.rejected");

    assert!(
        !rejected_events.iter().any(|event| {
            event.get("event_type").and_then(Value::as_str) == Some("execution.started")
        }),
        "a rejected execution unexpectedly started: {rejected_events:?}"
    );

    Ok(())
}

#[tokio::test]
#[ignore = "requires an isolated PostgreSQL database and the built AgentGrid demo MCP server"]
async fn mcp_tool_error_marks_execution_as_failed() -> Result<(), Box<dyn Error>> {
    let demo_path = required_env("AGENTGRID_DEMO_MCP_PATH")?;
    let router = test_router().await?;

    let (server_id, tools) =
        register_demo_server(&router, &demo_path, "AgentGrid MCP Failure E2E").await?;

    let tool_id = tool_id_by_name(&tools, "return_error")?;

    create_tool_policy(
        &router,
        server_id,
        tool_id,
        "Allow MCP E2E error tool",
        "allow",
    )
    .await?;

    let execution = create_execution(
        &router,
        server_id,
        tool_id,
        "agentgrid-failure-e2e",
        json!({
            "message": "Deterministic MCP tool error"
        }),
    )
    .await?;

    assert_eq!(
        execution.get("status").and_then(Value::as_str),
        Some("pending")
    );

    let execution_id = id(&execution)?;

    let failed = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{execution_id}/dispatch"),
        None,
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        failed.get("status").and_then(Value::as_str),
        Some("failed"),
        "tool-level MCP error did not fail the execution: {failed}"
    );

    assert!(
        failed.get("output").is_some_and(Value::is_null),
        "failed execution unexpectedly retained output: {failed}"
    );

    assert_eq!(
        failed.get("error_message").and_then(Value::as_str),
        Some("MCP tool returned an error response")
    );

    assert!(
        failed
            .get("completed_at")
            .is_some_and(|value| !value.is_null())
    );

    let events = load_audit_events(&router, execution_id).await?;

    assert_event_type(&events, "policy.allowed");
    assert_event_type(&events, "execution.started");
    assert_event_type(&events, "execution.failed");

    Ok(())
}

#[tokio::test]
#[ignore = "requires an isolated PostgreSQL database and the built AgentGrid demo MCP server"]
async fn invalid_tool_input_is_rejected_before_execution_creation() -> Result<(), Box<dyn Error>> {
    let demo_path = required_env("AGENTGRID_DEMO_MCP_PATH")?;
    let router = test_router().await?;

    let (server_id, tools) =
        register_demo_server(&router, &demo_path, "AgentGrid MCP Validation E2E").await?;

    let tool_id = tool_id_by_name(&tools, "echo")?;

    create_tool_policy(
        &router,
        server_id,
        tool_id,
        "Allow MCP E2E validation tool",
        "allow",
    )
    .await?;

    let requested_by = "agentgrid-invalid-input-e2e";

    let error = expect_json(
        &router,
        Method::POST,
        "/api/v1/executions",
        Some(json!({
            "server_id": server_id,
            "tool_id": tool_id,
            "requested_by": requested_by,
            "input": {}
        })),
        StatusCode::UNPROCESSABLE_ENTITY,
    )
    .await?;

    assert_eq!(
        error.get("code").and_then(Value::as_str),
        Some("invalid_request")
    );

    let executions = expect_json(
        &router,
        Method::GET,
        "/api/v1/executions?limit=100",
        None,
        StatusCode::OK,
    )
    .await?;

    let executions = executions.as_array().ok_or_else(|| {
        invalid_data(format!(
            "execution-list response was not an array: {executions}"
        ))
    })?;

    assert!(
        executions.iter().all(|execution| {
            execution.get("requested_by").and_then(Value::as_str) != Some(requested_by)
        }),
        "invalid input unexpectedly created an execution: {executions:?}"
    );

    Ok(())
}

#[tokio::test]
#[ignore = "requires an isolated PostgreSQL database and the built AgentGrid demo MCP server"]
async fn missing_mcp_executable_marks_execution_as_failed() -> Result<(), Box<dyn Error>> {
    let demo_path = required_env("AGENTGRID_DEMO_MCP_PATH")?;
    let router = test_router().await?;

    let (server_id, tools) =
        register_demo_server(&router, &demo_path, "AgentGrid Missing Executable E2E").await?;

    let tool_id = tool_id_by_name(&tools, "echo")?;

    create_tool_policy(
        &router,
        server_id,
        tool_id,
        "Allow missing-executable MCP E2E",
        "allow",
    )
    .await?;

    let missing_command = "/agentgrid/nonexistent/agentgrid-mcp-server";

    let updated_server = expect_json(
        &router,
        Method::PATCH,
        &format!("/api/v1/mcp-servers/{server_id}"),
        Some(json!({
            "configuration": {
                "command": missing_command,
                "args": [],
                "env": {},
                "timeout_ms": 1000
            }
        })),
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        updated_server
            .pointer("/configuration/command")
            .and_then(Value::as_str),
        Some(missing_command),
        "the failing MCP configuration was not persisted: {updated_server}"
    );

    let execution = create_execution(
        &router,
        server_id,
        tool_id,
        "agentgrid-missing-executable-e2e",
        json!({
            "message": "This tool call must fail during process spawn"
        }),
    )
    .await?;

    assert_eq!(
        execution.get("status").and_then(Value::as_str),
        Some("pending")
    );

    let execution_id = id(&execution)?;

    let failed = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{execution_id}/dispatch"),
        None,
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        failed.get("status").and_then(Value::as_str),
        Some("failed"),
        "spawn failure did not fail the execution: {failed}"
    );

    assert!(
        failed.get("output").is_some_and(Value::is_null),
        "spawn failure unexpectedly persisted output: {failed}"
    );

    assert!(
        failed
            .get("completed_at")
            .is_some_and(|value| !value.is_null()),
        "spawn failure did not complete the execution: {failed}"
    );

    let error_message = failed
        .get("error_message")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            invalid_data(format!(
                "spawn failure did not persist an error message: {failed}"
            ))
        })?;

    assert!(
        error_message.starts_with("MCP dispatch failed: could not start MCP server:"),
        "unexpected spawn-failure message: {error_message}"
    );

    let events = load_audit_events(&router, execution_id).await?;

    assert_event_type(&events, "policy.allowed");
    assert_event_type(&events, "execution.started");
    assert_event_type(&events, "execution.failed");

    assert!(
        !events.iter().any(|event| {
            event.get("event_type").and_then(Value::as_str) == Some("execution.succeeded")
        }),
        "failed transport unexpectedly recorded success: {events:?}"
    );

    Ok(())
}

#[tokio::test]
#[ignore = "requires an isolated PostgreSQL database and the built AgentGrid demo MCP server"]
async fn mcp_initialization_timeout_marks_execution_as_failed() -> Result<(), Box<dyn Error>> {
    let demo_path = required_env("AGENTGRID_DEMO_MCP_PATH")?;
    let router = test_router().await?;

    let (server_id, tools) =
        register_demo_server(&router, &demo_path, "AgentGrid MCP Timeout E2E").await?;

    let tool_id = tool_id_by_name(&tools, "echo")?;

    create_tool_policy(
        &router,
        server_id,
        tool_id,
        "Allow MCP initialization-timeout E2E",
        "allow",
    )
    .await?;

    let updated_server = expect_json(
        &router,
        Method::PATCH,
        &format!("/api/v1/mcp-servers/{server_id}"),
        Some(json!({
            "configuration": {
                "command": "/bin/sh",
                "args": ["-c", "sleep 5"],
                "env": {},
                "timeout_ms": 100
            }
        })),
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        updated_server
            .pointer("/configuration/timeout_ms")
            .and_then(Value::as_u64),
        Some(100),
        "timeout configuration was not persisted: {updated_server}"
    );

    let execution = create_execution(
        &router,
        server_id,
        tool_id,
        "agentgrid-timeout-e2e",
        json!({
            "message": "This MCP process must time out during initialization"
        }),
    )
    .await?;

    let execution_id = id(&execution)?;

    let failed = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{execution_id}/dispatch"),
        None,
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        failed.get("status").and_then(Value::as_str),
        Some("failed"),
        "initialization timeout did not fail the execution: {failed}"
    );

    assert!(
        failed.get("output").is_some_and(Value::is_null),
        "timed-out execution unexpectedly retained output: {failed}"
    );

    let error_message = failed
        .get("error_message")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            invalid_data(format!(
                "initialization timeout did not persist an error: {failed}"
            ))
        })?;

    assert_eq!(
        error_message,
        "MCP dispatch failed: MCP initialization timed out after 100 milliseconds"
    );

    let events = load_audit_events(&router, execution_id).await?;

    assert_event_type(&events, "policy.allowed");
    assert_event_type(&events, "execution.started");
    assert_event_type(&events, "execution.failed");

    assert!(
        !events.iter().any(|event| {
            event.get("event_type").and_then(Value::as_str) == Some("execution.succeeded")
        }),
        "timed-out transport unexpectedly recorded success: {events:?}"
    );

    Ok(())
}

#[tokio::test]
#[ignore = "requires an isolated PostgreSQL database and the built AgentGrid demo MCP server"]
async fn mcp_process_exit_during_initialization_marks_execution_as_failed()
-> Result<(), Box<dyn Error>> {
    let demo_path = required_env("AGENTGRID_DEMO_MCP_PATH")?;
    let router = test_router().await?;

    let (server_id, tools) =
        register_demo_server(&router, &demo_path, "AgentGrid MCP Process Exit E2E").await?;

    let tool_id = tool_id_by_name(&tools, "echo")?;

    create_tool_policy(
        &router,
        server_id,
        tool_id,
        "Allow MCP process-exit E2E",
        "allow",
    )
    .await?;

    let updated_server = expect_json(
        &router,
        Method::PATCH,
        &format!("/api/v1/mcp-servers/{server_id}"),
        Some(json!({
            "configuration": {
                "command": "/bin/sh",
                "args": ["-c", "exit 7"],
                "env": {},
                "timeout_ms": 1000
            }
        })),
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        updated_server
            .pointer("/configuration/command")
            .and_then(Value::as_str),
        Some("/bin/sh"),
        "process-exit configuration was not persisted: {updated_server}"
    );

    let execution = create_execution(
        &router,
        server_id,
        tool_id,
        "agentgrid-process-exit-e2e",
        json!({
            "message": "This MCP process exits before initialization"
        }),
    )
    .await?;

    let execution_id = id(&execution)?;

    let failed = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{execution_id}/dispatch"),
        None,
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        failed.get("status").and_then(Value::as_str),
        Some("failed"),
        "unexpected process exit did not fail the execution: {failed}"
    );

    assert!(
        failed.get("output").is_some_and(Value::is_null),
        "process-exit failure unexpectedly retained output: {failed}"
    );

    let error_message = failed
        .get("error_message")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            invalid_data(format!(
                "process-exit failure did not persist an error: {failed}"
            ))
        })?;

    assert!(
        error_message.starts_with("MCP dispatch failed: could not initialize MCP client:"),
        "unexpected process-exit error: {error_message}"
    );

    let events = load_audit_events(&router, execution_id).await?;

    assert_event_type(&events, "policy.allowed");
    assert_event_type(&events, "execution.started");
    assert_event_type(&events, "execution.failed");

    assert!(
        !events.iter().any(|event| {
            event.get("event_type").and_then(Value::as_str) == Some("execution.succeeded")
        }),
        "terminated transport unexpectedly recorded success: {events:?}"
    );

    Ok(())
}

#[tokio::test]
#[ignore = "requires an isolated PostgreSQL database and the built AgentGrid demo MCP server"]
async fn malformed_mcp_protocol_response_marks_execution_as_failed() -> Result<(), Box<dyn Error>> {
    let demo_path = required_env("AGENTGRID_DEMO_MCP_PATH")?;
    let router = test_router().await?;

    let (server_id, tools) =
        register_demo_server(&router, &demo_path, "AgentGrid Malformed MCP E2E").await?;

    let tool_id = tool_id_by_name(&tools, "echo")?;

    create_tool_policy(
        &router,
        server_id,
        tool_id,
        "Allow malformed MCP protocol E2E",
        "allow",
    )
    .await?;

    let updated_server = expect_json(
        &router,
        Method::PATCH,
        &format!("/api/v1/mcp-servers/{server_id}"),
        Some(json!({
            "configuration": {
                "command": "/bin/sh",
                "args": [
                    "-c",
                    "echo not-valid-json"
                ],
                "env": {},
                "timeout_ms": 1000
            }
        })),
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        updated_server
            .pointer("/configuration/command")
            .and_then(Value::as_str),
        Some("/bin/sh"),
        "malformed-protocol configuration was not persisted: {updated_server}"
    );

    let execution = create_execution(
        &router,
        server_id,
        tool_id,
        "agentgrid-malformed-protocol-e2e",
        json!({
            "message": "The MCP process must emit malformed protocol output"
        }),
    )
    .await?;

    assert_eq!(
        execution.get("status").and_then(Value::as_str),
        Some("pending")
    );

    let execution_id = id(&execution)?;

    let failed = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{execution_id}/dispatch"),
        None,
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        failed.get("status").and_then(Value::as_str),
        Some("failed"),
        "malformed MCP output did not fail the execution: {failed}"
    );

    assert!(
        failed.get("output").is_some_and(Value::is_null),
        "malformed MCP output unexpectedly persisted execution output: {failed}"
    );

    assert!(
        failed
            .get("completed_at")
            .is_some_and(|value| !value.is_null()),
        "malformed-protocol execution was not completed: {failed}"
    );

    let error_message = failed
        .get("error_message")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            invalid_data(format!(
                "malformed MCP output did not persist an error: {failed}"
            ))
        })?;

    assert!(
        error_message.starts_with("MCP dispatch failed: could not initialize MCP client:"),
        "unexpected malformed-protocol error: {error_message}"
    );

    let events = load_audit_events(&router, execution_id).await?;

    assert_event_type(&events, "policy.allowed");
    assert_event_type(&events, "execution.started");
    assert_event_type(&events, "execution.failed");

    assert!(
        !events.iter().any(|event| {
            event.get("event_type").and_then(Value::as_str) == Some("execution.succeeded")
        }),
        "malformed transport unexpectedly recorded success: {events:?}"
    );

    Ok(())
}

#[tokio::test]
#[ignore = "requires an isolated PostgreSQL database and the built AgentGrid demo MCP server"]
async fn repeated_dispatch_preserves_terminal_state_and_audit_integrity()
-> Result<(), Box<dyn Error>> {
    let demo_path = required_env("AGENTGRID_DEMO_MCP_PATH")?;
    let router = test_router().await?;

    let (server_id, tools) =
        register_demo_server(&router, &demo_path, "AgentGrid Repeated Dispatch E2E").await?;

    let tool_id = tool_id_by_name(&tools, "echo")?;

    create_tool_policy(
        &router,
        server_id,
        tool_id,
        "Allow repeated-dispatch lifecycle E2E",
        "allow",
    )
    .await?;

    let execution = create_execution(
        &router,
        server_id,
        tool_id,
        "agentgrid-repeated-dispatch-e2e",
        json!({
            "message": "This execution must succeed exactly once"
        }),
    )
    .await?;

    let execution_id = id(&execution)?;

    let succeeded = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{execution_id}/dispatch"),
        None,
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        succeeded.get("status").and_then(Value::as_str),
        Some("succeeded")
    );

    let repeated_dispatch = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{execution_id}/dispatch"),
        None,
        StatusCode::CONFLICT,
    )
    .await?;

    assert_eq!(
        repeated_dispatch.get("code").and_then(Value::as_str),
        Some("conflict")
    );

    let repeated_start = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{execution_id}/start"),
        None,
        StatusCode::CONFLICT,
    )
    .await?;

    assert_eq!(
        repeated_start.get("code").and_then(Value::as_str),
        Some("conflict")
    );

    let final_execution = expect_json(
        &router,
        Method::GET,
        &format!("/api/v1/executions/{execution_id}"),
        None,
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        final_execution.get("status").and_then(Value::as_str),
        Some("succeeded"),
        "repeated transitions changed the terminal state: {final_execution}"
    );

    assert!(
        final_execution
            .get("completed_at")
            .is_some_and(|value| !value.is_null())
    );

    let events = load_audit_events(&router, execution_id).await?;

    assert_eq!(event_type_count(&events, "policy.allowed"), 1);
    assert_eq!(event_type_count(&events, "execution.started"), 1);
    assert_eq!(event_type_count(&events, "execution.succeeded"), 1);
    assert_eq!(event_type_count(&events, "execution.failed"), 0);

    let event_types: Vec<&str> = events
        .iter()
        .filter_map(|event| event.get("event_type").and_then(Value::as_str))
        .collect();

    let allowed_position = event_types
        .iter()
        .position(|event_type| *event_type == "policy.allowed")
        .ok_or_else(|| invalid_data(format!("missing policy.allowed: {events:?}")))?;

    let started_position = event_types
        .iter()
        .position(|event_type| *event_type == "execution.started")
        .ok_or_else(|| invalid_data(format!("missing execution.started: {events:?}")))?;

    let succeeded_position = event_types
        .iter()
        .position(|event_type| *event_type == "execution.succeeded")
        .ok_or_else(|| invalid_data(format!("missing execution.succeeded: {events:?}")))?;

    assert!(
        allowed_position < started_position && started_position < succeeded_position,
        "execution audit events were not chronologically ordered: {event_types:?}"
    );

    Ok(())
}

#[tokio::test]
#[ignore = "requires an isolated PostgreSQL database and the built AgentGrid demo MCP server"]
async fn concurrent_dispatch_allows_exactly_one_execution() -> Result<(), Box<dyn Error>> {
    let demo_path = required_env("AGENTGRID_DEMO_MCP_PATH")?;
    let router = test_router().await?;

    let (server_id, tools) =
        register_demo_server(&router, &demo_path, "AgentGrid Concurrent Dispatch E2E").await?;

    let tool_id = tool_id_by_name(&tools, "echo")?;

    create_tool_policy(
        &router,
        server_id,
        tool_id,
        "Allow concurrent-dispatch lifecycle E2E",
        "allow",
    )
    .await?;

    let execution = create_execution(
        &router,
        server_id,
        tool_id,
        "agentgrid-concurrent-dispatch-e2e",
        json!({
            "message": "Only one concurrent dispatch may run"
        }),
    )
    .await?;

    let execution_id = id(&execution)?;
    let uri = format!("/api/v1/executions/{execution_id}/dispatch");

    let first_request = request_json(&router, Method::POST, &uri, None);

    let second_request = request_json(&router, Method::POST, &uri, None);

    let (first_result, second_result) = tokio::join!(first_request, second_request);

    let (first_status, first_payload) = first_result?;
    let (second_status, second_payload) = second_result?;

    let responses = [
        (first_status, first_payload),
        (second_status, second_payload),
    ];

    let successful_responses = responses
        .iter()
        .filter(|(status, _)| *status == StatusCode::OK)
        .count();

    let conflicting_responses = responses
        .iter()
        .filter(|(status, _)| *status == StatusCode::CONFLICT)
        .count();

    assert_eq!(
        successful_responses, 1,
        "concurrent dispatch did not produce exactly one success: {responses:?}"
    );

    assert_eq!(
        conflicting_responses, 1,
        "concurrent dispatch did not produce exactly one conflict: {responses:?}"
    );

    let successful_payload = responses
        .iter()
        .find(|(status, _)| *status == StatusCode::OK)
        .map(|(_, payload)| payload)
        .ok_or_else(|| invalid_data(format!("missing successful response: {responses:?}")))?;

    assert_eq!(
        successful_payload.get("status").and_then(Value::as_str),
        Some("succeeded")
    );

    let conflict_payload = responses
        .iter()
        .find(|(status, _)| *status == StatusCode::CONFLICT)
        .map(|(_, payload)| payload)
        .ok_or_else(|| invalid_data(format!("missing conflict response: {responses:?}")))?;

    assert_eq!(
        conflict_payload.get("code").and_then(Value::as_str),
        Some("conflict")
    );

    let final_execution = expect_json(
        &router,
        Method::GET,
        &format!("/api/v1/executions/{execution_id}"),
        None,
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        final_execution.get("status").and_then(Value::as_str),
        Some("succeeded")
    );

    let events = load_audit_events(&router, execution_id).await?;

    assert_eq!(event_type_count(&events, "policy.allowed"), 1);
    assert_eq!(event_type_count(&events, "execution.started"), 1);
    assert_eq!(event_type_count(&events, "execution.succeeded"), 1);
    assert_eq!(event_type_count(&events, "execution.failed"), 0);

    Ok(())
}

#[tokio::test]
#[ignore = "requires an isolated PostgreSQL database and the built AgentGrid demo MCP server"]
async fn approval_decision_can_only_be_applied_once() -> Result<(), Box<dyn Error>> {
    let demo_path = required_env("AGENTGRID_DEMO_MCP_PATH")?;
    let router = test_router().await?;

    let (server_id, tools) =
        register_demo_server(&router, &demo_path, "AgentGrid Single Approval E2E").await?;

    let tool_id = tool_id_by_name(&tools, "echo")?;

    create_tool_policy(
        &router,
        server_id,
        tool_id,
        "Require one lifecycle approval",
        "require_approval",
    )
    .await?;

    let execution = create_execution(
        &router,
        server_id,
        tool_id,
        "agentgrid-single-approval-e2e",
        json!({
            "message": "This approval may only be decided once"
        }),
    )
    .await?;

    assert_eq!(
        execution.get("status").and_then(Value::as_str),
        Some("awaiting_approval")
    );

    let execution_id = id(&execution)?;
    let decision_uri = format!("/api/v1/executions/{execution_id}/approval/decision");

    let approved = expect_json(
        &router,
        Method::POST,
        &decision_uri,
        Some(json!({
            "decision": "approved",
            "decided_by": "first-reviewer",
            "decision_reason": "The first and only valid decision"
        })),
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        approved.get("status").and_then(Value::as_str),
        Some("approved")
    );

    let repeated_decision = expect_json(
        &router,
        Method::POST,
        &decision_uri,
        Some(json!({
            "decision": "rejected",
            "decided_by": "second-reviewer",
            "decision_reason": "This later decision must not replace approval"
        })),
        StatusCode::CONFLICT,
    )
    .await?;

    assert_eq!(
        repeated_decision.get("code").and_then(Value::as_str),
        Some("conflict")
    );

    let stored_approval = expect_json(
        &router,
        Method::GET,
        &format!("/api/v1/executions/{execution_id}/approval"),
        None,
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        stored_approval.get("status").and_then(Value::as_str),
        Some("approved")
    );

    assert_eq!(
        stored_approval.get("decided_by").and_then(Value::as_str),
        Some("first-reviewer")
    );

    let pending_execution = expect_json(
        &router,
        Method::GET,
        &format!("/api/v1/executions/{execution_id}"),
        None,
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        pending_execution.get("status").and_then(Value::as_str),
        Some("pending")
    );

    let succeeded = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{execution_id}/dispatch"),
        None,
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        succeeded.get("status").and_then(Value::as_str),
        Some("succeeded")
    );

    let events = load_audit_events(&router, execution_id).await?;

    assert_eq!(event_type_count(&events, "approval.requested"), 1);
    assert_eq!(event_type_count(&events, "approval.approved"), 1);
    assert_eq!(event_type_count(&events, "approval.rejected"), 0);
    assert_eq!(event_type_count(&events, "execution.started"), 1);
    assert_eq!(event_type_count(&events, "execution.succeeded"), 1);

    Ok(())
}

#[tokio::test]
#[ignore = "requires an isolated PostgreSQL database and the built AgentGrid demo MCP server"]
async fn secret_refs_inject_only_referenced_values_without_leaking_them()
-> Result<(), Box<dyn Error>> {
    let database_url = required_env("DATABASE_URL")?;
    let demo_path = required_env("AGENTGRID_DEMO_MCP_PATH")?;

    if !Path::new(&demo_path).is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("demo MCP binary does not exist at {demo_path}"),
        )
        .into());
    }

    let router = test_router().await?;

    let server = expect_json(
        &router,
        Method::POST,
        "/api/v1/mcp-servers",
        Some(json!({
            "name": "AgentGrid Secret Security E2E",
            "transport": "stdio",
            "configuration": {
                "command": demo_path,
                "args": [],
                "env": {},
                "timeout_ms": 30000
            },
            "secret_refs": ["DATABASE_URL"],
            "enabled": true
        })),
        StatusCode::CREATED,
    )
    .await?;

    assert_eq!(
        server.pointer("/secret_refs/0").and_then(Value::as_str),
        Some("DATABASE_URL"),
        "the server should persist only the secret reference name"
    );

    assert!(
        !serde_json::to_string(&server)?.contains(&database_url),
        "the MCP server response exposed the resolved secret value"
    );

    let server_id = id(&server)?;

    let tools = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/mcp-servers/{server_id}/discover-tools"),
        None,
        StatusCode::OK,
    )
    .await?;

    let environment_tool_id = tool_id_by_name(&tools, "environment_variable_present")?;

    create_tool_policy(
        &router,
        server_id,
        environment_tool_id,
        "Allow secret environment-presence checks",
        "allow",
    )
    .await?;

    let referenced_execution = create_execution(
        &router,
        server_id,
        environment_tool_id,
        "secret-security-e2e",
        json!({
            "name": "DATABASE_URL"
        }),
    )
    .await?;

    let referenced_execution_id = id(&referenced_execution)?;

    let referenced_dispatch = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{referenced_execution_id}/dispatch"),
        None,
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        referenced_dispatch.get("status").and_then(Value::as_str),
        Some("succeeded"),
        "referenced-secret execution failed: {referenced_dispatch}"
    );

    let referenced_output = referenced_dispatch
        .get("output")
        .filter(|value| !value.is_null())
        .ok_or_else(|| {
            invalid_data(format!(
                "referenced-secret output was missing: \
                 {referenced_dispatch}"
            ))
        })?;

    let referenced_structured = referenced_output
        .get("structuredContent")
        .or_else(|| referenced_output.get("structured_content"))
        .ok_or_else(|| {
            invalid_data(format!(
                "referenced-secret structured output was missing: \
                 {referenced_output}"
            ))
        })?;

    assert_eq!(
        referenced_structured
            .get("present")
            .and_then(Value::as_bool),
        Some(true),
        "the referenced secret was not injected"
    );

    let referenced_events = load_audit_events(&router, referenced_execution_id).await?;

    let referenced_payloads = serde_json::to_string(&json!({
        "server": server,
        "tools": tools,
        "execution": referenced_execution,
        "dispatch": referenced_dispatch,
        "audit_events": referenced_events
    }))?;

    assert!(
        !referenced_payloads.contains(&database_url),
        "the resolved secret appeared in an API or audit payload"
    );

    let unreferenced_execution = create_execution(
        &router,
        server_id,
        environment_tool_id,
        "secret-security-e2e",
        json!({
            "name": "AGENTGRID_DEMO_MCP_PATH"
        }),
    )
    .await?;

    let unreferenced_execution_id = id(&unreferenced_execution)?;

    let unreferenced_dispatch = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{unreferenced_execution_id}/dispatch"),
        None,
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        unreferenced_dispatch.get("status").and_then(Value::as_str),
        Some("succeeded"),
        "unreferenced-variable execution failed: \
         {unreferenced_dispatch}"
    );

    let unreferenced_output = unreferenced_dispatch
        .get("output")
        .filter(|value| !value.is_null())
        .ok_or_else(|| {
            invalid_data(format!(
                "unreferenced-variable output was missing: \
                 {unreferenced_dispatch}"
            ))
        })?;

    let unreferenced_structured = unreferenced_output
        .get("structuredContent")
        .or_else(|| unreferenced_output.get("structured_content"))
        .ok_or_else(|| {
            invalid_data(format!(
                "unreferenced-variable structured output was missing: \
                 {unreferenced_output}"
            ))
        })?;

    assert_eq!(
        unreferenced_structured
            .get("present")
            .and_then(Value::as_bool),
        Some(false),
        "the child process inherited an unreferenced host variable"
    );

    let unreferenced_events = load_audit_events(&router, unreferenced_execution_id).await?;

    let unreferenced_payloads = serde_json::to_string(&json!({
        "execution": unreferenced_execution,
        "dispatch": unreferenced_dispatch,
        "audit_events": unreferenced_events
    }))?;

    assert!(
        !unreferenced_payloads.contains(&database_url),
        "the resolved secret leaked through another execution"
    );

    Ok(())
}

#[tokio::test]
#[ignore = "requires an isolated PostgreSQL database and the built AgentGrid demo MCP server"]
async fn persistent_session_reuses_process_and_restarts_after_server_update()
-> Result<(), Box<dyn Error>> {
    let demo_path = required_env("AGENTGRID_DEMO_MCP_PATH")?;
    let router = test_router().await?;

    let (server_id, tools) =
        register_demo_server(&router, &demo_path, "AgentGrid Persistent Session E2E").await?;

    let process_tool_id = tool_id_by_name(&tools, "process_identity")?;

    create_tool_policy(
        &router,
        server_id,
        process_tool_id,
        "Allow process identity checks",
        "allow",
    )
    .await?;

    let first_execution = create_execution(
        &router,
        server_id,
        process_tool_id,
        "persistent-session-e2e-first",
        json!({}),
    )
    .await?;

    let first_execution_id = id(&first_execution)?;

    let first_dispatch = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{first_execution_id}/dispatch"),
        None,
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        first_dispatch.get("status").and_then(Value::as_str),
        Some("succeeded"),
        "first persistent dispatch failed: {first_dispatch}"
    );

    let first_pid = process_id_from_dispatch(&first_dispatch)?;

    let second_execution = create_execution(
        &router,
        server_id,
        process_tool_id,
        "persistent-session-e2e-second",
        json!({}),
    )
    .await?;

    let second_execution_id = id(&second_execution)?;

    let second_dispatch = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{second_execution_id}/dispatch"),
        None,
        StatusCode::OK,
    )
    .await?;

    let second_pid = process_id_from_dispatch(&second_dispatch)?;

    assert_eq!(
        first_pid, second_pid,
        "consecutive calls did not reuse the same MCP process"
    );

    let updated_server = expect_json(
        &router,
        Method::PATCH,
        &format!("/api/v1/mcp-servers/{server_id}"),
        Some(json!({
            "name": "AgentGrid Persistent Session E2E Updated",
            "configuration": {
                "command": demo_path,
                "args": [],
                "env": {
                    "AGENTGRID_SESSION_REVISION": "updated"
                },
                "timeout_ms": 30000
            }
        })),
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        updated_server.get("name").and_then(Value::as_str),
        Some("AgentGrid Persistent Session E2E Updated")
    );

    let third_execution = create_execution(
        &router,
        server_id,
        process_tool_id,
        "persistent-session-e2e-after-update",
        json!({}),
    )
    .await?;

    let third_execution_id = id(&third_execution)?;

    let third_dispatch = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{third_execution_id}/dispatch"),
        None,
        StatusCode::OK,
    )
    .await?;

    let third_pid = process_id_from_dispatch(&third_dispatch)?;

    assert_ne!(
        second_pid, third_pid,
        "server update did not replace the persistent MCP process"
    );

    let session_status = expect_json(
        &router,
        Method::GET,
        "/api/v1/mcp-sessions/status",
        None,
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        session_status.get("tracked_slots").and_then(Value::as_u64),
        Some(1),
        "unexpected tracked-session count: {session_status}"
    );

    assert_eq!(
        session_status
            .get("active_sessions")
            .and_then(Value::as_u64),
        Some(1),
        "unexpected active-session count: {session_status}"
    );

    let counters = session_status
        .get("counters")
        .and_then(Value::as_object)
        .ok_or_else(|| {
            invalid_data(format!(
                "session lifecycle counters were missing: {session_status}"
            ))
        })?;

    assert_eq!(counters.get("starts").and_then(Value::as_u64), Some(2));

    assert_eq!(counters.get("reuses").and_then(Value::as_u64), Some(2));

    assert_eq!(
        counters.get("invalidations").and_then(Value::as_u64),
        Some(1)
    );

    assert_eq!(counters.get("crashes").and_then(Value::as_u64), Some(0));

    assert_eq!(counters.get("timeouts").and_then(Value::as_u64), Some(0));

    let sessions = session_status
        .get("sessions")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            invalid_data(format!(
                "session snapshot list was missing: {session_status}"
            ))
        })?;

    assert_eq!(
        sessions.len(),
        1,
        "unexpected session snapshot count: {session_status}"
    );

    let active_session = sessions[0].as_object().ok_or_else(|| {
        invalid_data(format!(
            "session snapshot was not an object: {}",
            sessions[0]
        ))
    })?;

    assert_eq!(
        active_session.get("server_id").and_then(Value::as_i64),
        Some(server_id)
    );

    assert_eq!(
        active_session.get("state").and_then(Value::as_str),
        Some("active")
    );

    assert_eq!(
        active_session.get("generation").and_then(Value::as_u64),
        Some(2)
    );

    assert_eq!(
        active_session
            .get("operation_count")
            .and_then(Value::as_u64),
        Some(1)
    );

    let started_at = active_session
        .get("started_at_unix_ms")
        .and_then(Value::as_u64)
        .ok_or_else(|| {
            invalid_data(format!(
                "session start timestamp was missing: {active_session:?}"
            ))
        })?;

    let last_used_at = active_session
        .get("last_used_at_unix_ms")
        .and_then(Value::as_u64)
        .ok_or_else(|| {
            invalid_data(format!(
                "session last-used timestamp was missing: {active_session:?}"
            ))
        })?;

    assert!(started_at > 0);
    assert!(last_used_at >= started_at);

    for sensitive_field in [
        "configuration",
        "command",
        "args",
        "env",
        "cwd",
        "secret_refs",
        "secrets",
    ] {
        assert!(
            !active_session.contains_key(sensitive_field),
            "session observability exposed sensitive runtime fields"
        );
    }

    Ok(())
}

#[tokio::test]
#[ignore = "requires an isolated PostgreSQL database and the built AgentGrid demo MCP server"]
async fn concurrent_calls_after_invalidation_share_one_new_session() -> Result<(), Box<dyn Error>> {
    let demo_path = required_env("AGENTGRID_DEMO_MCP_PATH")?;
    let router = test_router().await?;

    let (server_id, tools) =
        register_demo_server(&router, &demo_path, "AgentGrid Concurrent Session E2E").await?;

    let process_tool_id = tool_id_by_name(&tools, "process_identity")?;

    create_tool_policy(
        &router,
        server_id,
        process_tool_id,
        "Allow concurrent process identity checks",
        "allow",
    )
    .await?;

    // Capture the process created during discovery.
    let baseline_execution = create_execution(
        &router,
        server_id,
        process_tool_id,
        "concurrent-session-baseline",
        json!({}),
    )
    .await?;

    let baseline_execution_id = id(&baseline_execution)?;

    let baseline_dispatch = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{baseline_execution_id}/dispatch"),
        None,
        StatusCode::OK,
    )
    .await?;

    let baseline_pid = process_id_from_dispatch(&baseline_dispatch)?;

    // Updating the server removes the currently cached session.
    expect_json(
        &router,
        Method::PATCH,
        &format!("/api/v1/mcp-servers/{server_id}"),
        Some(json!({
            "name": "AgentGrid Concurrent Session E2E Updated",
            "configuration": {
                "command": demo_path,
                "args": [],
                "env": {
                    "AGENTGRID_SESSION_REVISION": "concurrent"
                },
                "timeout_ms": 30000
            }
        })),
        StatusCode::OK,
    )
    .await?;

    let first_execution = create_execution(
        &router,
        server_id,
        process_tool_id,
        "concurrent-session-first",
        json!({}),
    )
    .await?;

    let second_execution = create_execution(
        &router,
        server_id,
        process_tool_id,
        "concurrent-session-second",
        json!({}),
    )
    .await?;

    let first_execution_id = id(&first_execution)?;
    let second_execution_id = id(&second_execution)?;

    let first_path = format!("/api/v1/executions/{first_execution_id}/dispatch");

    let second_path = format!("/api/v1/executions/{second_execution_id}/dispatch");

    let (first_result, second_result) = tokio::join!(
        expect_json(&router, Method::POST, &first_path, None, StatusCode::OK,),
        expect_json(&router, Method::POST, &second_path, None, StatusCode::OK,),
    );

    let first_dispatch = first_result?;
    let second_dispatch = second_result?;

    let first_pid = process_id_from_dispatch(&first_dispatch)?;
    let second_pid = process_id_from_dispatch(&second_dispatch)?;

    assert_ne!(
        baseline_pid, first_pid,
        "server invalidation did not replace the old MCP process"
    );

    assert_eq!(
        first_pid, second_pid,
        "concurrent requests started duplicate MCP sessions"
    );

    Ok(())
}

#[tokio::test]
#[ignore = "requires an isolated PostgreSQL database and the built AgentGrid demo MCP server"]
async fn persistent_session_recovers_after_child_process_crash() -> Result<(), Box<dyn Error>> {
    let demo_path = required_env("AGENTGRID_DEMO_MCP_PATH")?;
    let router = test_router().await?;

    let (server_id, tools) =
        register_demo_server(&router, &demo_path, "AgentGrid Crash Recovery E2E").await?;

    let process_tool_id = tool_id_by_name(&tools, "process_identity")?;

    let crash_tool_id = tool_id_by_name(&tools, "terminate_process")?;

    create_tool_policy(
        &router,
        server_id,
        process_tool_id,
        "Allow process identity checks for crash recovery",
        "allow",
    )
    .await?;

    create_tool_policy(
        &router,
        server_id,
        crash_tool_id,
        "Allow isolated demo process termination",
        "allow",
    )
    .await?;

    let baseline_execution = create_execution(
        &router,
        server_id,
        process_tool_id,
        "crash-recovery-baseline",
        json!({}),
    )
    .await?;

    let baseline_execution_id = id(&baseline_execution)?;

    let baseline_dispatch = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{baseline_execution_id}/dispatch"),
        None,
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        baseline_dispatch.get("status").and_then(Value::as_str),
        Some("succeeded"),
        "baseline process identity call failed: {baseline_dispatch}"
    );

    let baseline_pid = process_id_from_dispatch(&baseline_dispatch)?;

    let crash_execution = create_execution(
        &router,
        server_id,
        crash_tool_id,
        "crash-recovery-terminate-child",
        json!({}),
    )
    .await?;

    let crash_execution_id = id(&crash_execution)?;

    let crash_dispatch = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{crash_execution_id}/dispatch"),
        None,
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        crash_dispatch.get("status").and_then(Value::as_str),
        Some("failed"),
        "child-process crash did not fail the execution: {crash_dispatch}"
    );

    let recovery_execution = create_execution(
        &router,
        server_id,
        process_tool_id,
        "crash-recovery-first-call",
        json!({}),
    )
    .await?;

    let recovery_execution_id = id(&recovery_execution)?;

    let recovery_dispatch = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{recovery_execution_id}/dispatch"),
        None,
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        recovery_dispatch.get("status").and_then(Value::as_str),
        Some("succeeded"),
        "session did not recover after the child crash: {recovery_dispatch}"
    );

    let recovery_pid = process_id_from_dispatch(&recovery_dispatch)?;

    assert_ne!(
        baseline_pid, recovery_pid,
        "the crashed MCP process was not replaced"
    );

    let reused_execution = create_execution(
        &router,
        server_id,
        process_tool_id,
        "crash-recovery-reused-call",
        json!({}),
    )
    .await?;

    let reused_execution_id = id(&reused_execution)?;

    let reused_dispatch = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{reused_execution_id}/dispatch"),
        None,
        StatusCode::OK,
    )
    .await?;

    let reused_pid = process_id_from_dispatch(&reused_dispatch)?;

    assert_eq!(
        recovery_pid, reused_pid,
        "the recovered MCP session was not reused"
    );

    Ok(())
}

#[tokio::test]
#[ignore = "requires an isolated PostgreSQL database and the built AgentGrid demo MCP server"]
async fn metadata_only_server_update_keeps_persistent_session() -> Result<(), Box<dyn Error>> {
    let demo_path = required_env("AGENTGRID_DEMO_MCP_PATH")?;
    let router = test_router().await?;

    let (server_id, tools) =
        register_demo_server(&router, &demo_path, "AgentGrid Metadata Update E2E").await?;

    let process_tool_id = tool_id_by_name(&tools, "process_identity")?;

    create_tool_policy(
        &router,
        server_id,
        process_tool_id,
        "Allow metadata update process checks",
        "allow",
    )
    .await?;

    let first_execution = create_execution(
        &router,
        server_id,
        process_tool_id,
        "metadata-update-before",
        json!({}),
    )
    .await?;

    let first_execution_id = id(&first_execution)?;

    let first_dispatch = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{first_execution_id}/dispatch"),
        None,
        StatusCode::OK,
    )
    .await?;

    let first_pid = process_id_from_dispatch(&first_dispatch)?;

    let updated_server = expect_json(
        &router,
        Method::PATCH,
        &format!("/api/v1/mcp-servers/{server_id}"),
        Some(json!({
            "name": "AgentGrid Metadata Update E2E Renamed"
        })),
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        updated_server.get("name").and_then(Value::as_str),
        Some("AgentGrid Metadata Update E2E Renamed")
    );

    let second_execution = create_execution(
        &router,
        server_id,
        process_tool_id,
        "metadata-update-after",
        json!({}),
    )
    .await?;

    let second_execution_id = id(&second_execution)?;

    let second_dispatch = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{second_execution_id}/dispatch"),
        None,
        StatusCode::OK,
    )
    .await?;

    let second_pid = process_id_from_dispatch(&second_dispatch)?;

    assert_eq!(
        first_pid, second_pid,
        "metadata-only update unnecessarily restarted the MCP process"
    );

    Ok(())
}

#[tokio::test]
#[ignore = "requires an isolated PostgreSQL database and the built AgentGrid demo MCP server"]
async fn disabling_server_restarts_session_after_reenable() -> Result<(), Box<dyn Error>> {
    let demo_path = required_env("AGENTGRID_DEMO_MCP_PATH")?;
    let router = test_router().await?;

    let (server_id, tools) =
        register_demo_server(&router, &demo_path, "AgentGrid Disable Session E2E").await?;

    let process_tool_id = tool_id_by_name(&tools, "process_identity")?;

    create_tool_policy(
        &router,
        server_id,
        process_tool_id,
        "Allow process checks across disable lifecycle",
        "allow",
    )
    .await?;

    let first_execution = create_execution(
        &router,
        server_id,
        process_tool_id,
        "disable-session-before",
        json!({}),
    )
    .await?;

    let first_execution_id = id(&first_execution)?;

    let first_dispatch = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{first_execution_id}/dispatch"),
        None,
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        first_dispatch.get("status").and_then(Value::as_str),
        Some("succeeded"),
        "initial process identity call failed: {first_dispatch}"
    );

    let first_pid = process_id_from_dispatch(&first_dispatch)?;

    let disabled_server = expect_json(
        &router,
        Method::PATCH,
        &format!("/api/v1/mcp-servers/{server_id}"),
        Some(json!({
            "enabled": false
        })),
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        disabled_server.get("enabled").and_then(Value::as_bool),
        Some(false)
    );

    let reenabled_server = expect_json(
        &router,
        Method::PATCH,
        &format!("/api/v1/mcp-servers/{server_id}"),
        Some(json!({
            "enabled": true
        })),
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        reenabled_server.get("enabled").and_then(Value::as_bool),
        Some(true)
    );

    let second_execution = create_execution(
        &router,
        server_id,
        process_tool_id,
        "disable-session-after-reenable",
        json!({}),
    )
    .await?;

    let second_execution_id = id(&second_execution)?;

    let second_dispatch = expect_json(
        &router,
        Method::POST,
        &format!("/api/v1/executions/{second_execution_id}/dispatch"),
        None,
        StatusCode::OK,
    )
    .await?;

    assert_eq!(
        second_dispatch.get("status").and_then(Value::as_str),
        Some("succeeded"),
        "dispatch after re-enabling failed: {second_dispatch}"
    );

    let second_pid = process_id_from_dispatch(&second_dispatch)?;

    assert_ne!(
        first_pid, second_pid,
        "disabling the server did not replace its MCP session"
    );

    Ok(())
}

async fn test_router() -> Result<Router, Box<dyn Error>> {
    let database_url = required_env("DATABASE_URL")?;
    let database = Database::connect(&database_url).await?;
    database.run_migrations().await?;

    Ok(app(AppState::new(database)))
}

async fn register_demo_server(
    router: &Router,
    demo_path: &str,
    name: &str,
) -> Result<(i64, Value), Box<dyn Error>> {
    if !Path::new(demo_path).is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("demo MCP binary does not exist at {demo_path}"),
        )
        .into());
    }

    let server = expect_json(
        router,
        Method::POST,
        "/api/v1/mcp-servers",
        Some(json!({
            "name": name,
            "transport": "stdio",
            "configuration": {
                "command": demo_path,
                "args": [],
                "env": {},
                "timeout_ms": 30000
            },
            "secret_refs": [],
            "enabled": true
        })),
        StatusCode::CREATED,
    )
    .await?;

    let server_id = id(&server)?;

    let tools = expect_json(
        router,
        Method::POST,
        &format!("/api/v1/mcp-servers/{server_id}/discover-tools"),
        None,
        StatusCode::OK,
    )
    .await?;

    Ok((server_id, tools))
}

fn tool_id_by_name(tools: &Value, name: &str) -> Result<i64, Box<dyn Error>> {
    let tool = tools
        .as_array()
        .and_then(|tools| {
            tools
                .iter()
                .find(|tool| tool.get("name").and_then(Value::as_str) == Some(name))
        })
        .ok_or_else(|| invalid_data(format!("tool {name} was not discovered: {tools}")))?;

    id(tool)
}

fn process_id_from_dispatch(dispatch: &Value) -> Result<u64, Box<dyn Error>> {
    let output = dispatch
        .get("output")
        .filter(|value| !value.is_null())
        .ok_or_else(|| invalid_data(format!("process-identity output was missing: {dispatch}")))?;

    let structured = output
        .get("structuredContent")
        .or_else(|| output.get("structured_content"))
        .ok_or_else(|| {
            invalid_data(format!(
                "structured process-identity output was missing: {output}"
            ))
        })?;

    structured
        .get("pid")
        .and_then(Value::as_u64)
        .ok_or_else(|| invalid_data(format!("process identifier was missing: {structured}")))
}

async fn create_tool_policy(
    router: &Router,
    server_id: i64,
    tool_id: i64,
    name: &str,
    effect: &str,
) -> Result<i64, Box<dyn Error>> {
    let policy = expect_json(
        router,
        Method::POST,
        "/api/v1/policies",
        Some(json!({
            "name": name,
            "scope_kind": "tool",
            "server_id": server_id,
            "tool_id": tool_id,
            "effect": effect,
            "priority": 1,
            "conditions": {},
            "enabled": true
        })),
        StatusCode::CREATED,
    )
    .await?;

    id(&policy)
}

async fn create_execution(
    router: &Router,
    server_id: i64,
    tool_id: i64,
    requested_by: &str,
    input: Value,
) -> Result<Value, Box<dyn Error>> {
    expect_json(
        router,
        Method::POST,
        "/api/v1/executions",
        Some(json!({
            "server_id": server_id,
            "tool_id": tool_id,
            "requested_by": requested_by,
            "input": input
        })),
        StatusCode::CREATED,
    )
    .await
}

async fn load_audit_events(
    router: &Router,
    execution_id: i64,
) -> Result<Vec<Value>, Box<dyn Error>> {
    let payload = expect_json(
        router,
        Method::GET,
        &format!("/api/v1/executions/{execution_id}/audit-events"),
        None,
        StatusCode::OK,
    )
    .await?;

    payload
        .as_array()
        .cloned()
        .ok_or_else(|| invalid_data(format!("audit-event response was not an array: {payload}")))
}

fn event_type_count(events: &[Value], expected: &str) -> usize {
    events
        .iter()
        .filter(|event| event.get("event_type").and_then(Value::as_str) == Some(expected))
        .count()
}

async fn request_json(
    router: &Router,
    method: Method,
    uri: &str,
    body: Option<Value>,
) -> Result<(StatusCode, Value), Box<dyn Error>> {
    let mut builder = Request::builder().method(method).uri(uri);

    let body = match body {
        Some(payload) => {
            builder = builder.header("content-type", "application/json");
            Body::from(serde_json::to_vec(&payload)?)
        }
        None => Body::empty(),
    };

    let response = router.clone().oneshot(builder.body(body)?).await?;
    let status = response.status();
    let bytes = response.into_body().collect().await?.to_bytes();

    let payload = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)?
    };

    Ok((status, payload))
}

fn assert_event_type(events: &[Value], expected: &str) {
    assert!(
        events
            .iter()
            .any(|event| { event.get("event_type").and_then(Value::as_str) == Some(expected) }),
        "missing audit event {expected}: {events:?}"
    );
}

async fn expect_json(
    router: &Router,
    method: Method,
    uri: &str,
    body: Option<Value>,
    expected_status: StatusCode,
) -> Result<Value, Box<dyn Error>> {
    let mut builder = Request::builder().method(method.clone()).uri(uri);

    let body = match body {
        Some(payload) => {
            builder = builder.header("content-type", "application/json");
            Body::from(serde_json::to_vec(&payload)?)
        }
        None => Body::empty(),
    };

    let response = router.clone().oneshot(builder.body(body)?).await?;
    let status = response.status();
    let bytes = response.into_body().collect().await?.to_bytes();

    let payload = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)?
    };

    assert_eq!(
        status, expected_status,
        "{method} {uri} returned an unexpected response: {payload}"
    );

    Ok(payload)
}

fn required_env(name: &str) -> Result<String, Box<dyn Error>> {
    env::var(name).map_err(|_| {
        io::Error::new(
            io::ErrorKind::NotFound,
            format!("{name} must be set for the MCP end-to-end test"),
        )
        .into()
    })
}

fn id(value: &Value) -> Result<i64, Box<dyn Error>> {
    value
        .get("id")
        .and_then(Value::as_i64)
        .ok_or_else(|| invalid_data(format!("response did not contain an integer id: {value}")))
}

fn invalid_data(message: String) -> Box<dyn Error> {
    io::Error::new(io::ErrorKind::InvalidData, message).into()
}
