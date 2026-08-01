//! Persistence abstractions for AgentGrid.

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

#[cfg(test)]
mod tests {
    use super::DatabaseStatus;

    #[test]
    fn connected_database_is_available() {
        assert!(DatabaseStatus::Connected.is_available());
    }
}
