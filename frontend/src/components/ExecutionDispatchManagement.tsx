import { type FormEvent, useMemo, useState } from "react";
import {
  AlertCircle,
  CheckCircle2,
  Clock3,
  Play,
  RefreshCw,
  Send,
  Server,
  ShieldAlert,
  TerminalSquare,
  Wrench,
} from "lucide-react";
import { motion } from "motion/react";

import {
  createExecution,
  dispatchExecution,
  type Execution,
  type McpServer,
  type Tool,
} from "../lib/agentgridApi";

type ExecutionDispatchManagementProps = {
  servers: McpServer[];
  tools: Tool[];
  executions: Execution[];
  onChanged: () => Promise<void> | void;
};

function formatStatus(status: string) {
  if (status === "awaiting_approval") {
    return "Awaiting approval";
  }

  return status
    .split("_")
    .map((word) =>
      word.length === 0 ? word : `${word[0].toUpperCase()}${word.slice(1)}`,
    )
    .join(" ");
}

function statusTone(status: string) {
  if (status === "succeeded") {
    return "border-emerald-400/25 bg-emerald-400/10 text-emerald-200";
  }

  if (status === "failed" || status === "denied") {
    return "border-red-400/25 bg-red-400/10 text-red-200";
  }

  if (status === "awaiting_approval") {
    return "border-amber-400/25 bg-amber-400/10 text-amber-100";
  }

  if (status === "running") {
    return "border-sky-400/25 bg-sky-400/10 text-sky-100";
  }

  return "border-white/15 bg-white/[0.05] text-white/70";
}

function formatTimestamp(value: string) {
  const timestamp = Date.parse(value);

  if (Number.isNaN(timestamp)) {
    return value;
  }

  return new Date(timestamp).toLocaleString([], {
    dateStyle: "medium",
    timeStyle: "short",
  });
}

function isJsonObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function ExecutionDispatchManagement({
  servers,
  tools,
  executions,
  onChanged,
}: ExecutionDispatchManagementProps) {
  const [selectedServerId, setSelectedServerId] = useState<number | null>(null);

  const [selectedToolId, setSelectedToolId] = useState<number | null>(null);

  const [requestedBy, setRequestedBy] = useState("Eman");

  const [inputText, setInputText] = useState("{}");

  const [creating, setCreating] = useState(false);

  const [dispatchingId, setDispatchingId] = useState<number | null>(null);

  const [lastExecution, setLastExecution] = useState<Execution | null>(null);

  const [successMessage, setSuccessMessage] = useState<string | null>(null);

  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  const enabledServers = useMemo(
    () => servers.filter((server) => server.enabled),
    [servers],
  );

  const activeServerId = useMemo(() => {
    if (
      selectedServerId !== null &&
      enabledServers.some((server) => server.id === selectedServerId)
    ) {
      return selectedServerId;
    }

    return enabledServers[0]?.id ?? null;
  }, [enabledServers, selectedServerId]);

  const availableTools = useMemo(
    () =>
      tools.filter((tool) => tool.enabled && tool.server_id === activeServerId),
    [activeServerId, tools],
  );

  const activeToolId = useMemo(() => {
    if (
      selectedToolId !== null &&
      availableTools.some((tool) => tool.id === selectedToolId)
    ) {
      return selectedToolId;
    }

    return availableTools[0]?.id ?? null;
  }, [availableTools, selectedToolId]);

  const selectedServer = useMemo(
    () => servers.find((server) => server.id === activeServerId) ?? null,
    [activeServerId, servers],
  );

  const selectedTool = useMemo(
    () => tools.find((tool) => tool.id === activeToolId) ?? null,
    [activeToolId, tools],
  );

  const serversById = useMemo(
    () => new Map(servers.map((server) => [server.id, server] as const)),
    [servers],
  );

  const toolsById = useMemo(
    () => new Map(tools.map((tool) => [tool.id, tool] as const)),
    [tools],
  );

  const visibleExecutions = useMemo(() => {
    const byId = new Map<number, Execution>();

    for (const execution of executions) {
      byId.set(execution.id, execution);
    }

    if (lastExecution !== null) {
      byId.set(lastExecution.id, lastExecution);
    }

    return [...byId.values()]
      .sort(
        (left, right) =>
          Date.parse(right.requested_at) - Date.parse(left.requested_at),
      )
      .slice(0, 12);
  }, [executions, lastExecution]);

  const clearMessages = () => {
    setSuccessMessage(null);
    setErrorMessage(null);
  };

  const handleCreate = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    clearMessages();

    if (activeServerId === null) {
      setErrorMessage("Select an enabled MCP server.");
      return;
    }

    if (activeToolId === null) {
      setErrorMessage("Select an enabled tool.");
      return;
    }

    if (requestedBy.trim().length === 0) {
      setErrorMessage("Requested by must not be empty.");
      return;
    }

    let parsedInput: unknown;

    try {
      parsedInput = JSON.parse(inputText);
    } catch {
      setErrorMessage("Input must contain valid JSON.");
      return;
    }

    if (!isJsonObject(parsedInput)) {
      setErrorMessage("Execution input must be a JSON object.");
      return;
    }

    setCreating(true);

    try {
      const execution = await createExecution({
        server_id: activeServerId,
        tool_id: activeToolId,
        requested_by: requestedBy.trim(),
        input: parsedInput,
      });

      setLastExecution(execution);

      if (execution.status === "pending") {
        setSuccessMessage(`Execution #${execution.id} is ready to dispatch.`);
      } else if (execution.status === "awaiting_approval") {
        setSuccessMessage(`Execution #${execution.id} requires approval.`);
      } else if (execution.status === "denied") {
        setSuccessMessage(`Execution #${execution.id} was denied by policy.`);
      } else {
        setSuccessMessage(
          `Execution #${execution.id} was created with status ${formatStatus(
            execution.status,
          )}.`,
        );
      }

      await onChanged();
    } catch (error) {
      setErrorMessage(
        error instanceof Error ? error.message : "Execution creation failed.",
      );
    } finally {
      setCreating(false);
    }
  };

  const handleDispatch = async (executionId: number) => {
    clearMessages();
    setDispatchingId(executionId);

    try {
      const execution = await dispatchExecution(executionId);

      setLastExecution(execution);

      if (execution.status === "succeeded") {
        setSuccessMessage(`Execution #${execution.id} completed successfully.`);
      } else if (execution.status === "failed") {
        setErrorMessage(
          execution.error_message ?? `Execution #${execution.id} failed.`,
        );
      } else {
        setSuccessMessage(
          `Execution #${execution.id} is now ${formatStatus(
            execution.status,
          )}.`,
        );
      }

      await onChanged();
    } catch (error) {
      setErrorMessage(
        error instanceof Error ? error.message : "Execution dispatch failed.",
      );
    } finally {
      setDispatchingId(null);
    }
  };

  return (
    <motion.section
      key="execution-dispatch-management"
      initial={{ opacity: 0, y: 8 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.24 }}
      className="space-y-8"
    >
      <header className="flex flex-col gap-4 border-b border-white/10 pb-6 lg:flex-row lg:items-end lg:justify-between">
        <div>
          <div className="mb-3 flex items-center gap-2 text-xs font-medium uppercase tracking-[0.22em] text-[#F28A3D]">
            <TerminalSquare size={15} />
            Execution control
          </div>

          <h2 className="text-2xl font-medium tracking-[-0.03em] text-white">
            Create and dispatch tool executions
          </h2>

          <p className="mt-2 max-w-2xl text-sm leading-6 text-white/55">
            Submit validated JSON input, apply the active policy set, and
            dispatch executions that are cleared to run.
          </p>
        </div>

        <button
          type="button"
          onClick={() => void onChanged()}
          className="inline-flex items-center gap-2 self-start rounded-full border border-white/15 px-4 py-2 text-sm text-white/70 transition hover:border-white/30 hover:text-white"
        >
          <RefreshCw size={15} />
          Refresh
        </button>
      </header>

      {successMessage !== null ? (
        <div className="flex items-start gap-3 border-l-2 border-emerald-400 bg-emerald-400/[0.06] px-4 py-3 text-sm text-emerald-100">
          <CheckCircle2 size={17} className="mt-0.5 shrink-0" />
          <span>{successMessage}</span>
        </div>
      ) : null}

      {errorMessage !== null ? (
        <div className="flex items-start gap-3 border-l-2 border-red-400 bg-red-400/[0.06] px-4 py-3 text-sm text-red-100">
          <AlertCircle size={17} className="mt-0.5 shrink-0" />
          <span>{errorMessage}</span>
        </div>
      ) : null}

      <div className="grid gap-8 xl:grid-cols-[minmax(0,0.92fr)_minmax(0,1.08fr)]">
        <form
          onSubmit={handleCreate}
          className="space-y-6 border-t border-white/15 pt-6"
        >
          <div className="flex items-center gap-2">
            <Send size={17} className="text-[#F28A3D]" />
            <h3 className="font-medium text-white">New execution</h3>
          </div>

          <div className="grid gap-5 sm:grid-cols-2">
            <label className="space-y-2">
              <span className="flex items-center gap-2 text-xs uppercase tracking-[0.16em] text-white/45">
                <Server size={13} />
                MCP server
              </span>

              <select
                value={activeServerId ?? ""}
                disabled={enabledServers.length === 0}
                onChange={(event) => {
                  setSelectedServerId(Number(event.target.value));
                  setSelectedToolId(null);
                  clearMessages();
                }}
                className="w-full rounded-xl border border-white/15 bg-[#111111] px-3 py-3 text-sm text-white outline-none transition focus:border-[#F28A3D]/70 disabled:cursor-not-allowed disabled:opacity-45"
              >
                {enabledServers.length === 0 ? (
                  <option value="">No enabled servers</option>
                ) : null}

                {enabledServers.map((server) => (
                  <option key={server.id} value={server.id}>
                    {server.name} · {server.transport}
                  </option>
                ))}
              </select>
            </label>

            <label className="space-y-2">
              <span className="flex items-center gap-2 text-xs uppercase tracking-[0.16em] text-white/45">
                <Wrench size={13} />
                Tool
              </span>

              <select
                value={activeToolId ?? ""}
                disabled={availableTools.length === 0}
                onChange={(event) => {
                  setSelectedToolId(Number(event.target.value));
                  clearMessages();
                }}
                className="w-full rounded-xl border border-white/15 bg-[#111111] px-3 py-3 text-sm text-white outline-none transition focus:border-[#F28A3D]/70 disabled:cursor-not-allowed disabled:opacity-45"
              >
                {availableTools.length === 0 ? (
                  <option value="">No enabled tools</option>
                ) : null}

                {availableTools.map((tool) => (
                  <option key={tool.id} value={tool.id}>
                    {tool.name}
                  </option>
                ))}
              </select>
            </label>
          </div>

          <label className="block space-y-2">
            <span className="text-xs uppercase tracking-[0.16em] text-white/45">
              Requested by
            </span>

            <input
              value={requestedBy}
              onChange={(event) => {
                setRequestedBy(event.target.value);
                clearMessages();
              }}
              placeholder="Operator name"
              className="w-full rounded-xl border border-white/15 bg-transparent px-3 py-3 text-sm text-white outline-none transition placeholder:text-white/25 focus:border-[#F28A3D]/70"
            />
          </label>

          <label className="block space-y-2">
            <span className="text-xs uppercase tracking-[0.16em] text-white/45">
              JSON input
            </span>

            <textarea
              value={inputText}
              onChange={(event) => {
                setInputText(event.target.value);
                clearMessages();
              }}
              rows={10}
              spellCheck={false}
              className="w-full resize-y rounded-xl border border-white/15 bg-[#0B0B0B] px-4 py-3 font-mono text-sm leading-6 text-white/85 outline-none transition focus:border-[#F28A3D]/70"
            />
          </label>

          {selectedTool !== null ? (
            <details className="border-t border-white/10 pt-4">
              <summary className="cursor-pointer text-sm text-white/55 transition hover:text-white">
                View tool input schema
              </summary>

              <pre className="mt-4 max-h-64 overflow-auto rounded-xl bg-black/30 p-4 text-xs leading-5 text-white/55">
                {JSON.stringify(selectedTool.input_schema, null, 2)}
              </pre>
            </details>
          ) : null}

          <button
            type="submit"
            disabled={
              creating || activeServerId === null || activeToolId === null
            }
            className="inline-flex items-center gap-2 rounded-full bg-[#F28A3D] px-5 py-2.5 text-sm font-medium text-[#160A03] transition hover:bg-[#FFA15D] disabled:cursor-not-allowed disabled:opacity-45"
          >
            {creating ? (
              <RefreshCw size={16} className="animate-spin" />
            ) : (
              <Send size={16} />
            )}

            {creating ? "Evaluating policy" : "Create execution"}
          </button>

          {selectedServer !== null && selectedServer.transport !== "stdio" ? (
            <p className="flex items-start gap-2 text-xs leading-5 text-amber-100/70">
              <ShieldAlert size={14} className="mt-0.5 shrink-0" />
              This server can create policy-evaluated executions, but direct
              dispatch currently supports only stdio transport.
            </p>
          ) : null}
        </form>

        <div className="border-t border-white/15 pt-6">
          <div className="mb-5 flex items-center justify-between gap-4">
            <div className="flex items-center gap-2">
              <Clock3 size={17} className="text-[#F28A3D]" />
              <h3 className="font-medium text-white">Recent executions</h3>
            </div>

            <span className="text-xs uppercase tracking-[0.16em] text-white/35">
              {visibleExecutions.length} shown
            </span>
          </div>

          {visibleExecutions.length === 0 ? (
            <div className="py-16 text-center text-sm text-white/40">
              No executions have been created yet.
            </div>
          ) : (
            <div className="divide-y divide-white/10">
              {visibleExecutions.map((execution) => {
                const server = serversById.get(execution.server_id);

                const tool = toolsById.get(execution.tool_id);

                const canDispatch =
                  execution.status === "pending" &&
                  server?.enabled === true &&
                  server.transport === "stdio" &&
                  tool?.enabled === true;

                return (
                  <article key={execution.id} className="py-5 first:pt-0">
                    <div className="flex flex-col gap-4 sm:flex-row sm:items-start sm:justify-between">
                      <div className="min-w-0">
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="text-sm font-medium text-white">
                            {tool?.name ?? `Tool #${execution.tool_id}`}
                          </span>

                          <span
                            className={`rounded-full border px-2.5 py-1 text-[11px] font-medium uppercase tracking-[0.12em] ${statusTone(
                              execution.status,
                            )}`}
                          >
                            {formatStatus(execution.status)}
                          </span>
                        </div>

                        <p className="mt-2 text-xs leading-5 text-white/45">
                          Execution #{execution.id} ·{" "}
                          {server?.name ?? `Server #${execution.server_id}`} ·{" "}
                          {execution.requested_by}
                        </p>

                        <p className="text-xs leading-5 text-white/30">
                          {formatTimestamp(execution.requested_at)}
                        </p>

                        {execution.error_message !== null ? (
                          <p className="mt-3 flex items-start gap-2 text-xs leading-5 text-red-200/80">
                            <AlertCircle
                              size={13}
                              className="mt-0.5 shrink-0"
                            />
                            {execution.error_message}
                          </p>
                        ) : null}
                      </div>

                      {canDispatch ? (
                        <button
                          type="button"
                          disabled={dispatchingId === execution.id}
                          onClick={() => void handleDispatch(execution.id)}
                          className="inline-flex shrink-0 items-center gap-2 self-start rounded-full border border-[#F28A3D]/45 px-4 py-2 text-xs font-medium text-[#FFAA6D] transition hover:border-[#F28A3D] hover:text-white disabled:cursor-not-allowed disabled:opacity-45"
                        >
                          {dispatchingId === execution.id ? (
                            <RefreshCw size={14} className="animate-spin" />
                          ) : (
                            <Play size={14} />
                          )}

                          {dispatchingId === execution.id
                            ? "Dispatching"
                            : "Dispatch"}
                        </button>
                      ) : null}
                    </div>

                    <details className="mt-4">
                      <summary className="cursor-pointer text-xs text-white/35 transition hover:text-white/65">
                        Inspect input and output
                      </summary>

                      <div className="mt-3 grid gap-3 lg:grid-cols-2">
                        <pre className="max-h-52 overflow-auto rounded-xl bg-black/25 p-3 text-xs leading-5 text-white/50">
                          {JSON.stringify(execution.input, null, 2)}
                        </pre>

                        <pre className="max-h-52 overflow-auto rounded-xl bg-black/25 p-3 text-xs leading-5 text-white/50">
                          {execution.output === null
                            ? "No output"
                            : JSON.stringify(execution.output, null, 2)}
                        </pre>
                      </div>
                    </details>
                  </article>
                );
              })}
            </div>
          )}
        </div>
      </div>
    </motion.section>
  );
}
