//! Shared domain types used throughout AgentGrid.

/// Represents the lifecycle state of one tool execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionState {
    Pending,
    PolicyEvaluation,
    AwaitingApproval,
    Running,
    Succeeded,
    Failed,
    Denied,
    TimedOut,
    Cancelled,
}

impl ExecutionState {
    /// Returns `true` when no further execution transition is expected.
    #[must_use]
    pub const fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Succeeded | Self::Failed | Self::Denied | Self::TimedOut | Self::Cancelled
        )
    }
}

#[cfg(test)]
mod tests {
    use super::ExecutionState;

    #[test]
    fn succeeded_state_is_terminal() {
        assert!(ExecutionState::Succeeded.is_terminal());
    }

    #[test]
    fn running_state_is_not_terminal() {
        assert!(!ExecutionState::Running.is_terminal());
    }
}
