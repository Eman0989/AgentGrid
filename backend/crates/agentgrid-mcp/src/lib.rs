//! MCP connection and transport abstractions.

/// Transport mechanisms supported by AgentGrid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportKind {
    Stdio,
    StreamableHttp,
}

impl TransportKind {
    /// Returns a stable display name for the transport.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Stdio => "stdio",
            Self::StreamableHttp => "streamable-http",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TransportKind;

    #[test]
    fn stdio_has_expected_name() {
        assert_eq!(TransportKind::Stdio.as_str(), "stdio");
    }
}
