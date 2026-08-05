# AgentGrid Architecture

AgentGrid v1 is a local control plane for governing MCP tool execution.

## Components

```mermaid
flowchart LR
    UI[React operations dashboard]
    API[Rust Axum API]
    POLICY[Policy engine]
    DB[(PostgreSQL)]
    SESSION[Persistent MCP session manager]
    MCP[Local stdio MCP servers]

    UI -->|HTTP /api/v1| API
    API --> POLICY
    API --> DB
    API --> SESSION
    SESSION -->|JSON-RPC over stdio| MCP
```

## Frontend

The frontend uses React, TypeScript, Vite, Tailwind, Motion, and Three.js.

Its operational views include:

- overview
- executions
- policies and approvals
- MCP server management
- MCP session operations

A centralized API client loads status, servers, discovered tools, policies,
executions, and the safe MCP session snapshot.

The cinematic entry experience and control-plane dashboard are separate UI
concerns. Operational integration does not depend on modifying the cinematic
sequence.

## Rust workspace

### `agentgrid-api`

Responsibilities:

- HTTP route registration
- request and payload validation
- application state
- server and tool administration
- policy and approval endpoints
- execution creation and dispatch
- audit-event access
- MCP session-status exposure
- migration startup and graceful shutdown

Important read-only status endpoints:

```text
GET /health
GET /api/v1/status
GET /api/v1/mcp-sessions/status
```

### `agentgrid-core`

Contains shared domain types and execution-state rules used across the
control plane.

### `agentgrid-db`

Contains:

- PostgreSQL models
- migrations
- repository operations
- transactional execution lifecycle updates
- policy and audit persistence
- tool synchronization

### `agentgrid-policy`

Evaluates enabled policies deterministically.

Policy effects are:

```text
allow
deny
require_approval
```

When no policy matches, evaluation returns default deny.

Policy selection accounts for scope, priority, and deterministic tie-breaking.

### `agentgrid-mcp`

Contains:

- stdio server configuration parsing
- secret-reference validation and resolution
- child-process environment construction
- MCP client initialization
- tool discovery
- tool dispatch
- persistent session management
- session lifecycle counters
- deterministic demo MCP server

## Control-plane request flow

### Server registration and discovery

```mermaid
sequenceDiagram
    participant UI as Dashboard
    participant API as AgentGrid API
    participant DB as PostgreSQL
    participant MCP as MCP server

    UI->>API: Register MCP server
    API->>DB: Persist safe configuration and secret names
    UI->>API: Discover tools
    API->>MCP: Start/reuse session and call tools/list
    MCP-->>API: Tool definitions
    API->>DB: Synchronize tools
    API-->>UI: Registered tools
```

### Execution dispatch

1. A caller creates an execution containing server, tool, requester, and input.
2. AgentGrid validates that the server and tool exist and are enabled.
3. The policy engine resolves an effective policy.
4. A deny decision terminates the execution safely.
5. An approval decision records an approval requirement.
6. An allow decision permits dispatch.
7. Input is validated against the discovered tool schema.
8. The MCP session manager starts or reuses the server process.
9. AgentGrid performs the MCP tool call.
10. Output, errors, timing, status, and audit activity are persisted.

## Persistent MCP sessions

AgentGrid owns one synchronized session slot per tracked MCP server.

A session is created lazily on the first discovery or dispatch operation.
Subsequent operations reuse the active process rather than starting a new
process for every call.

Each active session records safe operational metadata:

- server identifier
- active state
- generation number
- start timestamp
- last-used timestamp
- operation count

Manager-wide counters record:

- starts
- reuses
- invalidations
- crashes
- timeouts

Relevant server updates, disabling, or deletion invalidate the session.
The next valid operation creates a new generation. AgentGrid shuts down
remaining MCP sessions during graceful API shutdown.

## Session observability

The API exposes:

```text
GET /api/v1/mcp-sessions/status
```

Example shape:

```json
{
  "tracked_slots": 1,
  "active_sessions": 1,
  "counters": {
    "starts": 1,
    "reuses": 1,
    "invalidations": 0,
    "crashes": 0,
    "timeouts": 0
  },
  "sessions": [
    {
      "server_id": 23,
      "state": "active",
      "generation": 1,
      "started_at_unix_ms": 0,
      "last_used_at_unix_ms": 0,
      "operation_count": 2
    }
  ]
}
```

The timestamps above are illustrative. The endpoint intentionally excludes
commands, arguments, working directories, environment values, and resolved
secrets.

## Persistence boundary

PostgreSQL stores control-plane records including:

- MCP servers
- safe server configuration
- secret-reference names
- discovered tools
- policies
- executions
- approvals
- audit events

Resolved secret values and live MCP process handles are not stored in the
database.

## Failure behavior

AgentGrid records controlled failures for:

- invalid configuration
- missing referenced secrets
- schema-invalid tool input
- process startup failure
- MCP initialization failure
- transport failure
- timeout
- tool-level error
- policy denial
- rejected approval

A failed execution remains inspectable instead of disappearing from the
control-plane history.

## Concurrency boundary

Per-server session access is synchronized so concurrent operations cannot
create conflicting active processes for the same server. Execution lifecycle
updates are also guarded by state-transition rules and database persistence.

## v1 deployment boundary

The current architecture is intentionally local and single-control-plane.
Authentication, tenancy, distributed workers, external vaults, TLS
termination, and high availability are outside the v1 boundary.
