# AgentGrid Frontend

The AgentGrid frontend is a React and TypeScript operations interface built
with Vite, Tailwind CSS, Motion, Three.js, and React Three Fiber.

It contains two distinct experiences:

1. a cinematic control-plane introduction
2. the operational dashboard

Backend and dashboard work should not modify the cinematic sequence unless the
change is explicitly about that experience.

## Dashboard sections

The dashboard currently includes:

- **Overview** — API, database, server, tool, policy, and execution summaries
- **Operations** — persistent MCP session health and lifecycle counters
- **Executions** — governed execution creation, dispatch, and status
- **Policies** — policy administration and approval handling
- **MCP Servers** — server configuration and tool discovery
- additional registry and audit-oriented views

## API integration

The centralized API client is:

```text
src/lib/agentgridApi.ts
```

In development, Vite proxies `/api` requests to:

```text
http://127.0.0.1:8080
```

The dashboard snapshot loads:

- API and database status
- MCP session status
- registered MCP servers
- discovered tools
- policies
- recent executions

## Development

Install dependencies from the repository root:

```bash
npm run frontend:install
```

Start Vite:

```bash
npm run dev
```

Create a production build:

```bash
npm run build
```

Preview the production build:

```bash
npm run preview
```

The local development URL is normally:

```text
http://localhost:5173
```

## Direct frontend commands

From `frontend/`:

```bash
npm run dev
npm run build
npm run lint
npm run preview
```

## Linting note

The repository's full ESLint configuration includes strict React hook rules.
When changing operational code, do not silence or broadly reformat unrelated
cinematic code. Validate new or modified isolated files directly and preserve
existing behavior.

## Operational component

Persistent MCP session observability is rendered by:

```text
src/components/McpSessionObservability.tsx
```

The component displays safe operational fields only. It must not display MCP
configuration values, process environments, command arguments, or resolved
secrets.

## Build output

Vite writes production assets to:

```text
frontend/dist/
```

The generated directory is ignored by Git.
