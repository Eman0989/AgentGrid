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
