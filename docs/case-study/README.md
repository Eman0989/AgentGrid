# AgentGrid Technical Case Study

## Executive summary

AgentGrid is a local control plane for governed Model Context Protocol (MCP) tool execution. It sits between an operator and registered MCP servers, discovers tools, evaluates policy before execution, routes sensitive requests through human approval, dispatches allowed calls through persistent stdio sessions, and records the lifecycle in PostgreSQL.

The project combines a React operations dashboard, an Axum API, five Rust workspace crates, SQLx persistence, a deterministic demo MCP server, automated testing, continuous integration, and a one-command Docker Compose deployment.

The central engineering question was:

> How can an MCP tool call be made observable, policy-controlled, recoverable, and auditable before it reaches an external process?

---

## 1. Problem

Direct MCP invocation creates governance and reliability risks:

- a server or tool may be disabled;
- input may not satisfy the declared tool schema;
- a request may require human approval;
- a policy may deny the call;
- an MCP child process may fail, hang, crash, or return malformed data;
- secrets may be needed at runtime but must not be persisted;
- concurrent dispatch attempts may race;
- operators need durable evidence of each decision and result.

AgentGrid therefore treats a tool call as a controlled execution lifecycle rather than a single proxy request.

---

## 2. Goals and v1 boundaries

### Goals

AgentGrid v1 was built to:

1. register and manage stdio MCP servers;
2. discover and synchronize tools;
3. evaluate global, server, and tool policies;
4. enforce allow, deny, and require-approval decisions;
5. validate tool input before dispatch;
6. reuse persistent MCP child processes;
7. recover from process and protocol failures;
8. persist executions, approvals, and audit events;
9. expose the control plane through a typed HTTP API;
10. provide an operator dashboard;
11. run through one Docker Compose command;
12. prove behavior through unit, integration, and end-to-end tests.

### Current boundaries

- MCP transport support is limited to stdio.
- The deployment is a local single-operator stack.
- Multi-tenant authorization is not implemented.
- Session ownership is local to one API process.
- The policy-condition model is intentionally small.
- The frontend is an operations console, not a general workflow builder.

---

## 3. System architecture

```mermaid
flowchart LR
    Operator[Operator] --> UI[React dashboard]
    UI -->|HTTP /api/v1| Nginx[Nginx]
    Nginx --> API[Axum API]

    API --> Policy[agentgrid-policy]
    API --> DBLayer[agentgrid-db]
    API --> Sessions[agentgrid-mcp]
    API --> Core[agentgrid-core]

    DBLayer --> PostgreSQL[(PostgreSQL)]
    Sessions --> MCP[MCP stdio child processes]
```

| Boundary | Responsibility |
| --- | --- |
| `agentgrid-api` | routing, validation, orchestration, state transitions |
| `agentgrid-core` | shared domain primitives |
| `agentgrid-db` | SQLx models, migrations, repositories, transactions |
| `agentgrid-policy` | deterministic policy matching and resolution |
| `agentgrid-mcp` | stdio protocol, secret injection, persistent sessions |
| React frontend | operator workflows and observability |
| Nginx | static delivery, SPA fallback, API reverse proxy |
| PostgreSQL | durable control-plane and audit state |

The monorepo keeps frontend, backend, infrastructure, documentation, and CI in one versioned unit. This is useful because governed dispatch crosses every boundary: API validation, policy resolution, database state, process management, audit history, UI rendering, and tests.

---

## 4. Data model

AgentGrid stores control-plane data in the `agentgrid` PostgreSQL schema.

| Table | Purpose |
| --- | --- |
| `mcp_servers` | server registry, transport configuration, secret references |
| `tools` | discovered tool metadata, input schema, annotations |
| `policies` | global, server, or tool governance rules |
| `executions` | requested calls and their lifecycle state |
| `approvals` | one human-review record per execution |
| `audit_events` | chronological security and operational history |

The schema enforces key invariants:

- unique, non-empty server and policy names;
- tool names unique per server;
- policy scope fields consistent with `global`, `server`, or `tool`;
- effects restricted to `allow`, `deny`, and `require_approval`;
- valid execution and approval states;
- JSON fields constrained to the required object or array type;
- server/tool ownership protected through composite foreign keys;
- valid timestamps and non-negative durations.

Indexes support active-policy resolution, recent execution lists, approval queues, and audit history. The API applies embedded SQLx migrations when it starts.

---

## 5. Governed execution lifecycle

```mermaid
stateDiagram-v2
    [*] --> Pending: request created
    Pending --> Denied: deny policy
    Pending --> AwaitingApproval: require_approval
    Pending --> Running: allowed and dispatched
    AwaitingApproval --> Pending: approved
    AwaitingApproval --> Denied: rejected
    Running --> Succeeded: tool result
    Running --> Failed: MCP failure
    Pending --> Cancelled
    Succeeded --> [*]
    Failed --> [*]
    Denied --> [*]
    Cancelled --> [*]
```

### Request validation

Before execution, the API verifies that:

- the server exists and is enabled;
- the tool belongs to that server and is enabled;
- the client did not select its own policy identifier;
- the input is a JSON object;
- the input satisfies the tool's stored JSON Schema.

Invalid input is rejected before a dispatchable execution is created.

### Policy resolution

Policies can target:

- all servers and tools;
- one MCP server;
- one tool on one server.

The policy engine resolves matching rules deterministically. Lower priority values win, and the policy identifier breaks equal-priority ties. No matching policy results in default deny.

### Transactional decision persistence

Execution creation and policy resolution are stored together. The execution starts in the state produced by the policy, the selected policy identifier is recorded, and the related audit event is appended in the same transaction.

### Dispatch

Only a pending execution can be dispatched. The API validates transport and schema again, atomically claims the execution, acquires the MCP session, and sends the tool call.

Success records output and duration. Process, timeout, protocol, or tool errors move the execution to `failed` with durable error and audit information.

State predicates prevent repeated or concurrent dispatch from claiming the same execution twice.

---

## 6. Policies and human approval

### Policy effects

| Effect | Behavior |
| --- | --- |
| `allow` | execution may proceed to dispatch |
| `deny` | execution becomes terminal before MCP contact |
| `require_approval` | execution enters human review |

An approval-required execution receives one approval record. A reviewer can approve or reject it, identify themselves, and provide an optional reason.

Approval resolution is transactional: the approval status, execution status, and audit event change together. A pending approval can only be decided once.

The frontend exposes policy creation and editing, policy enable/disable controls, awaiting-approval executions, and explicit approve/reject actions.

---

## 7. MCP discovery and persistent sessions

AgentGrid v1 supports stdio MCP servers.

### Tool discovery

Discovery:

1. loads the registered server;
2. rejects disabled or unsupported transports;
3. acquires the persistent session;
4. requests the MCP tool list;
5. maps discovered definitions into database models;
6. synchronizes tools while preserving identifiers where possible.

### Session reuse

The session manager keeps one active session slot per server. Requests reuse an initialized child process rather than spawning one for every call.

Benefits include lower dispatch overhead, stable process lifecycle, and observable session state.

### Invalidation and recovery

Execution-affecting server changes invalidate the session so the next request starts from updated configuration. Metadata-only changes can preserve the existing process. Deleting or disabling a server also closes its session.

Tests cover:

- initialization timeout;
- child exit during startup;
- malformed protocol responses;
- child crash after successful use;
- reuse across repeated calls;
- restart after configuration changes;
- one replacement session shared by concurrent callers;
- disable and re-enable behavior.

---

## 8. Secret boundary

Server records store secret references, not secret values.

At runtime, the MCP layer:

1. validates reference names;
2. resolves only the requested environment values;
3. prevents references from overriding configured literal values;
4. injects the resolved secrets into the child process;
5. avoids persisting the values;
6. avoids returning or logging them.

Tests cover duplicate and invalid references, missing values, override attempts, and end-to-end non-leakage.

This establishes the correct boundary for v1: durable configuration stores references while secret material remains runtime-only.

---

## 9. Failure behavior

| Failure | Response |
| --- | --- |
| disabled server or tool | rejected before dispatch |
| no matching policy | denied by default |
| invalid schema or input | blocked before dispatch |
| missing MCP executable | execution failed |
| initialization timeout | execution failed |
| child exits during startup | execution failed |
| malformed protocol response | execution failed |
| MCP tool error | execution failed |
| child crashes after use | session recreated on demand |
| duplicate dispatch | rejected by state guard |
| duplicate approval decision | rejected transactionally |

The system does not hide failure. It converts failure into a durable, inspectable control-plane result.

---

## 10. Auditability

The repository owns multi-record transitions such as:

- creating a policy-resolved execution;
- requesting approval;
- deciding approval;
- starting an execution;
- completing or failing an execution.

Each transition updates the execution and appends the related audit event in one transaction.

The audit trail is append-only at the application layer. Repository operations append events and list them chronologically rather than updating historical events.

This allows an operator to reconstruct who requested a call, which policy controlled it, whether approval occurred, when dispatch started, and how the MCP call ended.

---

## 11. Operator dashboard

The React frontend is organized around operational workflows.

### MCP server management

Operators can register, edit, enable, disable, discover tools for, and delete stdio servers. Configuration includes command, arguments, environment, timeout, and secret references.

### Policy and approval management

Operators can create global, server, and tool policies; select effects and priorities; edit or disable rules; and decide pending approvals.

### Execution management

Operators can select a server and tool, submit JSON input, identify the requester, create governed executions, dispatch eligible requests, and inspect results.

### Session observability

The dashboard reports tracked session slots, active sessions, states, counters, and recent updates.

The frontend uses relative `/api/v1` requests. Vite proxies them during development, and Nginx proxies them inside Docker.

---

## 12. Deployment

```mermaid
flowchart LR
    Browser -->|127.0.0.1:3000| Frontend[Nginx + React]
    Frontend -->|Docker network :8080| API[Rust API]
    API -->|Docker network :5432| DB[(PostgreSQL 18)]
```

The backend uses a multi-stage Rust build and a smaller Debian runtime. The API and deterministic demo MCP binaries are copied into the runtime, which runs as a non-root user.

The frontend uses Node.js for its production build and Nginx for static assets, SPA fallback, reverse proxying, and health checks.

Docker Compose provides:

- PostgreSQL persistence through a named volume;
- health checks for all services;
- dependency ordering;
- localhost-only published ports;
- environment customization;
- one-command startup.

The API waits for healthy PostgreSQL, and the frontend waits for a healthy API.

---

## 13. Testing and CI

### Unit tests

Unit tests cover policy resolution, request validation, JSON Schema validation, MCP configuration, secret references, session-manager behavior, and model defaults.

### PostgreSQL integration tests

Repository tests exercise real SQL for server CRUD, tool synchronization, policy-resolved execution creation, approvals, audit history, and updates.

### MCP end-to-end tests

The API suite launches the deterministic demo server and verifies successful dispatch, denial, approvals, schema rejection, child-process failures, malformed protocol data, concurrency guards, secret non-leakage, persistent reuse, invalidation, and recovery.

### GitHub Actions

CI runs on `main`, feature branches, and pull requests. It:

1. starts PostgreSQL 18.4;
2. installs Node.js 24;
3. installs stable Rust with rustfmt and Clippy;
4. installs frontend dependencies;
5. builds the frontend;
6. checks formatting;
7. runs Clippy with warnings denied;
8. runs workspace tests;
9. runs PostgreSQL integration tests;
10. runs MCP end-to-end tests.

The workflow validates UI, database, policy, process, and protocol changes together.

---

## 14. Engineering trade-offs

### Persistent sessions

Persistent sessions reduce process startup overhead but require synchronization, invalidation, crash recovery, and graceful shutdown. AgentGrid accepts that complexity because controlled session lifecycle is central to the project.

### In-memory ownership

One API process owns the session manager. This keeps v1 understandable, but horizontal scaling would require coordinated ownership or a dedicated session service.

### PostgreSQL transactions

Transactional state changes add repository complexity but prevent executions, approvals, and audit records from disagreeing after partial failure.

### Default deny

Default deny is less convenient during initial setup but prevents ungoverned execution when policy configuration is missing.

### JSONB configuration

JSONB supports evolving MCP configuration, tool schemas, annotations, and policy conditions. The trade-off is the need for validation in both Rust and PostgreSQL.

### Localhost deployment

Localhost-only ports are appropriate for development. A hosted release will require authentication, TLS, managed secrets, network policy, and production database operations.

---

## 15. Results

![AgentGrid operations dashboard](../assets/dashboard-overview.png)

_AgentGrid running as a governed MCP control plane with server, tool, policy, execution, approval, and session observability._

The completed system demonstrates:

- deterministic policy resolution;
- human approval transitions;
- schema-gated dispatch;
- persistent external-process management;
- timeout and crash recovery;
- runtime-only secret injection;
- transactional audit history;
- database-backed control-plane state;
- an operator-facing React interface;
- repeatable Docker packaging;
- CI with real PostgreSQL and MCP processes.

The dashboard provides visual proof, while migrations, tests, CI, and containers provide behavioral proof.

---

## 16. Limitations and next steps

The strongest future improvements are:

1. authentication and role-based authorization;
2. managed secret storage;
3. remote MCP transports;
4. richer policy-condition evaluation;
5. approval expiration handling;
6. structured metrics and distributed tracing;
7. pagination and filtering for large histories;
8. frontend code-splitting;
9. a production deployment topology;
10. coordinated sessions across multiple API replicas.

---

## 17. Reproduction

Start the stack:

```bash
cp .env.example .env
docker compose up --build --detach --wait
```

Open `http://localhost:3000`.

Check health:

```bash
docker compose ps
curl http://localhost:3000/health
curl http://localhost:3000/api/v1/status
```

Run verification:

```bash
npm run verify
npm run test:integration
npm run test:mcp:e2e
```

Stop while preserving data:

```bash
docker compose down
```

---

## 18. Key lessons

1. **Governance must happen before dispatch.** Logging after a call is not equivalent to controlling it.
2. **State transitions belong in transactions.** Execution, approval, and audit records must move together.
3. **Persistent processes require lifecycle design.** Reuse is safe only when invalidation and recovery are explicit.
4. **Secrets should be referenced, not stored.** Durable configuration and runtime material need separate boundaries.
5. **A portfolio system needs behavioral proof.** Screenshots explain the interface; tests, migrations, CI, and containers prove the engineering.
