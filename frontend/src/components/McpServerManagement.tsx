import { useState, type FormEvent } from "react";
import {
  Pencil,
  Plus,
  Power,
  Save,
  ServerCog,
  Trash2,
  X,
  RefreshCw,
  Wrench,
} from "lucide-react";
import { motion } from "motion/react";

import {
  createMcpServer,
  deleteMcpServer,
  updateMcpServer,
  type CreateMcpServerInput,
  type McpServer,
  discoverMcpServerTools,
  type Tool,
} from "../lib/agentgridApi";

type McpServerManagementProps = {
  servers: McpServer[];
  tools: Tool[];
  onChanged: () => Promise<void>;
};

type McpServerFormState = {
  name: string;
  command: string;
  args: string;
  env: string;
  cwd: string;
  timeoutMs: string;
  secretRefs: string;
  enabled: boolean;
};

const EMPTY_FORM: McpServerFormState = {
  name: "",
  command: "",
  args: "",
  env: "{}",
  cwd: "",
  timeoutMs: "30000",
  secretRefs: "",
  enabled: true,
};

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function readStringArray(value: unknown): string[] {
  if (!Array.isArray(value)) {
    return [];
  }

  return value.filter((item): item is string => typeof item === "string");
}

function readStringRecord(value: unknown): Record<string, string> {
  if (!isRecord(value)) {
    return {};
  }

  return Object.fromEntries(
    Object.entries(value).filter(
      (entry): entry is [string, string] => typeof entry[1] === "string",
    ),
  );
}

function splitLines(value: string): string[] {
  return value
    .split("\n")
    .map((item) => item.trim())
    .filter(Boolean);
}

function parseEnvironment(value: string): Record<string, string> {
  const normalized = value.trim();

  if (!normalized) {
    return {};
  }

  const parsed: unknown = JSON.parse(normalized);

  if (!isRecord(parsed)) {
    throw new Error("Environment variables must be a JSON object.");
  }

  for (const [key, entryValue] of Object.entries(parsed)) {
    if (!key.trim()) {
      throw new Error("Environment variable names cannot be empty.");
    }

    if (typeof entryValue !== "string") {
      throw new Error("Every environment variable value must be a string.");
    }
  }

  return parsed as Record<string, string>;
}

function serverToForm(server: McpServer): McpServerFormState {
  const configuration = isRecord(server.configuration)
    ? server.configuration
    : {};

  const timeout =
    typeof configuration.timeout_ms === "number" &&
    Number.isFinite(configuration.timeout_ms)
      ? String(configuration.timeout_ms)
      : "30000";

  return {
    name: server.name,
    command:
      typeof configuration.command === "string" ? configuration.command : "",
    args: readStringArray(configuration.args).join("\n"),
    env: JSON.stringify(readStringRecord(configuration.env), null, 2),
    cwd: typeof configuration.cwd === "string" ? configuration.cwd : "",
    timeoutMs: timeout,
    secretRefs: readStringArray(server.secret_refs).join("\n"),
    enabled: server.enabled,
  };
}

function serverCommand(server: McpServer): string {
  if (!isRecord(server.configuration)) {
    return "No command configured";
  }

  return typeof server.configuration.command === "string"
    ? server.configuration.command
    : "No command configured";
}

function toolsForServer(tools: Tool[], serverId: number): Tool[] {
  return tools.filter((tool) => tool.server_id === serverId);
}

export default function McpServerManagement({
  servers,
  tools,
  onChanged,
}: McpServerManagementProps) {
  const [formOpen, setFormOpen] = useState(false);

  const [editingId, setEditingId] = useState<number | null>(null);

  const [form, setForm] = useState<McpServerFormState>({
    ...EMPTY_FORM,
  });

  const [busyTarget, setBusyTarget] = useState<string | number | null>(null);

  const [error, setError] = useState<string | null>(null);

  const [message, setMessage] = useState<string | null>(null);

  const isBusy = busyTarget !== null;

  const resetForm = () => {
    setEditingId(null);
    setForm({
      ...EMPTY_FORM,
    });
    setFormOpen(false);
  };

  const openCreateForm = () => {
    setError(null);
    setMessage(null);
    setEditingId(null);
    setForm({
      ...EMPTY_FORM,
    });
    setFormOpen(true);
  };

  const openEditForm = (server: McpServer) => {
    setError(null);
    setMessage(null);
    setEditingId(server.id);
    setForm(serverToForm(server));
    setFormOpen(true);
  };

  const handleSubmit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setError(null);
    setMessage(null);

    const name = form.name.trim();
    const command = form.command.trim();
    const timeoutMs = Number(form.timeoutMs);

    if (!name) {
      setError("Enter a name for the MCP server.");
      return;
    }

    if (!command) {
      setError("Enter the command used to start the MCP server.");
      return;
    }

    if (!Number.isInteger(timeoutMs) || timeoutMs <= 0) {
      setError("Timeout must be a positive whole number.");
      return;
    }

    let environment: Record<string, string>;

    try {
      environment = parseEnvironment(form.env);
    } catch (parseError) {
      setError(
        parseError instanceof Error
          ? parseError.message
          : "Environment JSON is invalid.",
      );
      return;
    }

    const payload: CreateMcpServerInput = {
      name,
      transport: "stdio",
      configuration: {
        command,
        args: splitLines(form.args),
        env: environment,
        cwd: form.cwd.trim() || null,
        timeout_ms: timeoutMs,
      },
      secret_refs: splitLines(form.secretRefs),
      enabled: form.enabled,
    };

    setBusyTarget("form");

    try {
      if (editingId === null) {
        await createMcpServer(payload);
        setMessage("MCP server registered successfully.");
      } else {
        await updateMcpServer(editingId, payload);
        setMessage("MCP server updated successfully.");
      }

      await onChanged();
      resetForm();
    } catch (mutationError) {
      setError(
        mutationError instanceof Error
          ? mutationError.message
          : "The MCP server could not be saved.",
      );
    } finally {
      setBusyTarget(null);
    }
  };

  const handleDiscover = async (server: McpServer) => {
    if (!server.enabled) {
      setError("Enable this MCP server before discovering tools.");
      return;
    }

    setError(null);
    setMessage(null);
    setBusyTarget(`discover-${server.id}`);

    try {
      const discoveredTools = await discoverMcpServerTools(server.id);

      await onChanged();

      setMessage(
        discoveredTools.length === 1
          ? `Discovered 1 tool from ${server.name}.`
          : `Discovered ${discoveredTools.length} tools from ${server.name}.`,
      );
    } catch (discoveryError) {
      setError(
        discoveryError instanceof Error
          ? discoveryError.message
          : "Tool discovery failed.",
      );
    } finally {
      setBusyTarget(null);
    }
  };

  const handleToggle = async (server: McpServer) => {
    setError(null);
    setMessage(null);
    setBusyTarget(server.id);

    try {
      await updateMcpServer(server.id, {
        enabled: !server.enabled,
      });

      await onChanged();

      setMessage(
        server.enabled
          ? `${server.name} was disabled.`
          : `${server.name} was enabled.`,
      );
    } catch (mutationError) {
      setError(
        mutationError instanceof Error
          ? mutationError.message
          : "The server status could not be changed.",
      );
    } finally {
      setBusyTarget(null);
    }
  };

  const handleDelete = async (server: McpServer) => {
    const confirmed = window.confirm(
      `Delete "${server.name}"? Related tools and policies may also be removed.`,
    );

    if (!confirmed) {
      return;
    }

    setError(null);
    setMessage(null);
    setBusyTarget(server.id);

    try {
      await deleteMcpServer(server.id);
      await onChanged();

      if (editingId === server.id) {
        resetForm();
      }

      setMessage(`${server.name} was deleted.`);
    } catch (mutationError) {
      setError(
        mutationError instanceof Error
          ? mutationError.message
          : "The MCP server could not be deleted.",
      );
    } finally {
      setBusyTarget(null);
    }
  };

  return (
    <motion.section
      initial={{
        opacity: 0,
        y: 8,
      }}
      animate={{
        opacity: 1,
        y: 0,
      }}
      transition={{
        duration: 0.28,
        ease: "easeOut",
      }}
      className="border border-[#2A1A14] bg-[#0D0907]/90"
    >
      <div className="flex flex-col gap-4 border-b border-[#2A1A14] px-5 py-5 sm:flex-row sm:items-center sm:justify-between sm:px-6">
        <div>
          <p className="font-mono text-[7px] uppercase tracking-[0.18em] text-[#8D5C43]">
            Infrastructure
          </p>

          <h2 className="mt-2 font-display text-xl font-semibold tracking-[-0.035em] text-[#E8E2D5]">
            MCP servers
          </h2>

          <p className="mt-2 max-w-xl text-sm leading-6 text-[#756B64]">
            Register and manage stdio Model Context Protocol servers.
          </p>
        </div>

        <button
          type="button"
          disabled={isBusy}
          onClick={() => {
            if (formOpen) {
              resetForm();
            } else {
              openCreateForm();
            }
          }}
          className="flex h-9 items-center justify-center gap-2 border border-[#6B2E1A] bg-[#241108] px-3.5 font-mono text-[8px] uppercase tracking-[0.15em] text-[#F07434] transition-colors hover:bg-[#32160B] disabled:cursor-not-allowed disabled:opacity-50"
        >
          {formOpen ? <X size={12} /> : <Plus size={12} />}

          {formOpen ? "Close form" : "Register server"}
        </button>
      </div>

      {message && (
        <div className="border-b border-[#203024] bg-[#0C1710] px-5 py-3 font-mono text-[8px] uppercase tracking-[0.12em] text-[#75A980] sm:px-6">
          {message}
        </div>
      )}

      {error && (
        <div className="border-b border-[#54251D] bg-[#1B0D09] px-5 py-3 font-mono text-[8px] uppercase tracking-[0.12em] text-[#E9794F] sm:px-6">
          {error}
        </div>
      )}

      {formOpen && (
        <form
          onSubmit={handleSubmit}
          className="grid gap-4 border-b border-[#2A1A14] bg-[#0A0706] px-5 py-5 sm:grid-cols-2 sm:px-6"
        >
          <label className="block">
            <span className="font-mono text-[7px] uppercase tracking-[0.14em] text-[#776D66]">
              Server name
            </span>

            <input
              value={form.name}
              disabled={isBusy}
              onChange={(event) =>
                setForm((current) => ({
                  ...current,
                  name: event.target.value,
                }))
              }
              placeholder="Local filesystem server"
              className="mt-2 w-full border border-[#332019] bg-[#0D0907] px-3 py-2.5 text-sm text-[#D8CCC2] outline-none transition-colors placeholder:text-[#4E4641] focus:border-[#794022]"
            />
          </label>

          <label className="block">
            <span className="font-mono text-[7px] uppercase tracking-[0.14em] text-[#776D66]">
              Transport
            </span>

            <input
              value="stdio"
              disabled
              className="mt-2 w-full border border-[#2A1A14] bg-[#0A0706] px-3 py-2.5 font-mono text-sm text-[#716760]"
            />
          </label>

          <label className="block">
            <span className="font-mono text-[7px] uppercase tracking-[0.14em] text-[#776D66]">
              Command
            </span>

            <input
              value={form.command}
              disabled={isBusy}
              onChange={(event) =>
                setForm((current) => ({
                  ...current,
                  command: event.target.value,
                }))
              }
              placeholder="npx"
              className="mt-2 w-full border border-[#332019] bg-[#0D0907] px-3 py-2.5 font-mono text-sm text-[#D8CCC2] outline-none transition-colors placeholder:text-[#4E4641] focus:border-[#794022]"
            />
          </label>

          <label className="block">
            <span className="font-mono text-[7px] uppercase tracking-[0.14em] text-[#776D66]">
              Working directory
            </span>

            <input
              value={form.cwd}
              disabled={isBusy}
              onChange={(event) =>
                setForm((current) => ({
                  ...current,
                  cwd: event.target.value,
                }))
              }
              placeholder="Optional"
              className="mt-2 w-full border border-[#332019] bg-[#0D0907] px-3 py-2.5 font-mono text-sm text-[#D8CCC2] outline-none transition-colors placeholder:text-[#4E4641] focus:border-[#794022]"
            />
          </label>

          <label className="block">
            <span className="font-mono text-[7px] uppercase tracking-[0.14em] text-[#776D66]">
              Arguments
            </span>

            <textarea
              value={form.args}
              disabled={isBusy}
              onChange={(event) =>
                setForm((current) => ({
                  ...current,
                  args: event.target.value,
                }))
              }
              placeholder={"-y\n@modelcontextprotocol/server-everything"}
              rows={5}
              className="mt-2 w-full resize-y border border-[#332019] bg-[#0D0907] px-3 py-2.5 font-mono text-xs leading-6 text-[#D8CCC2] outline-none transition-colors placeholder:text-[#4E4641] focus:border-[#794022]"
            />

            <span className="mt-1 block font-mono text-[7px] uppercase tracking-[0.1em] text-[#514A45]">
              One argument per line
            </span>
          </label>

          <label className="block">
            <span className="font-mono text-[7px] uppercase tracking-[0.14em] text-[#776D66]">
              Environment JSON
            </span>

            <textarea
              value={form.env}
              disabled={isBusy}
              onChange={(event) =>
                setForm((current) => ({
                  ...current,
                  env: event.target.value,
                }))
              }
              rows={5}
              className="mt-2 w-full resize-y border border-[#332019] bg-[#0D0907] px-3 py-2.5 font-mono text-xs leading-6 text-[#D8CCC2] outline-none transition-colors focus:border-[#794022]"
            />
          </label>

          <label className="block">
            <span className="font-mono text-[7px] uppercase tracking-[0.14em] text-[#776D66]">
              Timeout in milliseconds
            </span>

            <input
              type="number"
              min="1"
              step="1"
              value={form.timeoutMs}
              disabled={isBusy}
              onChange={(event) =>
                setForm((current) => ({
                  ...current,
                  timeoutMs: event.target.value,
                }))
              }
              className="mt-2 w-full border border-[#332019] bg-[#0D0907] px-3 py-2.5 font-mono text-sm text-[#D8CCC2] outline-none transition-colors focus:border-[#794022]"
            />
          </label>

          <label className="block">
            <span className="font-mono text-[7px] uppercase tracking-[0.14em] text-[#776D66]">
              Secret references
            </span>

            <textarea
              value={form.secretRefs}
              disabled={isBusy}
              onChange={(event) =>
                setForm((current) => ({
                  ...current,
                  secretRefs: event.target.value,
                }))
              }
              placeholder="MCP_API_KEY"
              rows={3}
              className="mt-2 w-full resize-y border border-[#332019] bg-[#0D0907] px-3 py-2.5 font-mono text-xs leading-6 text-[#D8CCC2] outline-none transition-colors placeholder:text-[#4E4641] focus:border-[#794022]"
            />

            <span className="mt-1 block font-mono text-[7px] uppercase tracking-[0.1em] text-[#514A45]">
              One reference per line
            </span>
          </label>

          <div className="flex flex-col justify-between gap-4 sm:col-span-2 sm:flex-row sm:items-center">
            <label className="flex cursor-pointer items-center gap-3 font-mono text-[8px] uppercase tracking-[0.12em] text-[#8B817A]">
              <input
                type="checkbox"
                checked={form.enabled}
                disabled={isBusy}
                onChange={(event) =>
                  setForm((current) => ({
                    ...current,
                    enabled: event.target.checked,
                  }))
                }
                className="h-4 w-4 accent-[#E05A1B]"
              />
              Enabled after registration
            </label>

            <div className="flex gap-2">
              <button
                type="button"
                disabled={isBusy}
                onClick={resetForm}
                className="border border-[#332019] px-4 py-2.5 font-mono text-[8px] uppercase tracking-[0.13em] text-[#796F68] transition-colors hover:text-[#D7CAC0] disabled:opacity-50"
              >
                Cancel
              </button>

              <button
                type="submit"
                disabled={isBusy}
                className="flex items-center gap-2 border border-[#6B2E1A] bg-[#241108] px-4 py-2.5 font-mono text-[8px] uppercase tracking-[0.13em] text-[#F07434] transition-colors hover:bg-[#32160B] disabled:cursor-not-allowed disabled:opacity-50"
              >
                <Save size={12} />

                {busyTarget === "form"
                  ? "Saving"
                  : editingId === null
                    ? "Register server"
                    : "Save changes"}
              </button>
            </div>
          </div>
        </form>
      )}

      <div>
        {servers.length === 0 ? (
          <div className="px-5 py-16 text-center sm:px-6">
            <ServerCog size={26} className="mx-auto text-[#543123]" />

            <p className="mt-4 font-display text-base text-[#CFC2B8]">
              No MCP servers registered
            </p>

            <p className="mt-2 font-mono text-[8px] uppercase tracking-[0.13em] text-[#5F5650]">
              Register a stdio server to begin
            </p>
          </div>
        ) : (
          servers.map((server, index) => (
            <motion.article
              key={server.id}
              initial={{
                opacity: 0,
                x: -8,
              }}
              animate={{
                opacity: 1,
                x: 0,
              }}
              transition={{
                delay: index * 0.04,
              }}
              className="grid gap-4 border-b border-[#211610] px-5 py-4 last:border-b-0 sm:grid-cols-[1fr_auto] sm:items-center sm:px-6"
            >
              <div className="flex min-w-0 items-start gap-3">
                <span className="flex h-9 w-9 shrink-0 items-center justify-center border border-[#4D2719] bg-[#1A0E08] text-[#D9561F]">
                  <ServerCog size={15} />
                </span>

                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <p className="truncate font-display text-sm text-[#DCCFC5]">
                      {server.name}
                    </p>

                    <span
                      className={`border px-2 py-1 font-mono text-[6px] uppercase tracking-[0.13em] ${
                        server.enabled
                          ? "border-[#31523A] bg-[#102017] text-[#72A67E]"
                          : "border-[#3B2D28] bg-[#15100E] text-[#756A63]"
                      }`}
                    >
                      {server.enabled ? "Enabled" : "Disabled"}
                    </span>
                  </div>

                  <p className="mt-1 truncate font-mono text-[8px] text-[#786E67]">
                    {serverCommand(server)}
                  </p>

                  <p className="mt-2 font-mono text-[7px] uppercase tracking-[0.12em] text-[#554D48]">
                    {server.transport} · Server #{server.id}
                  </p>

                  <div className="mt-3 flex flex-wrap gap-1.5">
                    {toolsForServer(tools, server.id).length === 0 ? (
                      <span className="border border-[#2D211C] bg-[#100C0A] px-2 py-1 font-mono text-[6px] uppercase tracking-[0.12em] text-[#5E554F]">
                        No tools discovered
                      </span>
                    ) : (
                      toolsForServer(tools, server.id).map((tool) => (
                        <span
                          key={tool.id}
                          title={tool.description ?? tool.name}
                          className={`flex items-center gap-1.5 border px-2 py-1 font-mono text-[6px] tracking-[0.08em] ${
                            tool.enabled
                              ? "border-[#344A38] bg-[#101A13] text-[#85A88C]"
                              : "border-[#332823] bg-[#120E0C] text-[#6A605A]"
                          }`}
                        >
                          <Wrench size={8} />
                          {tool.name}
                        </span>
                      ))
                    )}
                  </div>
                </div>
              </div>

              <div className="flex flex-wrap gap-2 sm:justify-end">
                <button
                  type="button"
                  disabled={isBusy || !server.enabled}
                  title={
                    server.enabled
                      ? "Discover and synchronize tools"
                      : "Enable this server before discovering tools"
                  }
                  onClick={() => void handleDiscover(server)}
                  className="flex items-center gap-1.5 border border-[#5A301E] bg-[#1A0E08] px-3 py-2 font-mono text-[7px] uppercase tracking-[0.12em] text-[#D96731] transition-colors hover:bg-[#281209] hover:text-[#F08046] disabled:cursor-not-allowed disabled:opacity-40"
                >
                  <RefreshCw
                    size={11}
                    className={
                      busyTarget === `discover-${server.id}`
                        ? "animate-spin"
                        : undefined
                    }
                  />

                  {busyTarget === `discover-${server.id}`
                    ? "Discovering"
                    : "Discover tools"}
                </button>

                <button
                  type="button"
                  disabled={isBusy}
                  onClick={() => openEditForm(server)}
                  className="flex items-center gap-1.5 border border-[#332019] px-3 py-2 font-mono text-[7px] uppercase tracking-[0.12em] text-[#81766E] transition-colors hover:text-[#D8CCC2] disabled:opacity-40"
                >
                  <Pencil size={11} />
                  Edit
                </button>

                <button
                  type="button"
                  disabled={isBusy}
                  onClick={() => void handleToggle(server)}
                  className="flex items-center gap-1.5 border border-[#332019] px-3 py-2 font-mono text-[7px] uppercase tracking-[0.12em] text-[#81766E] transition-colors hover:text-[#D8CCC2] disabled:opacity-40"
                >
                  <Power size={11} />

                  {busyTarget === server.id
                    ? "Working"
                    : server.enabled
                      ? "Disable"
                      : "Enable"}
                </button>

                <button
                  type="button"
                  disabled={isBusy}
                  onClick={() => void handleDelete(server)}
                  className="flex items-center gap-1.5 border border-[#54251D] px-3 py-2 font-mono text-[7px] uppercase tracking-[0.12em] text-[#B75D3E] transition-colors hover:bg-[#1B0D09] hover:text-[#EC7D55] disabled:opacity-40"
                >
                  <Trash2 size={11} />
                  Delete
                </button>
              </div>
            </motion.article>
          ))
        )}
      </div>
    </motion.section>
  );
}
