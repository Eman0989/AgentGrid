import { useMemo, useState, type FormEvent } from "react";
import {
  Check,
  Clock3,
  Pencil,
  Plus,
  RefreshCw,
  Save,
  ShieldCheck,
  ThumbsDown,
  ThumbsUp,
  Trash2,
  X,
} from "lucide-react";
import { motion } from "motion/react";

import {
  createPolicy,
  decideExecutionApproval,
  deletePolicy,
  getExecutionApproval,
  requestExecutionApproval,
  updatePolicy,
  type Approval,
  type CreatePolicyInput,
  type Execution,
  type McpServer,
  type Policy,
  type PolicyEffect,
  type PolicyScopeKind,
  type Tool,
} from "../lib/agentgridApi";

type PolicyApprovalManagementProps = {
  policies: Policy[];
  servers: McpServer[];
  tools: Tool[];
  executions: Execution[];
  onChanged: () => Promise<void> | void;
};

type PolicyDraft = {
  name: string;
  scopeKind: PolicyScopeKind;
  serverId: string;
  toolId: string;
  effect: PolicyEffect;
  priority: string;
  conditions: string;
  enabled: boolean;
};

const emptyDraft: PolicyDraft = {
  name: "",
  scopeKind: "global",
  serverId: "",
  toolId: "",
  effect: "deny",
  priority: "100",
  conditions: "{}",
  enabled: true,
};

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function parseConditions(value: string): Record<string, unknown> {
  const normalized = value.trim();

  if (!normalized) {
    return {};
  }

  const parsed: unknown = JSON.parse(normalized);

  if (!isRecord(parsed)) {
    throw new Error("Policy conditions must be a JSON object.");
  }

  return parsed;
}

function buildPolicyInput(draft: PolicyDraft): CreatePolicyInput {
  const name = draft.name.trim();

  if (!name) {
    throw new Error("Policy name is required.");
  }

  const priority = Number(draft.priority);

  if (!Number.isInteger(priority)) {
    throw new Error("Policy priority must be a whole number.");
  }

  const input: CreatePolicyInput = {
    name,
    scope_kind: draft.scopeKind,
    effect: draft.effect,
    priority,
    conditions: parseConditions(draft.conditions),
    enabled: draft.enabled,
  };

  if (draft.scopeKind === "server" || draft.scopeKind === "tool") {
    const serverId = Number(draft.serverId);

    if (!Number.isInteger(serverId) || serverId <= 0) {
      throw new Error("Select an MCP server for this policy.");
    }

    input.server_id = serverId;
  }

  if (draft.scopeKind === "tool") {
    const toolId = Number(draft.toolId);

    if (!Number.isInteger(toolId) || toolId <= 0) {
      throw new Error("Select a tool for this policy.");
    }

    input.tool_id = toolId;
  }

  return input;
}

function effectLabel(effect: string): string {
  return effect.replace(/_/g, " ");
}

function statusLabel(status: string): string {
  return status.replace(/_/g, " ");
}

export function PolicyApprovalManagement({
  policies,
  servers,
  tools,
  executions,
  onChanged,
}: PolicyApprovalManagementProps) {
  const [draft, setDraft] = useState<PolicyDraft>(emptyDraft);

  const [editingPolicyId, setEditingPolicyId] = useState<number | null>(null);

  const [busyAction, setBusyAction] = useState<string | null>(null);

  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  const [successMessage, setSuccessMessage] = useState<string | null>(null);

  const [approvals, setApprovals] = useState<Record<number, Approval>>({});

  const [reviewer, setReviewer] = useState("Eman");

  const [decisionReasons, setDecisionReasons] = useState<
    Record<number, string>
  >({});

  const selectedServerId = Number(draft.serverId);

  const availableTools = useMemo(
    () => tools.filter((tool) => tool.server_id === selectedServerId),
    [selectedServerId, tools],
  );

  const reviewExecutions = useMemo(
    () =>
      executions.filter(
        (execution) =>
          execution.status === "pending" ||
          execution.status === "awaiting_approval",
      ),
    [executions],
  );

  const clearMessages = () => {
    setErrorMessage(null);
    setSuccessMessage(null);
  };

  const resetForm = () => {
    setDraft(emptyDraft);
    setEditingPolicyId(null);
  };

  const beginEdit = (policy: Policy) => {
    clearMessages();

    setEditingPolicyId(policy.id);

    setDraft({
      name: policy.name,
      scopeKind: policy.scope_kind as PolicyScopeKind,
      serverId: policy.server_id === null ? "" : String(policy.server_id),
      toolId: policy.tool_id === null ? "" : String(policy.tool_id),
      effect: policy.effect as PolicyEffect,
      priority: String(policy.priority),
      conditions: JSON.stringify(policy.conditions ?? {}, null, 2),
      enabled: policy.enabled,
    });
  };

  const handleSubmit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    clearMessages();

    const actionKey =
      editingPolicyId === null
        ? "create-policy"
        : `update-policy-${editingPolicyId}`;

    setBusyAction(actionKey);

    try {
      const input = buildPolicyInput(draft);

      if (editingPolicyId === null) {
        await createPolicy(input);
        setSuccessMessage("Policy created successfully.");
      } else {
        await updatePolicy(editingPolicyId, input);

        setSuccessMessage("Policy updated successfully.");
      }

      resetForm();
      await onChanged();
    } catch (error) {
      setErrorMessage(
        error instanceof Error
          ? error.message
          : "The policy could not be saved.",
      );
    } finally {
      setBusyAction(null);
    }
  };

  const handleTogglePolicy = async (policy: Policy) => {
    clearMessages();

    const actionKey = `toggle-policy-${policy.id}`;

    setBusyAction(actionKey);

    try {
      await updatePolicy(policy.id, {
        enabled: !policy.enabled,
      });

      setSuccessMessage(
        policy.enabled ? "Policy disabled." : "Policy enabled.",
      );

      await onChanged();
    } catch (error) {
      setErrorMessage(
        error instanceof Error
          ? error.message
          : "The policy could not be updated.",
      );
    } finally {
      setBusyAction(null);
    }
  };

  const handleDeletePolicy = async (policy: Policy) => {
    const confirmed = window.confirm(`Delete the policy "${policy.name}"?`);

    if (!confirmed) {
      return;
    }

    clearMessages();

    const actionKey = `delete-policy-${policy.id}`;

    setBusyAction(actionKey);

    try {
      await deletePolicy(policy.id);

      if (editingPolicyId === policy.id) {
        resetForm();
      }

      setSuccessMessage("Policy deleted.");
      await onChanged();
    } catch (error) {
      setErrorMessage(
        error instanceof Error
          ? error.message
          : "The policy could not be deleted.",
      );
    } finally {
      setBusyAction(null);
    }
  };

  const handleRequestApproval = async (executionId: number) => {
    clearMessages();

    const actionKey = `request-approval-${executionId}`;

    setBusyAction(actionKey);

    try {
      const approval = await requestExecutionApproval(executionId);

      setApprovals((current) => ({
        ...current,
        [executionId]: approval,
      }));

      setSuccessMessage(`Execution #${executionId} entered approval review.`);

      await onChanged();
    } catch (error) {
      setErrorMessage(
        error instanceof Error
          ? error.message
          : "Approval could not be requested.",
      );
    } finally {
      setBusyAction(null);
    }
  };

  const handleLoadApproval = async (executionId: number) => {
    clearMessages();

    const actionKey = `load-approval-${executionId}`;

    setBusyAction(actionKey);

    try {
      const approval = await getExecutionApproval(executionId);

      setApprovals((current) => ({
        ...current,
        [executionId]: approval,
      }));
    } catch (error) {
      setErrorMessage(
        error instanceof Error
          ? error.message
          : "Approval details could not be loaded.",
      );
    } finally {
      setBusyAction(null);
    }
  };

  const handleDecision = async (
    executionId: number,
    decision: "approved" | "rejected",
  ) => {
    clearMessages();

    const normalizedReviewer = reviewer.trim();

    if (!normalizedReviewer) {
      setErrorMessage("Enter the name of the reviewer.");

      return;
    }

    const actionKey = `${decision}-${executionId}`;

    setBusyAction(actionKey);

    try {
      const reason = decisionReasons[executionId]?.trim();

      const approval = await decideExecutionApproval(executionId, {
        decision,
        decided_by: normalizedReviewer,
        ...(reason
          ? {
              decision_reason: reason,
            }
          : {}),
      });

      setApprovals((current) => ({
        ...current,
        [executionId]: approval,
      }));

      setSuccessMessage(
        decision === "approved"
          ? `Execution #${executionId} approved.`
          : `Execution #${executionId} rejected.`,
      );

      await onChanged();
    } catch (error) {
      setErrorMessage(
        error instanceof Error
          ? error.message
          : "The approval decision failed.",
      );
    } finally {
      setBusyAction(null);
    }
  };

  return (
    <div className="space-y-5">
      <motion.section
        initial={{ opacity: 0, y: 8 }}
        animate={{ opacity: 1, y: 0 }}
        className="border border-[#2A1A14] bg-[#0D0907]/90"
      >
        <div className="flex flex-col gap-4 border-b border-[#2A1A14] px-5 py-5 sm:flex-row sm:items-center sm:justify-between sm:px-6">
          <div>
            <p className="font-mono text-[7px] uppercase tracking-[0.18em] text-[#8D5C43]">
              Policy engine
            </p>

            <h2 className="mt-2 font-display text-xl font-semibold tracking-[-0.035em] text-[#E8E2D5]">
              Policies and approvals
            </h2>

            <p className="mt-2 max-w-2xl text-sm leading-6 text-[#756B64]">
              Define execution boundaries and review tool calls that require
              human authorization.
            </p>
          </div>

          <div className="flex items-center gap-2 font-mono text-[8px] uppercase tracking-[0.13em] text-[#746A63]">
            <ShieldCheck size={14} className="text-[#E05A1B]" />
            {policies.length} policies
          </div>
        </div>

        {(errorMessage || successMessage) && (
          <div
            className={`border-b px-5 py-3 font-mono text-[8px] uppercase tracking-[0.11em] sm:px-6 ${
              errorMessage
                ? "border-[#5A2419] bg-[#21100C] text-[#F18A62]"
                : "border-[#284633] bg-[#102018] text-[#79C796]"
            }`}
          >
            {errorMessage ?? successMessage}
          </div>
        )}

        <form
          onSubmit={handleSubmit}
          className="grid gap-4 border-b border-[#2A1A14] px-5 py-5 sm:px-6 lg:grid-cols-2"
        >
          <label className="space-y-2">
            <span className="font-mono text-[7px] uppercase tracking-[0.14em] text-[#746A63]">
              Policy name
            </span>

            <input
              value={draft.name}
              onChange={(event) =>
                setDraft((current) => ({
                  ...current,
                  name: event.target.value,
                }))
              }
              placeholder="Production write approval"
              className="w-full border border-[#332018] bg-[#090706] px-3 py-2.5 font-mono text-[9px] text-[#D8CCC2] outline-none transition-colors placeholder:text-[#4F4641] focus:border-[#7B351E]"
            />
          </label>

          <label className="space-y-2">
            <span className="font-mono text-[7px] uppercase tracking-[0.14em] text-[#746A63]">
              Effect
            </span>

            <select
              value={draft.effect}
              onChange={(event) =>
                setDraft((current) => ({
                  ...current,
                  effect: event.target.value as PolicyEffect,
                }))
              }
              className="w-full border border-[#332018] bg-[#090706] px-3 py-2.5 font-mono text-[9px] text-[#D8CCC2] outline-none focus:border-[#7B351E]"
            >
              <option value="allow">Allow</option>
              <option value="deny">Deny</option>
              <option value="require_approval">Require approval</option>
            </select>
          </label>

          <label className="space-y-2">
            <span className="font-mono text-[7px] uppercase tracking-[0.14em] text-[#746A63]">
              Scope
            </span>

            <select
              value={draft.scopeKind}
              onChange={(event) => {
                const scopeKind = event.target.value as PolicyScopeKind;

                setDraft((current) => ({
                  ...current,
                  scopeKind,
                  serverId: scopeKind === "global" ? "" : current.serverId,
                  toolId: scopeKind === "tool" ? current.toolId : "",
                }));
              }}
              className="w-full border border-[#332018] bg-[#090706] px-3 py-2.5 font-mono text-[9px] text-[#D8CCC2] outline-none focus:border-[#7B351E]"
            >
              <option value="global">Global</option>
              <option value="server">MCP server</option>
              <option value="tool">Tool</option>
            </select>
          </label>

          <label className="space-y-2">
            <span className="font-mono text-[7px] uppercase tracking-[0.14em] text-[#746A63]">
              Priority
            </span>

            <input
              type="number"
              value={draft.priority}
              onChange={(event) =>
                setDraft((current) => ({
                  ...current,
                  priority: event.target.value,
                }))
              }
              className="w-full border border-[#332018] bg-[#090706] px-3 py-2.5 font-mono text-[9px] text-[#D8CCC2] outline-none focus:border-[#7B351E]"
            />
          </label>

          {draft.scopeKind !== "global" && (
            <label className="space-y-2">
              <span className="font-mono text-[7px] uppercase tracking-[0.14em] text-[#746A63]">
                MCP server
              </span>

              <select
                value={draft.serverId}
                onChange={(event) =>
                  setDraft((current) => ({
                    ...current,
                    serverId: event.target.value,
                    toolId: "",
                  }))
                }
                className="w-full border border-[#332018] bg-[#090706] px-3 py-2.5 font-mono text-[9px] text-[#D8CCC2] outline-none focus:border-[#7B351E]"
              >
                <option value="">Select server</option>

                {servers.map((server) => (
                  <option key={server.id} value={server.id}>
                    {server.name}
                  </option>
                ))}
              </select>
            </label>
          )}

          {draft.scopeKind === "tool" && (
            <label className="space-y-2">
              <span className="font-mono text-[7px] uppercase tracking-[0.14em] text-[#746A63]">
                Tool
              </span>

              <select
                value={draft.toolId}
                onChange={(event) =>
                  setDraft((current) => ({
                    ...current,
                    toolId: event.target.value,
                  }))
                }
                className="w-full border border-[#332018] bg-[#090706] px-3 py-2.5 font-mono text-[9px] text-[#D8CCC2] outline-none focus:border-[#7B351E]"
              >
                <option value="">Select tool</option>

                {availableTools.map((tool) => (
                  <option key={tool.id} value={tool.id}>
                    {tool.name}
                  </option>
                ))}
              </select>
            </label>
          )}

          <label className="space-y-2 lg:col-span-2">
            <span className="font-mono text-[7px] uppercase tracking-[0.14em] text-[#746A63]">
              Conditions JSON
            </span>

            <textarea
              value={draft.conditions}
              onChange={(event) =>
                setDraft((current) => ({
                  ...current,
                  conditions: event.target.value,
                }))
              }
              rows={4}
              spellCheck={false}
              className="w-full resize-y border border-[#332018] bg-[#090706] px-3 py-2.5 font-mono text-[9px] leading-5 text-[#D8CCC2] outline-none focus:border-[#7B351E]"
            />
          </label>

          <div className="flex flex-wrap items-center justify-between gap-3 lg:col-span-2">
            <label className="flex items-center gap-2 font-mono text-[8px] uppercase tracking-[0.12em] text-[#8A7E76]">
              <input
                type="checkbox"
                checked={draft.enabled}
                onChange={(event) =>
                  setDraft((current) => ({
                    ...current,
                    enabled: event.target.checked,
                  }))
                }
              />
              Enabled
            </label>

            <div className="flex items-center gap-2">
              {editingPolicyId !== null && (
                <button
                  type="button"
                  onClick={resetForm}
                  className="flex h-9 items-center gap-2 border border-[#34231B] px-3 font-mono text-[8px] uppercase tracking-[0.12em] text-[#8C8078] hover:text-[#E8E2D5]"
                >
                  <X size={12} />
                  Cancel
                </button>
              )}

              <button
                type="submit"
                disabled={busyAction !== null}
                className="flex h-9 items-center gap-2 border border-[#6B2E1A] bg-[#241108] px-3.5 font-mono text-[8px] uppercase tracking-[0.13em] text-[#F07434] disabled:opacity-50"
              >
                {editingPolicyId === null ? (
                  <Plus size={12} />
                ) : (
                  <Save size={12} />
                )}

                {editingPolicyId === null ? "Create policy" : "Save policy"}
              </button>
            </div>
          </div>
        </form>

        <div>
          {policies.length === 0 ? (
            <div className="px-5 py-12 text-center font-mono text-[8px] uppercase tracking-[0.14em] text-[#665B55]">
              No policies configured
            </div>
          ) : (
            policies.map((policy) => (
              <div
                key={policy.id}
                className="grid gap-4 border-b border-[#211610] px-5 py-4 last:border-b-0 sm:px-6 lg:grid-cols-[1fr_auto] lg:items-center"
              >
                <div>
                  <div className="flex flex-wrap items-center gap-2">
                    <p className="font-mono text-[9px] text-[#D8CCC2]">
                      {policy.name}
                    </p>

                    <span
                      className={`font-mono text-[7px] uppercase tracking-[0.12em] ${
                        policy.enabled ? "text-[#79C796]" : "text-[#746A63]"
                      }`}
                    >
                      {policy.enabled ? "Enabled" : "Disabled"}
                    </span>
                  </div>

                  <p className="mt-1 font-mono text-[7px] uppercase tracking-[0.11em] text-[#6F655E]">
                    {policy.scope_kind} scope · {effectLabel(policy.effect)} ·
                    priority {policy.priority}
                  </p>
                </div>

                <div className="flex flex-wrap gap-2">
                  <button
                    type="button"
                    onClick={() => beginEdit(policy)}
                    className="flex h-8 items-center gap-2 border border-[#34231B] px-2.5 font-mono text-[7px] uppercase tracking-[0.11em] text-[#9A8D84]"
                  >
                    <Pencil size={11} />
                    Edit
                  </button>

                  <button
                    type="button"
                    disabled={busyAction === `toggle-policy-${policy.id}`}
                    onClick={() => void handleTogglePolicy(policy)}
                    className="flex h-8 items-center gap-2 border border-[#34231B] px-2.5 font-mono text-[7px] uppercase tracking-[0.11em] text-[#9A8D84] disabled:opacity-50"
                  >
                    {policy.enabled ? <X size={11} /> : <Check size={11} />}

                    {policy.enabled ? "Disable" : "Enable"}
                  </button>

                  <button
                    type="button"
                    disabled={busyAction === `delete-policy-${policy.id}`}
                    onClick={() => void handleDeletePolicy(policy)}
                    className="flex h-8 items-center gap-2 border border-[#4A241B] px-2.5 font-mono text-[7px] uppercase tracking-[0.11em] text-[#C66D4C] disabled:opacity-50"
                  >
                    <Trash2 size={11} />
                    Delete
                  </button>
                </div>
              </div>
            ))
          )}
        </div>
      </motion.section>

      <motion.section
        initial={{ opacity: 0, y: 8 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ delay: 0.06 }}
        className="border border-[#2A1A14] bg-[#0D0907]/90"
      >
        <div className="border-b border-[#2A1A14] px-5 py-5 sm:px-6">
          <div className="flex items-center gap-2">
            <Clock3 size={14} className="text-[#E05A1B]" />

            <p className="font-mono text-[7px] uppercase tracking-[0.18em] text-[#8D5C43]">
              Human review
            </p>
          </div>

          <h3 className="mt-2 font-display text-lg font-semibold text-[#E8E2D5]">
            Approval queue
          </h3>
        </div>

        <div className="border-b border-[#2A1A14] px-5 py-4 sm:px-6">
          <label className="block max-w-sm space-y-2">
            <span className="font-mono text-[7px] uppercase tracking-[0.14em] text-[#746A63]">
              Reviewer
            </span>

            <input
              value={reviewer}
              onChange={(event) => setReviewer(event.target.value)}
              className="w-full border border-[#332018] bg-[#090706] px-3 py-2.5 font-mono text-[9px] text-[#D8CCC2] outline-none focus:border-[#7B351E]"
            />
          </label>
        </div>

        {reviewExecutions.length === 0 ? (
          <div className="px-5 py-12 text-center font-mono text-[8px] uppercase tracking-[0.14em] text-[#665B55]">
            No executions require review
          </div>
        ) : (
          reviewExecutions.map((execution) => {
            const approval = approvals[execution.id];

            return (
              <div
                key={execution.id}
                className="border-b border-[#211610] px-5 py-5 last:border-b-0 sm:px-6"
              >
                <div className="flex flex-col gap-4 lg:flex-row lg:items-start lg:justify-between">
                  <div>
                    <p className="font-mono text-[9px] text-[#D8CCC2]">
                      Execution #{execution.id}
                    </p>

                    <p className="mt-1 font-mono text-[7px] uppercase tracking-[0.11em] text-[#6F655E]">
                      Tool #{execution.tool_id} · {execution.requested_by} ·{" "}
                      {statusLabel(execution.status)}
                    </p>
                  </div>

                  {execution.status === "pending" ? (
                    <button
                      type="button"
                      disabled={
                        busyAction === `request-approval-${execution.id}`
                      }
                      onClick={() => void handleRequestApproval(execution.id)}
                      className="flex h-8 items-center gap-2 border border-[#6B2E1A] bg-[#241108] px-3 font-mono text-[7px] uppercase tracking-[0.12em] text-[#F07434] disabled:opacity-50"
                    >
                      <ShieldCheck size={11} />
                      Request approval
                    </button>
                  ) : !approval ? (
                    <button
                      type="button"
                      disabled={busyAction === `load-approval-${execution.id}`}
                      onClick={() => void handleLoadApproval(execution.id)}
                      className="flex h-8 items-center gap-2 border border-[#34231B] px-3 font-mono text-[7px] uppercase tracking-[0.12em] text-[#9A8D84] disabled:opacity-50"
                    >
                      <RefreshCw size={11} />
                      Load review
                    </button>
                  ) : null}
                </div>

                {approval && approval.status === "pending" && (
                  <div className="mt-4 grid gap-3 border border-[#302018] bg-[#090706] p-4 lg:grid-cols-[1fr_auto] lg:items-end">
                    <label className="space-y-2">
                      <span className="font-mono text-[7px] uppercase tracking-[0.13em] text-[#746A63]">
                        Decision reason
                      </span>

                      <input
                        value={decisionReasons[execution.id] ?? ""}
                        onChange={(event) =>
                          setDecisionReasons((current) => ({
                            ...current,
                            [execution.id]: event.target.value,
                          }))
                        }
                        placeholder="Optional review note"
                        className="w-full border border-[#332018] bg-[#0D0907] px-3 py-2.5 font-mono text-[9px] text-[#D8CCC2] outline-none focus:border-[#7B351E]"
                      />
                    </label>

                    <div className="flex flex-wrap gap-2">
                      <button
                        type="button"
                        disabled={busyAction === `approved-${execution.id}`}
                        onClick={() =>
                          void handleDecision(execution.id, "approved")
                        }
                        className="flex h-9 items-center gap-2 border border-[#28513A] bg-[#102018] px-3 font-mono text-[7px] uppercase tracking-[0.12em] text-[#79C796] disabled:opacity-50"
                      >
                        <ThumbsUp size={11} />
                        Approve
                      </button>

                      <button
                        type="button"
                        disabled={busyAction === `rejected-${execution.id}`}
                        onClick={() =>
                          void handleDecision(execution.id, "rejected")
                        }
                        className="flex h-9 items-center gap-2 border border-[#5A2419] bg-[#21100C] px-3 font-mono text-[7px] uppercase tracking-[0.12em] text-[#F18A62] disabled:opacity-50"
                      >
                        <ThumbsDown size={11} />
                        Reject
                      </button>
                    </div>
                  </div>
                )}

                {approval && approval.status !== "pending" && (
                  <div className="mt-4 border border-[#302018] bg-[#090706] px-4 py-3 font-mono text-[7px] uppercase tracking-[0.11em] text-[#8C8078]">
                    Decision: {approval.status} by{" "}
                    {approval.decided_by ?? "unknown reviewer"}
                  </div>
                )}
              </div>
            );
          })
        )}
      </motion.section>
    </div>
  );
}
