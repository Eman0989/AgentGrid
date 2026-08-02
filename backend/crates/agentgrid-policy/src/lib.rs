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

/// The resource scope to which a policy applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolicyScope {
    Global,
    Server { server_id: i64 },
    Tool { server_id: i64, tool_id: i64 },
}

impl PolicyScope {
    /// Returns whether this scope applies to a server and tool pair.
    #[must_use]
    pub const fn matches(self, server_id: i64, tool_id: i64) -> bool {
        match self {
            Self::Global => true,
            Self::Server {
                server_id: policy_server_id,
            } => policy_server_id == server_id,
            Self::Tool {
                server_id: policy_server_id,
                tool_id: policy_tool_id,
            } => policy_server_id == server_id && policy_tool_id == tool_id,
        }
    }
}

/// A normalized policy rule consumed by the policy engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolicyRule {
    pub id: i64,
    pub scope: PolicyScope,
    pub decision: PolicyDecision,
    pub priority: i32,
    /// Whether the source policy contains conditions that require
    /// a future condition-language evaluator.
    pub has_conditions: bool,
}

/// Explains why the evaluator returned its decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvaluationReason {
    /// An unconditional policy directly produced the decision.
    MatchedPolicy,
    /// A matching conditioned policy requires human review until
    /// condition evaluation is implemented.
    ConditionsRequireApproval,
    /// No policy matched, so the secure default was applied.
    DefaultDeny,
}

/// The complete result of evaluating policies for a tool call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolicyEvaluation {
    pub decision: PolicyDecision,
    pub policy_id: Option<i64>,
    pub reason: EvaluationReason,
}

impl PolicyEvaluation {
    /// Creates the secure result used when no rule applies.
    #[must_use]
    pub const fn default_deny() -> Self {
        Self {
            decision: PolicyDecision::Deny,
            policy_id: None,
            reason: EvaluationReason::DefaultDeny,
        }
    }
}

/// Evaluates policies for a server and tool.
///
/// The policy with the lowest priority value wins. Equal priorities
/// are resolved using the lowest policy identifier. Matching policies
/// with conditions conservatively require approval because AgentGrid
/// does not yet define a condition-language evaluator.
#[must_use]
pub fn evaluate_policies(
    policies: &[PolicyRule],
    server_id: i64,
    tool_id: i64,
) -> PolicyEvaluation {
    let selected = policies
        .iter()
        .filter(|policy| policy.scope.matches(server_id, tool_id))
        .min_by_key(|policy| (policy.priority, policy.id));

    let Some(policy) = selected else {
        return PolicyEvaluation::default_deny();
    };

    if policy.has_conditions {
        return PolicyEvaluation {
            decision: PolicyDecision::RequireApproval,
            policy_id: Some(policy.id),
            reason: EvaluationReason::ConditionsRequireApproval,
        };
    }

    PolicyEvaluation {
        decision: policy.decision,
        policy_id: Some(policy.id),
        reason: EvaluationReason::MatchedPolicy,
    }
}

#[cfg(test)]
mod tests {
    use super::{EvaluationReason, PolicyDecision, PolicyRule, PolicyScope, evaluate_policies};

    #[test]
    fn allow_permits_immediate_execution() {
        assert!(PolicyDecision::Allow.permits_immediate_execution());
    }

    #[test]
    fn approval_does_not_permit_immediate_execution() {
        assert!(!PolicyDecision::RequireApproval.permits_immediate_execution());
    }

    #[test]
    fn lower_priority_value_wins() {
        let policies = [
            PolicyRule {
                id: 10,
                scope: PolicyScope::Global,
                decision: PolicyDecision::Allow,
                priority: 100,
                has_conditions: false,
            },
            PolicyRule {
                id: 20,
                scope: PolicyScope::Global,
                decision: PolicyDecision::Deny,
                priority: 10,
                has_conditions: false,
            },
        ];

        let evaluation = evaluate_policies(&policies, 4, 7);

        assert_eq!(evaluation.decision, PolicyDecision::Deny);
        assert_eq!(evaluation.policy_id, Some(20));
        assert_eq!(evaluation.reason, EvaluationReason::MatchedPolicy);
    }

    #[test]
    fn identifier_breaks_equal_priority_ties() {
        let policies = [
            PolicyRule {
                id: 12,
                scope: PolicyScope::Global,
                decision: PolicyDecision::Deny,
                priority: 50,
                has_conditions: false,
            },
            PolicyRule {
                id: 8,
                scope: PolicyScope::Global,
                decision: PolicyDecision::Allow,
                priority: 50,
                has_conditions: false,
            },
        ];

        let evaluation = evaluate_policies(&policies, 1, 1);

        assert_eq!(evaluation.decision, PolicyDecision::Allow);
        assert_eq!(evaluation.policy_id, Some(8));
    }

    #[test]
    fn tool_scope_only_matches_its_tool() {
        let policies = [PolicyRule {
            id: 30,
            scope: PolicyScope::Tool {
                server_id: 5,
                tool_id: 9,
            },
            decision: PolicyDecision::Allow,
            priority: 10,
            has_conditions: false,
        }];

        let matching = evaluate_policies(&policies, 5, 9);

        let non_matching = evaluate_policies(&policies, 5, 10);

        assert_eq!(matching.decision, PolicyDecision::Allow);
        assert_eq!(non_matching.decision, PolicyDecision::Deny);
        assert_eq!(non_matching.reason, EvaluationReason::DefaultDeny);
    }

    #[test]
    fn conditioned_policy_requires_approval() {
        let policies = [PolicyRule {
            id: 40,
            scope: PolicyScope::Server { server_id: 5 },
            decision: PolicyDecision::Allow,
            priority: 10,
            has_conditions: true,
        }];

        let evaluation = evaluate_policies(&policies, 5, 9);

        assert_eq!(evaluation.decision, PolicyDecision::RequireApproval);
        assert_eq!(evaluation.policy_id, Some(40));
        assert_eq!(
            evaluation.reason,
            EvaluationReason::ConditionsRequireApproval
        );
    }

    #[test]
    fn no_matching_policy_uses_default_deny() {
        let evaluation = evaluate_policies(&[], 1, 2);

        assert_eq!(evaluation.decision, PolicyDecision::Deny);
        assert_eq!(evaluation.policy_id, None);
        assert_eq!(evaluation.reason, EvaluationReason::DefaultDeny);
    }
}
