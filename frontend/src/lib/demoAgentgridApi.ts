import type {
  ApiStatus,
  Approval,
  CreateExecutionInput,
  CreateMcpServerInput,
  CreatePolicyInput,
  Execution,
  McpServer,
  McpSessionManagerSnapshot,
  Policy,
  Tool,
  UpdateMcpServerInput,
  UpdatePolicyInput,
} from "./agentgridApi";

type DemoRequestOptions = {
  signal?: AbortSignal;
  method?: "GET" | "POST" | "PATCH" | "DELETE";
  body?: unknown;
};

const now = Date.now();

const isoMinutesAgo = (minutes: number) =>
  new Date(now - minutes * 60_000).toISOString();

let servers: McpServer[] = [
  {
    id: 1,
    name: "AgentGrid Demo MCP",
    transport: "stdio",
    configuration: {
      command: "agentgrid-demo-mcp",
      args: [],
      env: {},
      cwd: null,
      timeout_ms: 30000,
    },
    secret_refs: [],
    enabled: true,
    created_at: isoMinutesAgo(180),
    updated_at: isoMinutesAgo(8),
  },
  {
    id: 2,
    name: "Filesystem Review Server",
    transport: "stdio",
    configuration: {
      command: "filesystem-review-mcp",
      args: ["--read-only"],
      env: {},
      cwd: "/workspace",
      timeout_ms: 20000,
    },
    secret_refs: [],
    enabled: true,
    created_at: isoMinutesAgo(140),
    updated_at: isoMinutesAgo(22),
  },
  {
    id: 3,
    name: "Restricted Production Tools",
    transport: "stdio",
    configuration: {
      command: "production-tools-mcp",
      args: [],
      env: {},
      cwd: null,
      timeout_ms: 15000,
    },
    secret_refs: ["PRODUCTION_API_TOKEN"],
    enabled: false,
    created_at: isoMinutesAgo(95),
    updated_at: isoMinutesAgo(35),
  },
];

let tools: Tool[] = [
  {
    id: 1,
    server_id: 1,
    name: "echo",
    description: "Returns validated text through the deterministic demo MCP server.",
    input_schema: {
      type: "object",
      properties: {
        message: { type: "string" },
      },
      required: ["message"],
      additionalProperties: false,
    },
    annotations: { readOnlyHint: true },
    enabled: true,
    discovered_at: isoMinutesAgo(170),
    updated_at: isoMinutesAgo(10),
  },
  {
    id: 2,
    server_id: 1,
    name: "slow_operation",
    description: "Demonstrates timeout and persistent-session behavior.",
    input_schema: {
      type: "object",
      properties: {
        delay_ms: { type: "integer" },
      },
      required: ["delay_ms"],
    },
    annotations: {},
    enabled: true,
    discovered_at: isoMinutesAgo(170),
    updated_at: isoMinutesAgo(10),
  },
  {
    id: 3,
    server_id: 2,
    name: "read_project_file",
    description: "Reads an allowlisted project file.",
    input_schema: {
      type: "object",
      properties: {
        path: { type: "string" },
      },
      required: ["path"],
    },
    annotations: { readOnlyHint: true },
    enabled: true,
    discovered_at: isoMinutesAgo(120),
    updated_at: isoMinutesAgo(18),
  },
  {
    id: 4,
    server_id: 3,
    name: "deploy_production",
    description: "High-impact production action protected by approval policy.",
    input_schema: {
      type: "object",
      properties: {
        release: { type: "string" },
      },
      required: ["release"],
    },
    annotations: { destructiveHint: true },
    enabled: false,
    discovered_at: isoMinutesAgo(80),
    updated_at: isoMinutesAgo(35),
  },
];

let policies: Policy[] = [
  {
    id: 1,
    name: "Allow verified read-only tools",
    scope_kind: "global",
    server_id: null,
    tool_id: null,
    effect: "allow",
    priority: 100,
    conditions: { read_only: true },
    enabled: true,
    created_at: isoMinutesAgo(160),
    updated_at: isoMinutesAgo(12),
  },
  {
    id: 2,
    name: "Require approval for production actions",
    scope_kind: "server",
    server_id: 3,
    tool_id: null,
    effect: "require_approval",
    priority: 10,
    conditions: { environment: "production" },
    enabled: true,
    created_at: isoMinutesAgo(110),
    updated_at: isoMinutesAgo(26),
  },
  {
    id: 3,
    name: "Default deny unclassified tools",
    scope_kind: "global",
    server_id: null,
    tool_id: null,
    effect: "deny",
    priority: 1000,
    conditions: {},
    enabled: true,
    created_at: isoMinutesAgo(150),
    updated_at: isoMinutesAgo(12),
  },
];

let executions: Execution[] = [
  {
    id: 104,
    server_id: 1,
    tool_id: 1,
    policy_id: 1,
    status: "succeeded",
    requested_by: "portfolio-reviewer",
    input: { message: "Verify AgentGrid control path" },
    output: { message: "Verify AgentGrid control path" },
    error_message: null,
    requested_at: isoMinutesAgo(3),
    started_at: isoMinutesAgo(3),
    completed_at: isoMinutesAgo(3),
    duration_ms: 84,
    updated_at: isoMinutesAgo(3),
  },
  {
    id: 103,
    server_id: 3,
    tool_id: 4,
    policy_id: 2,
    status: "awaiting_approval",
    requested_by: "release-agent",
    input: { release: "v0.2.0" },
    output: null,
    error_message: null,
    requested_at: isoMinutesAgo(9),
    started_at: null,
    completed_at: null,
    duration_ms: null,
    updated_at: isoMinutesAgo(9),
  },
  {
    id: 102,
    server_id: 1,
    tool_id: 2,
    policy_id: 3,
    status: "denied",
    requested_by: "untrusted-agent",
    input: { delay_ms: 90000 },
    output: null,
    error_message: "Default-deny policy blocked the execution.",
    requested_at: isoMinutesAgo(18),
    started_at: null,
    completed_at: isoMinutesAgo(18),
    duration_ms: 7,
    updated_at: isoMinutesAgo(18),
  },
  {
    id: 101,
    server_id: 2,
    tool_id: 3,
    policy_id: 1,
    status: "succeeded",
    requested_by: "architecture-reviewer",
    input: { path: "docs/case-study/README.md" },
    output: { summary: "Technical case study loaded successfully." },
    error_message: null,
    requested_at: isoMinutesAgo(31),
    started_at: isoMinutesAgo(31),
    completed_at: isoMinutesAgo(31),
    duration_ms: 132,
    updated_at: isoMinutesAgo(31),
  },
];

let approvals: Approval[] = [
  {
    id: 1,
    execution_id: 103,
    status: "pending",
    requested_at: isoMinutesAgo(9),
    decided_at: null,
    decided_by: null,
    decision_reason: null,
    expires_at: new Date(now + 45 * 60_000).toISOString(),
    updated_at: isoMinutesAgo(9),
  },
];

const sessionSnapshot: McpSessionManagerSnapshot = {
  tracked_slots: 3,
  active_sessions: 2,
  sessions: [
    {
      server_id: 1,
      state: "ready",
      generation: 3,
      started_at_unix_ms: now - 54 * 60_000,
      last_used_at_unix_ms: now - 3 * 60_000,
      operation_count: 18,
    },
    {
      server_id: 2,
      state: "ready",
      generation: 1,
      started_at_unix_ms: now - 41 * 60_000,
      last_used_at_unix_ms: now - 31 * 60_000,
      operation_count: 7,
    },
  ],
  counters: {
    starts: 6,
    reuses: 31,
    invalidations: 2,
    crashes: 1,
    timeouts: 1,
  },
};

const status: ApiStatus = {
  status: "operational",
  service: "agentgrid-portfolio-demo",
  api_version: "v1",
  accepting_requests: true,
  database: "connected",
};

const clone = <T>(value: T): T => structuredClone(value);

const delay = () =>
  new Promise<void>((resolve) => {
    window.setTimeout(resolve, 120);
  });

const pathWithoutQuery = (path: string) => path.split("?", 1)[0];

const numericId = (value: string | undefined) => {
  const parsed = Number(value);

  if (!Number.isInteger(parsed)) {
    throw new Error("The requested demo record does not exist.");
  }

  return parsed;
};

const nextId = (records: Array<{ id: number }>) =>
  records.reduce((highest, record) => Math.max(highest, record.id), 0) + 1;

function policyForExecution(serverId: number, toolId: number): Policy | null {
  const candidates = policies
    .filter((policy) => policy.enabled)
    .filter((policy) => {
      if (policy.scope_kind === "tool") {
        return policy.tool_id === toolId;
      }

      if (policy.scope_kind === "server") {
        return policy.server_id === serverId;
      }

      return true;
    })
    .sort((left, right) => left.priority - right.priority);

  return candidates[0] ?? null;
}

export async function demoRequestJson<T>(
  rawPath: string,
  options: DemoRequestOptions = {},
): Promise<T> {
  if (options.signal?.aborted) {
    throw new DOMException("The request was aborted.", "AbortError");
  }

  await delay();

  const method = options.method ?? "GET";
  const path = pathWithoutQuery(rawPath);

  if (method === "GET" && path === "/api/v1/status") {
    return clone(status) as T;
  }

  if (method === "GET" && path === "/api/v1/mcp-sessions/status") {
    return clone(sessionSnapshot) as T;
  }

  if (method === "GET" && path === "/api/v1/mcp-servers") {
    return clone(servers) as T;
  }

  if (method === "GET" && path === "/api/v1/policies") {
    return clone(policies) as T;
  }

  if (method === "GET" && path === "/api/v1/executions") {
    return clone(executions) as T;
  }

  let match = path.match(/^\/api\/v1\/mcp-servers\/(\d+)\/tools$/);

  if (method === "GET" && match) {
    const serverId = numericId(match[1]);
    return clone(tools.filter((tool) => tool.server_id === serverId)) as T;
  }

  match = path.match(/^\/api\/v1\/mcp-servers\/(\d+)$/);

  if (match) {
    const serverId = numericId(match[1]);

    if (method === "PATCH") {
      const update = options.body as UpdateMcpServerInput;
      const index = servers.findIndex((server) => server.id === serverId);

      if (index < 0) {
        throw new Error("The requested MCP server does not exist.");
      }

      servers[index] = {
        ...servers[index],
        ...clone(update),
        updated_at: new Date().toISOString(),
      };

      return clone(servers[index]) as T;
    }

    if (method === "DELETE") {
      servers = servers.filter((server) => server.id !== serverId);
      tools = tools.filter((tool) => tool.server_id !== serverId);
      return undefined as T;
    }
  }

  if (method === "POST" && path === "/api/v1/mcp-servers") {
    const input = options.body as CreateMcpServerInput;
    const timestamp = new Date().toISOString();

    const server: McpServer = {
      id: nextId(servers),
      ...clone(input),
      created_at: timestamp,
      updated_at: timestamp,
    };

    servers = [server, ...servers];
    return clone(server) as T;
  }

  match = path.match(/^\/api\/v1\/mcp-servers\/(\d+)\/discover-tools$/);

  if (method === "POST" && match) {
    const serverId = numericId(match[1]);
    return clone(tools.filter((tool) => tool.server_id === serverId)) as T;
  }

  match = path.match(/^\/api\/v1\/policies\/(\d+)$/);

  if (match) {
    const policyId = numericId(match[1]);
    const index = policies.findIndex((policy) => policy.id === policyId);

    if (method === "GET") {
      if (index < 0) {
        throw new Error("The requested policy does not exist.");
      }

      return clone(policies[index]) as T;
    }

    if (method === "PATCH") {
      const update = options.body as UpdatePolicyInput;

      if (index < 0) {
        throw new Error("The requested policy does not exist.");
      }

      policies[index] = {
        ...policies[index],
        ...clone(update),
        updated_at: new Date().toISOString(),
      };

      return clone(policies[index]) as T;
    }

    if (method === "DELETE") {
      policies = policies.filter((policy) => policy.id !== policyId);
      return undefined as T;
    }
  }

  if (method === "POST" && path === "/api/v1/policies") {
    const input = options.body as CreatePolicyInput;
    const timestamp = new Date().toISOString();

    const policy: Policy = {
      id: nextId(policies),
      name: input.name,
      scope_kind: input.scope_kind,
      server_id: input.server_id ?? null,
      tool_id: input.tool_id ?? null,
      effect: input.effect,
      priority: input.priority ?? 100,
      conditions: clone(input.conditions ?? {}),
      enabled: input.enabled ?? true,
      created_at: timestamp,
      updated_at: timestamp,
    };

    policies = [policy, ...policies];
    return clone(policy) as T;
  }

  if (method === "POST" && path === "/api/v1/executions") {
    const input = options.body as CreateExecutionInput;
    const timestamp = new Date().toISOString();

    const execution: Execution = {
      id: nextId(executions),
      server_id: input.server_id,
      tool_id: input.tool_id,
      policy_id: null,
      status: "pending",
      requested_by: input.requested_by,
      input: clone(input.input ?? {}),
      output: null,
      error_message: null,
      requested_at: timestamp,
      started_at: null,
      completed_at: null,
      duration_ms: null,
      updated_at: timestamp,
    };

    executions = [execution, ...executions];
    return clone(execution) as T;
  }

  match = path.match(/^\/api\/v1\/executions\/(\d+)$/);

  if (method === "GET" && match) {
    const executionId = numericId(match[1]);
    const execution = executions.find((item) => item.id === executionId);

    if (!execution) {
      throw new Error("The requested execution does not exist.");
    }

    return clone(execution) as T;
  }

  match = path.match(/^\/api\/v1\/executions\/(\d+)\/dispatch$/);

  if (method === "POST" && match) {
    const executionId = numericId(match[1]);
    const index = executions.findIndex((item) => item.id === executionId);

    if (index < 0) {
      throw new Error("The requested execution does not exist.");
    }

    const execution = executions[index];
    const policy = policyForExecution(execution.server_id, execution.tool_id);
    const timestamp = new Date().toISOString();

    if (policy?.effect === "require_approval") {
      execution.status = "awaiting_approval";

      if (!approvals.some((approval) => approval.execution_id === execution.id)) {
        approvals.push({
          id: nextId(approvals),
          execution_id: execution.id,
          status: "pending",
          requested_at: timestamp,
          decided_at: null,
          decided_by: null,
          decision_reason: null,
          expires_at: new Date(Date.now() + 45 * 60_000).toISOString(),
          updated_at: timestamp,
        });
      }
    } else if (policy?.effect === "deny") {
      execution.status = "denied";
      execution.error_message = "A deterministic demo policy denied this execution.";
      execution.completed_at = timestamp;
      execution.duration_ms = 8;
    } else {
      execution.status = "succeeded";
      execution.started_at = timestamp;
      execution.completed_at = timestamp;
      execution.duration_ms = 96;
      execution.output = {
        demo: true,
        message: "The portfolio demo simulated a governed MCP tool execution.",
      };
    }

    execution.policy_id = policy?.id ?? null;
    execution.updated_at = timestamp;
    executions[index] = execution;

    return clone(execution) as T;
  }

  match = path.match(/^\/api\/v1\/executions\/(\d+)\/approval$/);

  if (match) {
    const executionId = numericId(match[1]);
    const existing = approvals.find(
      (approval) => approval.execution_id === executionId,
    );

    if (method === "GET") {
      if (!existing) {
        throw new Error("No approval exists for this execution.");
      }

      return clone(existing) as T;
    }

    if (method === "POST") {
      if (existing) {
        return clone(existing) as T;
      }

      const timestamp = new Date().toISOString();
      const approval: Approval = {
        id: nextId(approvals),
        execution_id: executionId,
        status: "pending",
        requested_at: timestamp,
        decided_at: null,
        decided_by: null,
        decision_reason: null,
        expires_at: new Date(Date.now() + 45 * 60_000).toISOString(),
        updated_at: timestamp,
      };

      approvals.push(approval);
      return clone(approval) as T;
    }
  }

  match = path.match(
    /^\/api\/v1\/executions\/(\d+)\/approval\/decision$/,
  );

  if (method === "POST" && match) {
    const executionId = numericId(match[1]);
    const approvalIndex = approvals.findIndex(
      (approval) => approval.execution_id === executionId,
    );

    if (approvalIndex < 0) {
      throw new Error("No approval exists for this execution.");
    }

    const body = options.body as {
      decision: "approved" | "rejected";
      decided_by: string;
      decision_reason?: string;
    };

    const timestamp = new Date().toISOString();
    const approval = approvals[approvalIndex];

    approval.status = body.decision;
    approval.decided_at = timestamp;
    approval.decided_by = body.decided_by;
    approval.decision_reason = body.decision_reason ?? null;
    approval.updated_at = timestamp;

    const executionIndex = executions.findIndex(
      (execution) => execution.id === executionId,
    );

    if (executionIndex >= 0) {
      const execution = executions[executionIndex];
      execution.status =
        body.decision === "approved"
          ? "succeeded"
          : "denied";
      execution.output =
        body.decision === "approved"
          ? {
              demo: true,
              message: "Approved portfolio execution completed.",
            }
          : null;
      execution.error_message =
        body.decision === "rejected"
          ? "The portfolio approval request was rejected."
          : null;
      execution.started_at =
        body.decision === "approved"
          ? timestamp
          : execution.started_at;
      execution.completed_at = timestamp;
      execution.duration_ms = 118;
      execution.updated_at = timestamp;
      executions[executionIndex] = execution;
    }

    approvals[approvalIndex] = approval;
    return clone(approval) as T;
  }

  throw new Error(
    `The portfolio demo does not implement ${method} ${path}.`,
  );
}
