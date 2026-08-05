# AgentGrid Deterministic MCP Demo

This walkthrough proves the complete AgentGrid v1 path:

```text
dashboard -> HTTP API -> policy evaluation -> PostgreSQL
          -> persistent MCP session -> stdio MCP tool -> execution record
```

It also demonstrates schema validation, controlled tool failure, session reuse,
and the Operations dashboard.

## Prerequisites

Complete the [local setup guide](../setup.md), including:

- frontend dependencies installed
- PostgreSQL running
- backend `.env` configured
- Rust toolchain available

## 1. Start PostgreSQL

```bash
docker compose \
  --env-file infra/postgres/.env \
  -f infra/postgres/compose.yml \
  up -d
```

Check readiness:

```bash
docker exec agentgrid-postgres \
  pg_isready -U agentgrid -d agentgrid
```

Expected output includes `accepting connections`.

## 2. Build the demo MCP server

```bash
npm run demo:build
npm run demo:path
```

Copy the absolute executable path printed by `demo:path`.

## 3. Start AgentGrid

Open one terminal:

```bash
npm run backend:run
```

Open another terminal:

```bash
npm run dev
```

Open `http://localhost:5173`.

## 4. Register the demo server

Open **MCP Servers** and register:

| Field | Value |
| --- | --- |
| Name | `AgentGrid Demo MCP` |
| Command | Absolute path printed by `npm run demo:path` |
| Arguments | Leave empty |
| Environment | `{}` |
| Working directory | Repository root |
| Timeout | `30000` |
| Secret references | Leave empty |
| Enabled | Yes |

Save the server and click **Discover tools**.

Expected public demo tools:

- `echo`
- `add_numbers`
- `return_error`

The binary also contains an environment-presence tool used by security tests.

## 5. Create an allow policy

Open **Policies** and create:

| Field | Value |
| --- | --- |
| Name | `Allow AgentGrid Demo MCP` |
| Scope | Server |
| Server | AgentGrid Demo MCP |
| Effect | Allow |
| Priority | `10` |
| Conditions | `{}` |
| Enabled | Yes |

AgentGrid uses lower numeric priority values first. A more specific matching
policy can therefore govern the demo server ahead of unrelated global rules.

## 6. Verify a successful execution

Open **Executions**, select `AgentGrid Demo MCP` and `echo`, then use:

```json
{
  "message": "AgentGrid end-to-end execution succeeded"
}
```

Create the execution and click **Dispatch**.

Expected final status:

```text
Succeeded
```

The output should contain the original message.

## 7. Verify schema validation

Select `add_numbers` and try invalid input:

```json
{
  "left": "not-a-number",
  "right": 5
}
```

AgentGrid should reject it before MCP dispatch because the discovered schema
requires integers.

Then use valid input:

```json
{
  "left": 7,
  "right": 8
}
```

After dispatch, the output should contain a sum of `15`.

## 8. Verify a tool-level failure

Select `return_error` and use:

```json
{
  "message": "Deterministic demonstration failure"
}
```

Create and dispatch the execution.

Expected final status:

```text
Failed
```

The failure remains visible and inspectable in the execution history.

## 9. Verify persistent session reuse

Restart the backend before this check when a clean counter baseline is
important.

Open **Operations** and press **Refresh**. Before any tool call, a fresh backend
normally shows zero active sessions and zero counters.

Dispatch two successful tools against `AgentGrid Demo MCP`, then refresh
**Operations** again.

Expected values for a clean two-call run:

```text
Tracked slots: 1
Active sessions: 1
Session starts: 1
Session reuses: 1
Generation: 1
Operations: 2
```

The exact timestamps and database identifiers vary by environment.

You can inspect the same safe snapshot directly:

```bash
curl --fail --silent --show-error \
  http://127.0.0.1:8080/api/v1/mcp-sessions/status |
python3 -m json.tool
```

The response intentionally excludes command arguments, environment values, and
resolved secrets.

## 10. Verify the repository

Run standard checks:

```bash
npm run verify
```

Run PostgreSQL repository integration tests:

```bash
npm run test:integration
```

Run the complete MCP end-to-end suite:

```bash
npm run test:mcp:e2e
```

## Demo server source

```text
backend/crates/agentgrid-mcp/src/bin/agentgrid-demo-mcp.rs
```
