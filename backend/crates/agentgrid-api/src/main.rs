//! AgentGrid HTTP API server.

use std::{env, error::Error};

use agentgrid_api::{AppState, DEFAULT_ADDRESS, app};
use agentgrid_db::Database;
use tokio::net::TcpListener;
use tracing::{error, info};
use tracing_subscriber::EnvFilter;

type DynError = Box<dyn Error + Send + Sync>;

#[tokio::main]
async fn main() -> Result<(), DynError> {
    let _ = dotenvy::dotenv();

    initialize_tracing()?;

    let database_url = env::var("DATABASE_URL")?;
    let database = Database::connect(&database_url).await?;

    database.run_migrations().await?;
    database.ping().await?;

    info!("PostgreSQL connected and migrations applied");

    let bind_address =
        env::var("AGENTGRID_BIND_ADDRESS").unwrap_or_else(|_| DEFAULT_ADDRESS.to_string());

    let listener = TcpListener::bind(&bind_address).await?;
    let address = listener.local_addr()?;

    info!(%address, "AgentGrid API listening");

    let state = AppState::new(database);
    let mcp_sessions = state.mcp_sessions().clone();

    axum::serve(listener, app(state))
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    match mcp_sessions.shutdown_all().await {
        Ok(stopped_sessions) => {
            info!(stopped_sessions, "persistent MCP sessions stopped");
        }
        Err(error) => {
            error!(
                %error,
                "failed to stop every persistent MCP session"
            );
        }
    }

    Ok(())
}

fn initialize_tracing() -> Result<(), DynError> {
    let filter = match EnvFilter::try_from_default_env() {
        Ok(filter) => filter,
        Err(_) => EnvFilter::new("agentgrid_api=debug,tower_http=debug"),
    };

    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .compact()
        .try_init()?;

    Ok(())
}

async fn shutdown_signal() {
    match tokio::signal::ctrl_c().await {
        Ok(()) => info!("shutdown signal received"),
        Err(error) => {
            error!(%error, "failed to listen for shutdown signal");
        }
    }
}
