import { demoRequestJson } from "./demoAgentgridApi";

export type ApiStatus = {
  status: string;
  service: string;
  api_version: string;
  accepting_requests: boolean;
  database: string;
};

export type McpServer = {
  id: number;
  name: string;
  transport: string;
  configuration: unknown;
  secret_refs: unknown;
  enabled: boolean;
  created_at: string;
  updated_at: string;
};

export type CreateMcpServerInput = {
  name: string;
  transport: string;
  configuration: Record<string, unknown>;
  secret_refs: string[];
  enabled: boolean;
};

export type UpdateMcpServerInput = Partial<CreateMcpServerInput>;

export type Tool = {
  id: number;
  server_id: number;
  name: string;
  description: string | null;
  input_schema: unknown;
  annotations: unknown;
  enabled: boolean;
  discovered_at: string;
  updated_at: string;
};

export type Policy = {
  id: number;
  name: string;
  scope_kind: string;
  server_id: number | null;
  tool_id: number | null;
  effect: string;
  priority: number;
  conditions: unknown;
  enabled: boolean;
  created_at: string;
  updated_at: string;
};

export type PolicyScopeKind = "global" | "server" | "tool";

export type PolicyEffect = "allow" | "deny" | "require_approval";

export type CreatePolicyInput = {
  name: string;
  scope_kind: PolicyScopeKind;
  server_id?: number;
  tool_id?: number;
  effect: PolicyEffect;
  priority?: number;
  conditions?: Record<string, unknown>;
  enabled?: boolean;
};

export type UpdatePolicyInput = Partial<CreatePolicyInput>;

export type ApprovalDecision = "approved" | "rejected";

export type Approval = {
  id: number;
  execution_id: number;
  status: string;
  requested_at: string;
  decided_at: string | null;
  decided_by: string | null;
  decision_reason: string | null;
  expires_at: string | null;
  updated_at: string;
};

export type DecideApprovalInput = {
  decision: ApprovalDecision;
  decided_by: string;
  decision_reason?: string;
};

export type Execution = {
  id: number;
  server_id: number;
  tool_id: number;
  policy_id: number | null;
  status: string;
  requested_by: string;
  input: unknown;
  output: unknown | null;
  error_message: string | null;
  requested_at: string;
  started_at: string | null;
  completed_at: string | null;
  duration_ms: number | null;
  updated_at: string;
};

export type CreateExecutionInput = {
  server_id: number;
  tool_id: number;
  requested_by: string;
  input?: Record<string, unknown>;
};

export type McpSessionCountersSnapshot = {
  starts: number;
  reuses: number;
  invalidations: number;
  crashes: number;
  timeouts: number;
};

export type McpSessionSnapshot = {
  server_id: number;
  state: string;
  generation: number;
  started_at_unix_ms: number;
  last_used_at_unix_ms: number;
  operation_count: number;
};

export type McpSessionManagerSnapshot = {
  tracked_slots: number;
  active_sessions: number;
  sessions: McpSessionSnapshot[];
  counters: McpSessionCountersSnapshot;
};

export type DashboardSnapshot = {
  status: ApiStatus;
  mcpSessions: McpSessionManagerSnapshot;
  servers: McpServer[];
  tools: Tool[];
  policies: Policy[];
  executions: Execution[];
};

type ApiErrorBody = {
  message?: string;
};

const API_BASE_URL = (
  import.meta.env.VITE_AGENTGRID_API_BASE_URL ?? ""
).replace(/\/$/, "");

type RequestOptions = {
  signal?: AbortSignal;
  method?: "GET" | "POST" | "PATCH" | "DELETE";
  body?: unknown;
};

async function requestJson<T>(
  path: string,
  options: RequestOptions = {},
): Promise<T> {
  const { signal, method = "GET", body } = options;

  if (import.meta.env.VITE_AGENTGRID_DEMO_MODE === "true") {
    return demoRequestJson<T>(path, options);
  }

  const headers: Record<string, string> = {
    Accept: "application/json",
  };

  if (body !== undefined) {
    headers["Content-Type"] = "application/json";
  }

  const response = await fetch(`${API_BASE_URL}${path}`, {
    method,
    signal,
    headers,
    body: body === undefined ? undefined : JSON.stringify(body),
  });

  if (!response.ok) {
    let message = `AgentGrid API request failed (${response.status})`;

    try {
      const errorBody = (await response.json()) as ApiErrorBody;

      if (errorBody.message) {
        message = errorBody.message;
      }
    } catch {
      // Keep the status-based fallback message.
    }

    throw new Error(message);
  }

  if (response.status === 204) {
    return undefined as T;
  }

  return (await response.json()) as T;
}

export async function createMcpServer(
  input: CreateMcpServerInput,
): Promise<McpServer> {
  return requestJson<McpServer>("/api/v1/mcp-servers", {
    method: "POST",
    body: input,
  });
}

export async function updateMcpServer(
  serverId: number,
  input: UpdateMcpServerInput,
): Promise<McpServer> {
  return requestJson<McpServer>(`/api/v1/mcp-servers/${serverId}`, {
    method: "PATCH",
    body: input,
  });
}

export async function deleteMcpServer(serverId: number): Promise<void> {
  await requestJson<void>(`/api/v1/mcp-servers/${serverId}`, {
    method: "DELETE",
  });
}

export async function discoverMcpServerTools(
  serverId: number,
): Promise<Tool[]> {
  return requestJson<Tool[]>(`/api/v1/mcp-servers/${serverId}/discover-tools`, {
    method: "POST",
  });
}

export async function createPolicy(input: CreatePolicyInput): Promise<Policy> {
  return requestJson<Policy>("/api/v1/policies", {
    method: "POST",
    body: input,
  });
}

export async function getPolicy(policyId: number): Promise<Policy> {
  return requestJson<Policy>(`/api/v1/policies/${policyId}`);
}

export async function updatePolicy(
  policyId: number,
  input: UpdatePolicyInput,
): Promise<Policy> {
  return requestJson<Policy>(`/api/v1/policies/${policyId}`, {
    method: "PATCH",
    body: input,
  });
}

export async function deletePolicy(policyId: number): Promise<void> {
  await requestJson<void>(`/api/v1/policies/${policyId}`, {
    method: "DELETE",
  });
}

export async function createExecution(
  input: CreateExecutionInput,
): Promise<Execution> {
  return requestJson<Execution>("/api/v1/executions", {
    method: "POST",
    body: input,
  });
}

export async function getExecution(executionId: number): Promise<Execution> {
  return requestJson<Execution>(`/api/v1/executions/${executionId}`);
}

export async function dispatchExecution(
  executionId: number,
): Promise<Execution> {
  return requestJson<Execution>(`/api/v1/executions/${executionId}/dispatch`, {
    method: "POST",
  });
}

export async function getExecutionApproval(
  executionId: number,
): Promise<Approval> {
  return requestJson<Approval>(`/api/v1/executions/${executionId}/approval`);
}

export async function requestExecutionApproval(
  executionId: number,
): Promise<Approval> {
  return requestJson<Approval>(`/api/v1/executions/${executionId}/approval`, {
    method: "POST",
  });
}

export async function decideExecutionApproval(
  executionId: number,
  input: DecideApprovalInput,
): Promise<Approval> {
  return requestJson<Approval>(
    `/api/v1/executions/${executionId}/approval/decision`,
    {
      method: "POST",
      body: input,
    },
  );
}

export async function loadDashboardSnapshot(
  signal?: AbortSignal,
): Promise<DashboardSnapshot> {
  const [
    status,
    mcpSessions,
    servers,
    policies,
    executions,
  ] = await Promise.all([
    requestJson<ApiStatus>("/api/v1/status", { signal }),
    requestJson<McpSessionManagerSnapshot>(
      "/api/v1/mcp-sessions/status",
      { signal },
    ),
    requestJson<McpServer[]>("/api/v1/mcp-servers", { signal }),
    requestJson<Policy[]>("/api/v1/policies", { signal }),
    requestJson<Execution[]>("/api/v1/executions?limit=20", { signal }),
  ]);

  const toolGroups = await Promise.all(
    servers.map((server) =>
      requestJson<Tool[]>(`/api/v1/mcp-servers/${server.id}/tools`, { signal }),
    ),
  );

  return {
    status,
    mcpSessions,
    servers,
    tools: toolGroups.flat(),
    policies,
    executions,
  };
}
