//! Deterministic policy types and policy evaluation logic.

/// The result returned by the AgentGrid policy engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolicyDecision {
    Allow,
    Deny,
    RequireApproval,
}

impl PolicyDecision {
    /// Returns `true` when execution may proceed immediately.
    #[must_use]
    pub const fn permits_immediate_execution(self) -> bool {
        matches!(self, Self::Allow)
    }
}

#[cfg(test)]
mod tests {
    use super::PolicyDecision;

    #[test]
    fn allow_permits_immediate_execution() {
        assert!(PolicyDecision::Allow.permits_immediate_execution());
    }

    #[test]
    fn approval_does_not_permit_immediate_execution() {
        assert!(!PolicyDecision::RequireApproval.permits_immediate_execution());
    }
}
