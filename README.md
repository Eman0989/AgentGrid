<div align="center">

<img src="./frontend/public/favicon.svg" alt="AgentGrid logo" width="92" />

# 🛡️ AgentGrid

### Governed MCP Tool Execution and Persistent Session Control Plane

**Govern. Validate. Approve. Execute. Observe. Audit.**

<img
  src="https://readme-typing-svg.demolab.com?font=JetBrains+Mono&weight=600&size=22&duration=2800&pause=900&color=F5B942&center=true&vCenter=true&width=760&lines=Govern+MCP+tool+execution;Enforce+default-deny+policies;Observe+persistent+MCP+sessions;Audit+every+execution+decision"
  alt="Animated AgentGrid capability banner"
/>

<br />

[![Release](https://img.shields.io/badge/release-v0.2.0-18181b?style=for-the-badge&logo=github)](https://github.com/Eman0989/AgentGrid/releases/tag/v0.2.0)

[Live portfolio demo](https://eman0989.github.io/AgentGrid/) · [Changelog](CHANGELOG.md) · [v0.2.0 release notes](docs/releases/v0.2.0.md)
[![AgentGrid CI](https://img.shields.io/github/actions/workflow/status/Eman0989/AgentGrid/ci.yml?branch=main&style=for-the-badge&label=AgentGrid%20CI)](https://github.com/Eman0989/AgentGrid/actions/workflows/ci.yml)
![Rust](https://img.shields.io/badge/Rust-control%20plane-18181b?style=for-the-badge&logo=rust)
![React](https://img.shields.io/badge/React-TypeScript-18181b?style=for-the-badge&logo=react)
![PostgreSQL](https://img.shields.io/badge/PostgreSQL-persistence-18181b?style=for-the-badge&logo=postgresql)
![MCP](https://img.shields.io/badge/MCP-stdio%20sessions-18181b?style=for-the-badge)

</div>

---

## 🌐 Project Overview

AgentGrid is a developer-focused control plane for governing tools exposed by
Model Context Protocol servers.

It combines a Rust API, PostgreSQL persistence, deterministic policy
evaluation, approval workflows, persistent MCP sessions, lifecycle
observability, audit records, and a React operations dashboard.

Instead of allowing an AI agent to call tools without supervision, AgentGrid
places every execution behind an explicit control path:

```text
Agent Request
      ↓
Input Validation
      ↓
Policy Evaluation
      ↓
Allow / Deny / Require Approval
      ↓
Persistent MCP Session
      ↓
Tool Execution
      ↓
Result + Audit Record + Operational Metrics
```

AgentGrid is designed for:

- MCP governance demonstrations
- secure tool-execution experiments
- AI-agent control-plane portfolios
- policy and approval workflow prototypes
- Rust concurrency and process-management studies
- system-design presentations
- software engineering interviews

---

## 🚀 Core Features

| Feature | Description |
| --- | --- |
| 🔌 **MCP Server Registry** | Registers and manages local stdio MCP servers |
| 🧭 **Tool Discovery** | Discovers MCP tools and synchronizes their schemas |
| ✅ **Schema Validation** | Rejects invalid tool input before process dispatch |
| 🛡️ **Default-Deny Policies** | Blocks execution when no policy explicitly permits it |
| ⚖️ **Policy Decisions** | Supports `allow`, `deny`, and `require_approval` outcomes |
| 👤 **Human Approval Flow** | Records approval requirements and explicit decisions |
| ⚙️ **Execution Lifecycle** | Preserves pending, running, succeeded, and failed states |
| 🔁 **Persistent MCP Sessions** | Reuses one synchronized process session per server |
| ♻️ **Safe Session Restart** | Invalidates stale sessions after relevant server changes |
| 📈 **Session Observability** | Exposes starts, reuses, invalidations, crashes, and timeouts |
| 🧾 **Audit Events** | Stores execution and decision activity for later inspection |
| 🔐 **Secret References** | Injects explicitly referenced environment secrets at runtime |
| 🗄️ **PostgreSQL Persistence** | Stores control-plane state, tools, policies, and executions |
| 🖥️ **Operations Dashboard** | Visualizes servers, policies, executions, and live sessions |
| 🧪 **Deterministic Testing** | Includes unit, database-integration, and MCP E2E coverage |
| 🔄 **Continuous Integration** | Verifies frontend, Rust, PostgreSQL, and MCP paths on GitHub |

---

## 🧩 System Architecture

```mermaid
flowchart LR
    USER[Developer / Operator]
    UI[React Operations Dashboard]
    API[Rust Axum Control Plane]
    POLICY[Deterministic Policy Engine]
    DB[(PostgreSQL)]
    SESSIONS[Persistent MCP Session Manager]
    MCP[Local stdio MCP Servers]

    USER --> UI
    UI -->|HTTP /api/v1| API
    API --> POLICY
    API --> DB
    API --> SESSIONS
    SESSIONS -->|JSON-RPC over stdio| MCP

    POLICY -->|allow / deny / approval| API
    MCP -->|tool result or controlled failure| SESSIONS
    SESSIONS --> API
    API --> DB
    API --> UI
```

### Architectural boundaries

- The **frontend** presents control-plane state and operational actions.
- The **API** validates requests and coordinates policies, persistence, and MCP.
- The **policy engine** resolves the effective execution decision.
- **PostgreSQL** stores durable control-plane and audit records.
- The **session manager** owns live MCP child processes in memory.
- MCP servers communicate through **JSON-RPC over stdio**.

Resolved secret values and live process handles are not stored in the database.

---

## 🤖 Governed Execution Workflow

### 1. Execution request

A caller selects a registered MCP server, one discovered tool, a requester, and
structured JSON input.

### 2. Server and tool validation

AgentGrid confirms that the server and tool exist, remain enabled, and belong
to the expected control-plane records.

### 3. Policy evaluation

The policy engine evaluates enabled rules using deterministic scope, priority,
and identifier ordering.

### 4. Decision enforcement

The execution receives one of three outcomes:

| Decision | Behavior |
| --- | --- |
| `allow` | Continues to schema validation and MCP dispatch |
| `deny` | Stops before tool execution |
| `require_approval` | Waits for an explicit approval or rejection |

When no policy matches, AgentGrid applies **default deny**.

### 5. Input-schema validation

Tool arguments are validated against the JSON Schema discovered from the MCP
server. Invalid data is rejected before process dispatch.

### 6. Persistent session acquisition

AgentGrid starts a new MCP process when the server has no active session.
Healthy later operations reuse the existing process.

### 7. Tool dispatch

The control plane sends a JSON-RPC MCP tool call through stdio and waits for a
result, controlled tool error, timeout, crash, or transport failure.

### 8. Persistence and observability

AgentGrid records the execution outcome, audit activity, timing, errors, and
safe session counters.

```text
Request
   ↓
Validate server and tool
   ↓
Evaluate policy
   ├── Deny ───────────────→ Failed / blocked record
   ├── Require approval ───→ Approval decision
   └── Allow
          ↓
Validate tool input
          ↓
Start or reuse MCP session
          ↓
Dispatch tool
          ↓
Persist result and audit activity
```

---

## 🔁 Persistent MCP Session Lifecycle

AgentGrid owns one synchronized session slot for each tracked MCP server.

```mermaid
stateDiagram-v2
    [*] --> Untracked
    Untracked --> TrackedIdle: first discovery or dispatch
    TrackedIdle --> Active: start MCP process
    Active --> Active: reuse healthy session
    Active --> Invalidated: relevant server update
    Active --> Invalidated: disable or delete server
    Active --> Failed: crash or timeout
    Invalidated --> Active: next valid operation starts new generation
    Failed --> Active: next valid operation starts new generation
    Active --> [*]: graceful API shutdown
```

Each active session exposes safe metadata:

- server identifier
- current state
- generation number
- start timestamp
- last-activity timestamp
- operation count

Manager-wide counters include:

- starts
- reuses
- invalidations
- crashes
- timeouts

The session-status endpoint intentionally excludes commands, arguments,
working directories, environment values, and resolved secrets.

---

## 🛠️ Technology Stack

### Frontend

| Technology | Purpose |
| --- | --- |
| React | Component-based control-plane interface |
| TypeScript | Static typing and safer UI development |
| Vite | Development server and production bundling |
| Tailwind CSS | Responsive interface styling |
| Motion | Interface and cinematic animation |
| Three.js | Three-dimensional visual experience |
| React Three Fiber | React integration for Three.js |
| Fetch API | Backend communication |
| ESLint | Frontend static analysis |

### Backend

| Technology | Purpose |
| --- | --- |
| Rust | Memory-safe control-plane implementation |
| Axum | HTTP routing and request handling |
| Tokio | Asynchronous runtime and process coordination |
| SQLx | PostgreSQL access and query integration |
| Serde | JSON serialization and deserialization |
| JSON Schema | MCP tool-input validation |
| Tracing | Structured operational logging |
| Cargo | Workspace, build, lint, and test management |

### Database and Infrastructure

| Technology | Purpose |
| --- | --- |
| PostgreSQL | Durable control-plane persistence |
| Docker Compose | Local PostgreSQL development service |
| Git | Version control |
| GitHub | Repository hosting and release management |
| GitHub Actions | Automated frontend, Rust, DB, and MCP verification |
| MCP | Tool discovery and JSON-RPC tool execution |
| stdio | Local MCP process transport |

---

## 📁 Project Structure

```text
Agentgrid/
├── backend/
│   ├── crates/
│   │   ├── agentgrid-api/
│   │   │   └── Axum routes, application state, approvals, and dispatch
│   │   ├── agentgrid-core/
│   │   │   └── Shared domain types and execution-state rules
│   │   ├── agentgrid-db/
│   │   │   └── PostgreSQL models, migrations, and repositories
│   │   ├── agentgrid-mcp/
│   │   │   └── MCP transport, sessions, secrets, and demo server
│   │   └── agentgrid-policy/
│   │       └── Deterministic policy evaluation
│   ├── migrations/
│   │   └── PostgreSQL schema migrations
│   └── Cargo.toml
│
├── frontend/
│   ├── src/
│   │   ├── components/
│   │   │   └── Dashboard, forms, and session observability
│   │   ├── lib/
│   │   │   └── Centralized AgentGrid API client
│   │   └── App.tsx
│   ├── package.json
│   └── vite.config.ts
│
├── docs/
│   ├── architecture/
│   │   └── Architecture and execution flows
│   ├── decisions/
│   │   └── Architecture decision records
│   ├── demo/
│   │   └── Deterministic MCP demonstration
│   ├── security.md
│   └── setup.md
│
├── infra/
│   ├── docker/
│   └── postgres/
│       ├── compose.yml
│       └── .env.example
│
├── scripts/
│   ├── run-db-integration-tests.sh
│   └── run-mcp-e2e-tests.sh
│
├── .github/workflows/
│   └── ci.yml
├── package.json
└── README.md
```

---

## ⚙️ Installation Guide

### Prerequisites

Install:

- Git
- Node.js 24 or newer
- npm
- stable Rust
- the `rustfmt` and `clippy` Rust components
- Docker Desktop with Docker Compose

### 1. Clone the repository

```bash
git clone https://github.com/Eman0989/AgentGrid.git
cd AgentGrid
```

Because the repository is currently private, the GitHub account cloning it
must have access.

### 2. Install frontend dependencies

```bash
npm run frontend:install
```

### 3. Configure PostgreSQL

Create the ignored local infrastructure file:

```bash
cp infra/postgres/.env.example infra/postgres/.env
```

Set a secure local password:

```dotenv
POSTGRES_DB=agentgrid
POSTGRES_USER=agentgrid
POSTGRES_PASSWORD=<secure-local-password>
POSTGRES_PORT=5432
```

Create the ignored root backend environment file:

```bash
cp .env.example .env
```

Use the same local password:

```dotenv
DATABASE_URL=postgres://agentgrid:<secure-local-password>@127.0.0.1:5432/agentgrid
```

Real `.env` files must never be committed.

### 4. Start PostgreSQL

```bash
docker compose \
  --env-file infra/postgres/.env \
  -f infra/postgres/compose.yml \
  up -d
```

Verify readiness:

```bash
docker exec agentgrid-postgres \
  pg_isready -U agentgrid -d agentgrid
```

Expected output includes:

```text
accepting connections
```

### 5. Build the deterministic demo MCP server

```bash
npm run demo:build
npm run demo:path
```

The second command prints the absolute executable path used when registering
the demo server.

### 6. Start the Rust control plane

```bash
npm run backend:run
```

The API runs at:

```text
http://127.0.0.1:8080
```

Check status:

```bash
curl http://127.0.0.1:8080/api/v1/status
```

### 7. Start the React frontend

Open another terminal:

```bash
npm run dev
```

The frontend normally runs at:

```text
http://localhost:5173
```

Detailed instructions are available in [`docs/setup.md`](docs/setup.md).

---

## 🔐 Environment Configuration

### Root backend environment

```text
.env
```

Example:

```dotenv
DATABASE_URL=postgres://agentgrid:<secure-local-password>@127.0.0.1:5432/agentgrid
```

### PostgreSQL Compose environment

```text
infra/postgres/.env
```

Example:

```dotenv
POSTGRES_DB=agentgrid
POSTGRES_USER=agentgrid
POSTGRES_PASSWORD=<secure-local-password>
POSTGRES_PORT=5432
```

### MCP secret references

A registered MCP server may reference selected environment-variable names:

```json
{
  "secret_refs": ["MCP_API_KEY"]
}
```

AgentGrid stores the name `MCP_API_KEY`, not its resolved value. The value is
read from the backend process environment only when the MCP child process is
started.

---

## ▶️ How to Use AgentGrid

1. Start PostgreSQL.
2. Build the deterministic demo MCP server.
3. Start the Rust backend.
4. Start the React frontend.
5. Open **MCP Servers**.
6. Register `AgentGrid Demo MCP`.
7. Use the absolute command printed by `npm run demo:path`.
8. Click **Discover tools**.
9. Open **Policies**.
10. Create an enabled server-scoped `allow` policy.
11. Open **Executions**.
12. Select `echo`, `add_numbers`, or `return_error`.
13. Create and dispatch an execution.
14. Inspect the persisted status and audit activity.
15. Open **Operations**.
16. Refresh the session view and observe starts, reuses, and operation counts.

The complete walkthrough is available in
[`docs/demo/README.md`](docs/demo/README.md).

---

## 📊 Operational Output

The Operations dashboard displays safe session information.

| Metric | Meaning |
| --- | --- |
| Tracked Slots | MCP server session slots known to the manager |
| Active Sessions | Currently running MCP server processes |
| Starts | New persistent MCP processes created |
| Reuses | Operations executed through an existing session |
| Invalidations | Sessions stopped because server state changed |
| Crashes | Child-process failures detected by the manager |
| Timeouts | Operations that exceeded their configured limit |
| Generation | Current restart generation for one server |
| Operation Count | Discovery and dispatch operations handled by a session |
| Started At | Time the active generation began |
| Last Activity | Most recent operation time |

Read the same snapshot directly:

```bash
curl --fail --silent --show-error \
  http://127.0.0.1:8080/api/v1/mcp-sessions/status |
python3 -m json.tool
```

---

## 📸 Visual Proof

### Operations dashboard

The AgentGrid operations dashboard exposes the current control-plane state,
including registered MCP servers, execution history, policy activity, and
persistent MCP session observability.

<p align="center">
  <img
    src="./docs/assets/dashboard-overview.png"
    alt="AgentGrid operations and MCP observability dashboard"
    width="100%"
  />
</p>

---

## 🔌 Main API Endpoints

### Status

| Method | Endpoint | Purpose |
| --- | --- | --- |
| GET | `/health` | Basic service health |
| GET | `/api/v1/status` | API and database status |
| GET | `/api/v1/mcp-sessions/status` | Safe persistent-session snapshot |

### MCP servers and tools

| Method | Endpoint | Purpose |
| --- | --- | --- |
| GET | `/api/v1/mcp-servers` | List registered MCP servers |
| POST | `/api/v1/mcp-servers` | Register an MCP server |
| GET | `/api/v1/mcp-servers/{server_id}` | Read one MCP server |
| PATCH | `/api/v1/mcp-servers/{server_id}` | Update an MCP server |
| DELETE | `/api/v1/mcp-servers/{server_id}` | Delete an MCP server |
| GET | `/api/v1/mcp-servers/{server_id}/tools` | List synchronized tools |
| POST | `/api/v1/mcp-servers/{server_id}/discover-tools` | Discover and synchronize tools |

### Policies

| Method | Endpoint | Purpose |
| --- | --- | --- |
| GET | `/api/v1/policies` | List policies |
| POST | `/api/v1/policies` | Create a policy |
| GET | `/api/v1/policies/{policy_id}` | Read one policy |
| PATCH | `/api/v1/policies/{policy_id}` | Update a policy |
| DELETE | `/api/v1/policies/{policy_id}` | Delete a policy |

### Executions and approvals

| Method | Endpoint | Purpose |
| --- | --- | --- |
| GET | `/api/v1/executions` | List executions |
| POST | `/api/v1/executions` | Create an execution |
| GET | `/api/v1/executions/{execution_id}` | Read one execution |
| POST | `/api/v1/executions/{execution_id}/dispatch` | Govern and dispatch a tool |
| GET | `/api/v1/executions/{execution_id}/approval` | Read approval state |
| POST | `/api/v1/executions/{execution_id}/approval/decision` | Approve or reject |
| GET | `/api/v1/executions/{execution_id}/audit-events` | Read execution audit events |

---

## 🗄️ Database Management

PostgreSQL stores:

- MCP server records
- safe server configuration
- secret-reference names
- discovered tool schemas
- policies
- executions
- approval records
- audit events

The backend applies pending migrations during startup.

Stop PostgreSQL while preserving data:

```bash
docker compose \
  --env-file infra/postgres/.env \
  -f infra/postgres/compose.yml \
  down
```

Delete the local database volume only for an intentional reset:

```bash
docker compose \
  --env-file infra/postgres/.env \
  -f infra/postgres/compose.yml \
  down --volumes
```

---

## 🧪 Automated Testing

### Repository verification

```bash
npm run verify
```

This runs:

```text
Frontend TypeScript + Vite production build
             ↓
Rust formatting check
             ↓
Clippy with warnings denied
             ↓
Rust workspace tests
```

Current verified unit-test totals:

| Test group | Passing |
| --- | ---: |
| API unit tests | 16 |
| Core unit tests | 2 |
| Database unit tests | 8 |
| MCP unit tests | 17 |
| Policy unit tests | 7 |
| **Total** | **50** |

### PostgreSQL integration tests

```bash
npm run test:integration
```

Current result:

```text
4 database integration tests passing
```

### MCP end-to-end tests

```bash
npm run test:mcp:e2e
```

Current result:

```text
18 MCP end-to-end tests passing
```

The E2E suite covers:

- successful real stdio MCP dispatch
- schema rejection before execution creation
- allow, deny, approval, and rejection paths
- persistent process reuse
- invalidation and generation restart
- concurrent dispatch integrity
- process startup and initialization failures
- initialization timeout
- malformed protocol responses
- tool-level errors
- crash recovery
- secret-reference injection without value leakage
- repeated-dispatch audit integrity

### Continuous integration

GitHub Actions runs:

- frontend dependency installation
- production frontend build
- Rust formatting
- Clippy with `-D warnings`
- Rust workspace tests
- PostgreSQL repository integration tests
- MCP end-to-end tests

---

## 🔒 Security

AgentGrid includes the following implemented controls:

- default-deny policy evaluation
- explicit allow, deny, and approval outcomes
- JSON Schema validation before MCP dispatch
- validated portable secret-reference names
- duplicate secret-reference rejection
- runtime secret resolution
- no persistence of resolved secret values
- restricted MCP child-process environment construction
- session invalidation after relevant configuration changes
- controlled crash, timeout, and transport failures
- safe observability snapshots
- graceful child-process shutdown
- ignored local credential files
- audit records for execution activity

AgentGrid v0.2.0 is a trusted local developer system. It does not yet include:

- authentication
- role-based access control
- tenant isolation
- external secret-vault integration
- TLS termination
- child-process sandboxing
- distributed workers
- rate limiting
- production deployment automation

Read the complete security boundary in
[`docs/security.md`](docs/security.md).

---

## 📌 Project Highlights

- ✅ Rust and Axum control-plane architecture
- ✅ React and TypeScript operations dashboard
- ✅ PostgreSQL-backed MCP registry and execution history
- ✅ Deterministic default-deny policy engine
- ✅ Human approval and rejection workflow
- ✅ JSON Schema validation before dispatch
- ✅ Persistent per-server MCP sessions
- ✅ Safe session invalidation and restart generations
- ✅ Concurrency protection for shared sessions and executions
- ✅ Runtime secret references without value persistence
- ✅ Session lifecycle counters and dashboard observability
- ✅ Controlled tool, transport, process, and timeout failures
- ✅ 50 passing unit tests
- ✅ 4 passing PostgreSQL integration tests
- ✅ 18 passing MCP end-to-end tests
- ✅ GitHub Actions continuous integration
- ✅ Complete setup, architecture, security, and demo documentation
- ✅ Versioned GitHub releases with annotated Git tags

---

## 🎥 Recommended Demonstration Flow

1. Open the AgentGrid cinematic introduction.
2. Enter the operations dashboard.
3. Show API and PostgreSQL health.
4. Register the deterministic demo MCP server.
5. Discover `echo`, `add_numbers`, and `return_error`.
6. Create a server-scoped allow policy.
7. Dispatch `add_numbers` with valid input.
8. Show the successful execution record.
9. Try schema-invalid input and show pre-dispatch rejection.
10. Dispatch `return_error` and show controlled failure.
11. Create a deny or approval policy.
12. Show the governed decision path.
13. Open **Operations**.
14. Dispatch two calls and demonstrate one start plus one reuse.
15. Update the server and show a new session generation.
16. Run the automated test suites.
17. Show the GitHub Actions result and `v0.2.0` release.

---

## 🎓 Learning and Engineering Value

AgentGrid demonstrates practical knowledge of:

- Rust workspace architecture
- asynchronous process coordination
- JSON-RPC and MCP integration
- persistent child-process lifecycle management
- deterministic policy engines
- approval workflows
- concurrency control
- execution state machines
- JSON Schema validation
- PostgreSQL persistence
- secret-handling boundaries
- operational observability
- React dashboard integration
- automated integration and E2E testing
- release engineering
- technical documentation

---

## 👩‍💻 Author

**Emaan Javaid**

Developer and project creator of AgentGrid.

GitHub:

[`Eman0989`](https://github.com/Eman0989)

---

## 🌐 Local Application

Frontend:

```text
http://localhost:5173
```

Backend status:

```text
http://127.0.0.1:8080/api/v1/status
```

MCP session status:

```text
http://127.0.0.1:8080/api/v1/mcp-sessions/status
```

---

## 🌐 Repository

[`github.com/Eman0989/AgentGrid`](https://github.com/Eman0989/AgentGrid)

The repository is currently private.

---

## 🏁 Conclusion

AgentGrid demonstrates how a modern AI-agent tool control plane can combine
policy enforcement, approval workflows, schema validation, durable execution
records, secure secret references, persistent MCP sessions, operational
observability, and deterministic testing.

The project turns MCP tool execution into a visible and governable lifecycle
rather than an uncontrolled background action.

AgentGrid is designed as both a technical portfolio project and a practical
demonstration of Rust-based AI infrastructure engineering.

---

<div align="center">

# 🛡️ AgentGrid

**Govern. Validate. Approve. Execute. Observe. Audit.**

Rust · React · TypeScript · PostgreSQL · MCP

Built by **Emaan Javaid**

</div>

## 📖 Technical Case Study

A detailed engineering case study explains AgentGrid's problem definition,
Rust workspace architecture, governed execution lifecycle, policy engine,
persistent MCP sessions, secret boundary, PostgreSQL transactions, testing
strategy, deployment model, trade-offs, and results.

Read the
[AgentGrid Technical Case Study](docs/case-study/README.md).

## Docker Compose

Run the complete AgentGrid stack with one command:

```bash
docker compose up --build
```

Run it in the background and wait for all services to become healthy:

```bash
docker compose up --build --detach --wait
```

Open `http://localhost:3000`.

The stack includes PostgreSQL, the Rust API, the bundled demo MCP server, and the production React frontend served by Nginx.

See [`infra/docker/README.md`](infra/docker/README.md) for configuration, health checks, logs, and reset instructions.
