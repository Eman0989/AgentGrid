# AgentGrid Backend

The AgentGrid backend is a Rust workspace that implements the HTTP control
plane, PostgreSQL persistence, deterministic policy evaluation, MCP transport,
persistent sessions, approvals, audit records, and graceful shutdown.

## Workspace crates

| Crate | Responsibility |
| --- | --- |
| `agentgrid-api` | Axum API, validation, orchestration, approvals, execution dispatch, and status endpoints |
| `agentgrid-core` | Shared domain models and execution-state rules |
| `agentgrid-db` | PostgreSQL migrations, models, and repositories |
| `agentgrid-mcp` | MCP stdio transport, secret references, persistent sessions, and the demo server |
| `agentgrid-policy` | Policy matching, priority handling, approval decisions, and default deny |

## Runtime requirements

The backend requires:

- stable Rust
- PostgreSQL
- a root `.env` file containing `DATABASE_URL`

Create the local environment file from the tracked template:

```bash
cp .env.example .env
```

The local password must match the password configured in
`infra/postgres/.env`.

## Run the API

From the repository root:

```bash
npm run backend:run
```

On startup, AgentGrid connects to PostgreSQL, applies migrations, and listens
on:

```text
http://127.0.0.1:8080
```

Useful status endpoints:

```text
GET /health
GET /api/v1/status
GET /api/v1/mcp-sessions/status
```

## Principal API groups

### MCP servers and tools

```text
GET    /api/v1/mcp-servers
POST   /api/v1/mcp-servers
GET    /api/v1/mcp-servers/{server_id}
PATCH  /api/v1/mcp-servers/{server_id}
DELETE /api/v1/mcp-servers/{server_id}
GET    /api/v1/mcp-servers/{server_id}/tools
POST   /api/v1/mcp-servers/{server_id}/discover-tools
```

### Policies

```text
GET    /api/v1/policies
POST   /api/v1/policies
GET    /api/v1/policies/{policy_id}
PATCH  /api/v1/policies/{policy_id}
DELETE /api/v1/policies/{policy_id}
```

### Executions, approvals, and audit records

```text
GET  /api/v1/executions
POST /api/v1/executions
GET  /api/v1/executions/{execution_id}
POST /api/v1/executions/{execution_id}/dispatch
GET  /api/v1/executions/{execution_id}/approval
POST /api/v1/executions/{execution_id}/approval
POST /api/v1/executions/{execution_id}/approval/decision
GET  /api/v1/executions/{execution_id}/audit-events
```

The API also contains internal lifecycle endpoints used by the execution
implementation and tests. The dashboard normally dispatches through the
governed `dispatch` route.

## MCP process model

MCP servers use local stdio processes in v1.

The session manager:

- creates one synchronized session slot per tracked server
- starts a process lazily
- reuses a healthy process for later discovery and dispatch operations
- increments generations after invalidation and restart
- records starts, reuses, invalidations, crashes, and timeouts
- closes remaining processes during graceful shutdown

Live process handles and resolved secret values are kept in memory rather than
stored in PostgreSQL.

## Commands

From the repository root:

```bash
npm run backend:check
npm run backend:fmt
npm run backend:test
npm run backend:clippy
```

Complete repository verification:

```bash
npm run verify
```

Database repository integration tests:

```bash
npm run test:integration
```

MCP HTTP-to-process end-to-end tests:

```bash
npm run test:mcp:e2e
```

The two integration runners create temporary PostgreSQL roles and databases
and remove them after the test process exits.

## Deterministic demo server

Build the bundled MCP server:

```bash
npm run demo:build
npm run demo:path
```

Source:

```text
backend/crates/agentgrid-mcp/src/bin/agentgrid-demo-mcp.rs
```

The complete walkthrough is in
[`docs/demo/README.md`](../docs/demo/README.md).

## Security boundary

Read [`docs/security.md`](../docs/security.md) before changing secret handling,
environment construction, logging, session snapshots, or policy behavior.
