//! PostgreSQL persistence and migration support for AgentGrid.

use std::time::Duration;

mod models;
mod repository;

pub use models::{
    Approval, ApprovalDecision, AuditEvent, Execution, McpServer, NewApproval, NewAuditEvent,
    NewExecution, NewMcpServer, NewPolicy, NewTool, Policy, PolicyResolution,
    PolicyResolvedExecution, Tool,
};
pub use repository::ControlPlaneRepository;

use sqlx::{
    PgPool,
    migrate::{MigrateError, Migrator},
    postgres::PgPoolOptions,
};

static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// Represents the current database connection status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabaseStatus {
    Disconnected,
    Connecting,
    Connected,
    Unhealthy,
}

impl DatabaseStatus {
    /// Returns `true` when the database is available for requests.
    #[must_use]
    pub const fn is_available(self) -> bool {
        matches!(self, Self::Connected)
    }
}

/// Managed PostgreSQL connection pool.
#[derive(Debug, Clone)]
pub struct Database {
    pool: PgPool,
}

impl Database {
    /// Connects to PostgreSQL and creates a managed connection pool.
    pub async fn connect(database_url: &str) -> Result<Self, sqlx::Error> {
        let pool = PgPoolOptions::new()
            .max_connections(10)
            .min_connections(1)
            .acquire_timeout(Duration::from_secs(5))
            .connect(database_url)
            .await?;

        Ok(Self { pool })
    }

    /// Runs all embedded database migrations.
    pub async fn run_migrations(&self) -> Result<(), MigrateError> {
        MIGRATOR.run(&self.pool).await
    }

    /// Checks whether PostgreSQL can execute a basic query.
    pub async fn ping(&self) -> Result<(), sqlx::Error> {
        sqlx::query("SELECT 1").execute(&self.pool).await?;

        Ok(())
    }

    /// Returns the underlying PostgreSQL pool.
    pub const fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Creates a typed repository for control-plane records.
    #[must_use]
    pub fn repository(&self) -> ControlPlaneRepository {
        ControlPlaneRepository::new(self.pool.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::DatabaseStatus;

    #[test]
    fn connected_database_is_available() {
        assert!(DatabaseStatus::Connected.is_available());
    }

    #[test]
    fn disconnected_database_is_not_available() {
        assert!(!DatabaseStatus::Disconnected.is_available());
    }
}
