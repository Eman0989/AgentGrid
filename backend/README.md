# AgentGrid Backend

The AgentGrid backend is a Rust workspace containing the control-plane API and its internal domain modules.

## Workspace crates

- `agentgrid-api` — HTTP API and application entry point
- `agentgrid-core` — shared domain types and execution states
- `agentgrid-db` — PostgreSQL persistence
- `agentgrid-mcp` — MCP connections, discovery and execution
- `agentgrid-policy` — allow, deny and approval-required decisions

## Commands

Run the current API executable:

    npm run backend:run

Check the workspace:

    npm run backend:check

Run tests:

    npm run backend:test

Check formatting:

    npm run backend:fmt

Run Clippy:

    npm run backend:clippy

The Axum server and `/health` endpoint will be introduced in the next milestone.
