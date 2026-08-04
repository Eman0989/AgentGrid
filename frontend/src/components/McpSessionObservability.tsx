import {
  Activity,
  AlertTriangle,
  Clock3,
  Power,
  RefreshCw,
  RotateCcw,
  ServerCog,
  TimerReset,
  Zap,
} from "lucide-react";
import { motion } from "motion/react";

import type {
  McpServer,
  McpSessionManagerSnapshot,
  McpSessionSnapshot,
} from "../lib/agentgridApi";

type McpSessionObservabilityProps = {
  snapshot: McpSessionManagerSnapshot | null;
  servers: McpServer[];
  error: string | null;
  updatedAt: Date | null;
  refreshing: boolean;
  onRefresh: () => Promise<void> | void;
};

function formatTimestamp(value: number): string {
  if (!Number.isFinite(value) || value <= 0) {
    return "Unknown";
  }

  const date = new Date(value);

  if (Number.isNaN(date.getTime())) {
    return "Unknown";
  }

  return new Intl.DateTimeFormat("en", {
    dateStyle: "medium",
    timeStyle: "medium",
  }).format(date);
}

function formatUpdatedAt(value: Date | null): string {
  if (value === null) {
    return "Not synchronized";
  }

  return new Intl.DateTimeFormat("en", {
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  }).format(value);
}

function sessionStateClass(state: string): string {
  return state === "active"
    ? "border-[#31503B] bg-[#102018] text-[#79C796]"
    : "border-[#543025] bg-[#21100C] text-[#E38A66]";
}

function SessionRow({
  session,
  serverName,
  index,
}: {
  session: McpSessionSnapshot;
  serverName: string;
  index: number;
}) {
  return (
    <motion.article
      initial={{ opacity: 0, y: 6 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{
        duration: 0.25,
        delay: index * 0.04,
      }}
      className="border-b border-[#211610] px-5 py-5 last:border-b-0 sm:px-6"
    >
      <div className="flex flex-col gap-4 lg:flex-row lg:items-start lg:justify-between">
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-2.5">
            <span className="flex h-8 w-8 shrink-0 items-center justify-center border border-[#3B2117] bg-[#120C09] text-[#B74D22]">
              <ServerCog size={14} />
            </span>

            <div>
              <p className="font-mono text-[9px] text-[#D8CCC2]">
                {serverName}
              </p>

              <p className="mt-1 font-mono text-[7px] uppercase tracking-[0.12em] text-[#655B55]">
                Server #{session.server_id}
              </p>
            </div>

            <span
              className={`ml-1 border px-2.5 py-1 font-mono text-[7px] uppercase tracking-[0.13em] ${sessionStateClass(
                session.state,
              )}`}
            >
              {session.state}
            </span>
          </div>
        </div>

        <div className="grid grid-cols-2 gap-x-8 gap-y-3 sm:grid-cols-4">
          <div>
            <p className="font-mono text-[7px] uppercase tracking-[0.13em] text-[#655B55]">
              Generation
            </p>

            <p className="mt-1 font-mono text-[9px] text-[#CFC2B8]">
              {session.generation}
            </p>
          </div>

          <div>
            <p className="font-mono text-[7px] uppercase tracking-[0.13em] text-[#655B55]">
              Operations
            </p>

            <p className="mt-1 font-mono text-[9px] text-[#CFC2B8]">
              {session.operation_count}
            </p>
          </div>

          <div>
            <p className="font-mono text-[7px] uppercase tracking-[0.13em] text-[#655B55]">
              Started
            </p>

            <p className="mt-1 max-w-40 font-mono text-[8px] leading-5 text-[#8C8179]">
              {formatTimestamp(session.started_at_unix_ms)}
            </p>
          </div>

          <div>
            <p className="font-mono text-[7px] uppercase tracking-[0.13em] text-[#655B55]">
              Last activity
            </p>

            <p className="mt-1 max-w-40 font-mono text-[8px] leading-5 text-[#8C8179]">
              {formatTimestamp(session.last_used_at_unix_ms)}
            </p>
          </div>
        </div>
      </div>
    </motion.article>
  );
}

export default function McpSessionObservability({
  snapshot,
  servers,
  error,
  updatedAt,
  refreshing,
  onRefresh,
}: McpSessionObservabilityProps) {
  const serverNames = new Map(
    servers.map((server) => [server.id, server.name] as const),
  );

  const counters = snapshot?.counters;

  return (
    <motion.section
      initial={{ opacity: 0, y: 8 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{
        duration: 0.3,
        ease: "easeOut",
      }}
      className="border border-[#2A1A14] bg-[#0D0907]/90"
    >
      <div className="flex flex-col gap-5 border-b border-[#2A1A14] px-5 py-5 sm:flex-row sm:items-center sm:justify-between sm:px-6">
        <div>
          <p className="font-mono text-[7px] uppercase tracking-[0.18em] text-[#8D5C43]">
            Session observability
          </p>

          <h2 className="mt-2 font-display text-xl font-semibold tracking-[-0.035em] text-[#E8E2D5]">
            MCP runtime health
          </h2>

          <p className="mt-2 max-w-2xl text-sm leading-6 text-[#756B64]">
            Inspect persistent MCP processes, session reuse, lifecycle events,
            and runtime activity without exposing configuration or secrets.
          </p>
        </div>

        <div className="flex shrink-0 items-center gap-3">
          <div className="text-right">
            <p className="font-mono text-[7px] uppercase tracking-[0.13em] text-[#5F5650]">
              Last synchronized
            </p>

            <p className="mt-1 font-mono text-[8px] text-[#91857D]">
              {formatUpdatedAt(updatedAt)}
            </p>
          </div>

          <button
            type="button"
            disabled={refreshing}
            onClick={() => void onRefresh()}
            className="flex h-9 items-center gap-2 border border-[#3A251C] px-3 font-mono text-[7px] uppercase tracking-[0.13em] text-[#A9978C] transition hover:border-[#7B351E] hover:text-[#E8DCD3] disabled:cursor-not-allowed disabled:opacity-45"
          >
            <RefreshCw
              size={12}
              className={refreshing ? "animate-spin" : ""}
            />
            {refreshing ? "Refreshing" : "Refresh"}
          </button>
        </div>
      </div>

      {error !== null ? (
        <div className="flex items-start gap-3 border-b border-[#5A2419] bg-[#21100C] px-5 py-4 text-[#F18A62] sm:px-6">
          <AlertTriangle size={15} className="mt-0.5 shrink-0" />

          <div>
            <p className="font-mono text-[8px] uppercase tracking-[0.12em]">
              Runtime data unavailable
            </p>

            <p className="mt-1 text-xs leading-5 text-[#D98B70]">
              {error}
            </p>
          </div>
        </div>
      ) : null}

      {snapshot === null ? (
        <div className="flex min-h-56 items-center justify-center px-5 py-14 sm:px-6">
          <div className="text-center">
            <RefreshCw
              size={18}
              className="mx-auto animate-spin text-[#A74520]"
            />

            <p className="mt-4 font-mono text-[8px] uppercase tracking-[0.15em] text-[#665B55]">
              Loading MCP runtime status
            </p>
          </div>
        </div>
      ) : (
        <>
          <div className="grid border-b border-[#2A1A14] sm:grid-cols-3">
            <div className="border-b border-[#211610] px-5 py-5 sm:border-b-0 sm:border-r sm:px-6">
              <div className="flex items-center gap-2 text-[#A74520]">
                <Activity size={14} />

                <p className="font-mono text-[7px] uppercase tracking-[0.14em]">
                  Active sessions
                </p>
              </div>

              <p className="mt-3 font-display text-3xl font-semibold text-[#E8E2D5]">
                {snapshot.active_sessions}
              </p>

              <p className="mt-1 font-mono text-[7px] uppercase tracking-[0.12em] text-[#655B55]">
                {snapshot.tracked_slots} tracked slots
              </p>
            </div>

            <div className="border-b border-[#211610] px-5 py-5 sm:border-b-0 sm:border-r sm:px-6">
              <div className="flex items-center gap-2 text-[#A74520]">
                <Power size={14} />

                <p className="font-mono text-[7px] uppercase tracking-[0.14em]">
                  Session starts
                </p>
              </div>

              <p className="mt-3 font-display text-3xl font-semibold text-[#E8E2D5]">
                {counters?.starts ?? 0}
              </p>

              <p className="mt-1 font-mono text-[7px] uppercase tracking-[0.12em] text-[#655B55]">
                Persistent process generations
              </p>
            </div>

            <div className="px-5 py-5 sm:px-6">
              <div className="flex items-center gap-2 text-[#A74520]">
                <Zap size={14} />

                <p className="font-mono text-[7px] uppercase tracking-[0.14em]">
                  Session reuses
                </p>
              </div>

              <p className="mt-3 font-display text-3xl font-semibold text-[#E8E2D5]">
                {counters?.reuses ?? 0}
              </p>

              <p className="mt-1 font-mono text-[7px] uppercase tracking-[0.12em] text-[#655B55]">
                Calls avoiding process startup
              </p>
            </div>
          </div>

          <div className="flex flex-wrap gap-x-8 gap-y-4 border-b border-[#2A1A14] px-5 py-4 sm:px-6">
            <div className="flex items-center gap-2">
              <RotateCcw size={12} className="text-[#A74520]" />
              <span className="font-mono text-[7px] uppercase tracking-[0.12em] text-[#6F655E]">
                Invalidations
              </span>
              <span className="font-mono text-[9px] text-[#CFC2B8]">
                {counters?.invalidations ?? 0}
              </span>
            </div>

            <div className="flex items-center gap-2">
              <AlertTriangle size={12} className="text-[#A74520]" />
              <span className="font-mono text-[7px] uppercase tracking-[0.12em] text-[#6F655E]">
                Crashes
              </span>
              <span className="font-mono text-[9px] text-[#CFC2B8]">
                {counters?.crashes ?? 0}
              </span>
            </div>

            <div className="flex items-center gap-2">
              <TimerReset size={12} className="text-[#A74520]" />
              <span className="font-mono text-[7px] uppercase tracking-[0.12em] text-[#6F655E]">
                Timeouts
              </span>
              <span className="font-mono text-[9px] text-[#CFC2B8]">
                {counters?.timeouts ?? 0}
              </span>
            </div>

            <div className="flex items-center gap-2">
              <Clock3 size={12} className="text-[#A74520]" />
              <span className="font-mono text-[7px] uppercase tracking-[0.12em] text-[#6F655E]">
                Recorded sessions
              </span>
              <span className="font-mono text-[9px] text-[#CFC2B8]">
                {snapshot.sessions.length}
              </span>
            </div>
          </div>

          <div>
            <div className="border-b border-[#211610] px-5 py-4 sm:px-6">
              <p className="font-mono text-[7px] uppercase tracking-[0.16em] text-[#746A63]">
                Tracked runtime sessions
              </p>
            </div>

            {snapshot.sessions.length === 0 ? (
              <div className="px-5 py-14 text-center sm:px-6">
                <p className="font-mono text-[8px] uppercase tracking-[0.15em] text-[#665B55]">
                  No MCP process is currently tracked
                </p>
              </div>
            ) : (
              snapshot.sessions.map((session, index) => (
                <SessionRow
                  key={session.server_id}
                  session={session}
                  serverName={
                    serverNames.get(session.server_id) ??
                    `MCP server #${session.server_id}`
                  }
                  index={index}
                />
              ))
            )}
          </div>
        </>
      )}
    </motion.section>
  );
}
