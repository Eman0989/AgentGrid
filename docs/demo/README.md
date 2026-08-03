# AgentGrid Deterministic MCP Demo

This guide verifies AgentGrid's complete browser workflow with the deterministic MCP server included in the repository.

## Prerequisites

- Docker Desktop
- Node.js and npm
- Rust and Cargo
- Frontend dependencies installed
- PostgreSQL container named `agentgrid-postgres`
- Root `.env` containing the local `DATABASE_URL`

Run all commands from the repository root.

## 1. Start PostgreSQL

```bash
docker start agentgrid-postgres
docker exec agentgrid-postgres pg_isready -U agentgrid -d agentgrid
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

Expected tools:

- `echo`
- `add_numbers`
- `return_error`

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

## 6. Verify success

Open **Executions**, select `AgentGrid Demo MCP` and `echo`, then use:

```json
{
  "message": "AgentGrid end-to-end execution succeeded"
}
```

Create the execution and click **Dispatch**.

Expected final status: `Succeeded`.

## 7. Verify schema validation

Select `add_numbers` and try invalid input:

```json
{
  "left": "not-a-number",
  "right": 5
}
```

AgentGrid should reject it before dispatch.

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

Expected final status: `Failed`. The execution should remain visible and inspectable.

## 9. Verify the repository

```bash
npm run verify
```

The deterministic server source is:

```text
backend/crates/agentgrid-mcp/src/bin/agentgrid-demo-mcp.rs
```
