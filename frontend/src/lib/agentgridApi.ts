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

export type DashboardSnapshot = {
  status: ApiStatus;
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

async function requestJson<T>(path: string, signal?: AbortSignal): Promise<T> {
  const response = await fetch(`${API_BASE_URL}${path}`, {
    signal,
    headers: {
      Accept: "application/json",
    },
  });

  if (!response.ok) {
    let message = `AgentGrid API request failed (${response.status})`;

    try {
      const body = (await response.json()) as ApiErrorBody;

      if (body.message) {
        message = body.message;
      }
    } catch {
      // Keep the status-based fallback message.
    }

    throw new Error(message);
  }

  return (await response.json()) as T;
}

export async function loadDashboardSnapshot(
  signal?: AbortSignal,
): Promise<DashboardSnapshot> {
  const [status, servers, policies, executions] = await Promise.all([
    requestJson<ApiStatus>("/api/v1/status", signal),
    requestJson<McpServer[]>("/api/v1/mcp-servers", signal),
    requestJson<Policy[]>("/api/v1/policies", signal),
    requestJson<Execution[]>("/api/v1/executions?limit=20", signal),
  ]);

  const toolGroups = await Promise.all(
    servers.map((server) =>
      requestJson<Tool[]>(`/api/v1/mcp-servers/${server.id}/tools`, signal),
    ),
  );

  return {
    status,
    servers,
    tools: toolGroups.flat(),
    policies,
    executions,
  };
}
