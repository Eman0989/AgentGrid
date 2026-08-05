# AgentGrid

AgentGrid is a developer-focused control plane for governing tools exposed by
Model Context Protocol servers.

It combines a Rust control plane, PostgreSQL persistence, policy evaluation,
approval workflows, persistent MCP sessions, lifecycle observability, and a
React operations dashboard.

## What AgentGrid v1 provides

- MCP server registration and configuration
- Tool discovery and JSON Schema validation
- Allow, deny, and human-approval policies
- Auditable execution lifecycle records
- Persistent per-server MCP processes
- Session restart and invalidation behavior
- Safe runtime counters and session snapshots
- PostgreSQL-backed control-plane state
- A React dashboard for servers, policies, executions, and operations
- Deterministic local database and MCP end-to-end tests

## System overview

```text
React dashboard
      |
      | HTTP /api/v1
      v
Rust API control plane
      |
      +---- policy evaluation
      +---- approval workflow
      +---- execution lifecycle
      +---- MCP session manager
      +---- audit events
      |
      v
PostgreSQL

MCP session manager
      |
      v
Local stdio MCP server processes
```

The Rust workspace is divided into five crates:

| Crate | Responsibility |
| --- | --- |
| `agentgrid-api` | Axum HTTP API, request validation, execution orchestration, and graceful shutdown |
| `agentgrid-core` | Shared domain types and execution-state rules |
| `agentgrid-db` | PostgreSQL models, migrations, and repositories |
| `agentgrid-policy` | Deterministic policy matching and default-deny evaluation |
| `agentgrid-mcp` | MCP configuration, secrets, stdio transport, persistent sessions, and the deterministic demo server |

See [Architecture](docs/architecture/README.md) for the complete flow.

## Repository layout

```text
Agentgrid/
├── frontend/             React, TypeScript, Vite, Tailwind, and Three.js
├── backend/              Rust workspace and database migrations
├── docs/                 Architecture, setup, security, demo, and decisions
├── infra/                Local PostgreSQL infrastructure
├── scripts/              Isolated integration-test runners
├── .github/workflows/    Continuous integration
├── package.json          Repository-level development commands
└── README.md
```

## Prerequisites

Install:

- Node.js 24 or newer
- npm
- Stable Rust with `rustfmt` and `clippy`
- Docker Desktop with Docker Compose
- Git

## Quick start

### 1. Install frontend dependencies

```bash
npm run frontend:install
```

### 2. Create local environment files

```bash
cp infra/postgres/.env.example infra/postgres/.env
cp .env.example .env
```

Replace the placeholder database password in both files with the same secure
local value. Never commit either generated `.env` file.

### 3. Start PostgreSQL

```bash
docker compose \
  --env-file infra/postgres/.env \
  -f infra/postgres/compose.yml \
  up -d
```

Check its health:

```bash
docker ps --filter name=agentgrid-postgres
```

### 4. Start the backend

```bash
npm run backend:run
```

The API listens on `http://127.0.0.1:8080`.

Verify it:

```bash
curl http://127.0.0.1:8080/api/v1/status
```

### 5. Start the frontend

In another terminal:

```bash
npm run dev
```

Open `http://localhost:5173`.

For complete setup and troubleshooting instructions, see
[Local setup](docs/setup.md).

## Deterministic MCP demo

AgentGrid includes a local MCP server with these tools:

- `echo`
- `add_numbers`
- `return_error`
- an environment-presence check used by security tests

Build it:

```bash
npm run demo:build
npm run demo:path
```

Follow the [deterministic demo walkthrough](docs/demo/README.md) to register the
server, discover its tools, create a policy, dispatch executions, and inspect
session reuse.

## Operations dashboard

The **Operations** section reads the safe session-status endpoint:

```text
GET /api/v1/mcp-sessions/status
```

It displays:

- tracked and active session totals
- process starts and reuses
- invalidations, crashes, and timeouts
- session generation
- operation count
- start and last-activity timestamps

Configuration values, environment values, command arguments, and secret values
are intentionally excluded from the snapshot.

## Verification

Run the standard repository checks:

```bash
npm run verify
```

Run database repository tests using a temporary PostgreSQL role and database:

```bash
npm run test:integration
```

Run the complete MCP HTTP-to-process end-to-end suite:

```bash
npm run test:mcp:e2e
```

The temporary test roles and databases are removed automatically.

## Security model

AgentGrid v1 uses:

- default-deny policy evaluation
- explicit allow, deny, and approval effects
- validated secret-reference names
- runtime secret injection from the AgentGrid process environment
- no persistence or API exposure of resolved secret values
- MCP session invalidation when relevant server configuration changes
- graceful MCP process shutdown

Read [Security](docs/security.md) before running AgentGrid outside a local
development environment.

## Documentation

- [Documentation index](docs/README.md)
- [Local setup](docs/setup.md)
- [Architecture](docs/architecture/README.md)
- [Security](docs/security.md)
- [Deterministic MCP demo](docs/demo/README.md)
- [Architecture decisions](docs/decisions/0001-monorepo-layout.md)

## v1 boundaries

AgentGrid v1 is a local, single-control-plane developer system. It does not yet
provide:

- user authentication or role-based access control
- organization or tenant isolation
- hosted secret-vault integration
- TLS termination
- distributed MCP workers
- high-availability API or database deployment
- production deployment automation

Those capabilities belong to a future production platform and are not implied
by the v1 implementation.
