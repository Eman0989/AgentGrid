use std::{
    env,
    error::Error,
    time::{SystemTime, UNIX_EPOCH},
};

use agentgrid_db::{Database, NewMcpServer, NewPolicy, NewTool};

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

    let fetched_server = repository
        .get_mcp_server(server.id)
        .await?
        .ok_or("created server was not found")?;

    assert_eq!(fetched_server.name, server_name);

    let tool = repository
        .create_tool(&NewTool::new(server.id, "test_tool"))
        .await?;

    let tools = repository.list_tools_by_server(server.id).await?;

    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0].id, tool.id);

    let policy = NewPolicy {
        name: policy_name.clone(),
        scope_kind: "tool".to_owned(),
        server_id: Some(server.id),
        tool_id: Some(tool.id),
        effect: "allow".to_owned(),
        priority: 50,
        conditions: serde_json::json!({}),
        enabled: true,
    };

    let created_policy = repository.create_policy(&policy).await?;

    assert_eq!(created_policy.name, policy_name);

    let active_policies = repository.list_active_policies().await?;

    assert!(
        active_policies
            .iter()
            .any(|item| item.id == created_policy.id)
    );

    assert!(repository.delete_mcp_server(server.id).await?);

    assert!(repository.get_mcp_server(server.id).await?.is_none());

    Ok(())
}
