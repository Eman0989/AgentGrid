# Local Setup

This guide starts the complete AgentGrid v1 stack on a local development
machine.

## Prerequisites

Install:

- Git
- Node.js 24 or newer
- npm
- stable Rust
- the `rustfmt` and `clippy` Rust components
- Docker Desktop

Verify the toolchain:

```bash
node --version
npm --version
rustc --version
cargo --version
docker --version
docker compose version
```

## 1. Clone and enter the repository

```bash
git clone <your-agentgrid-repository>
cd Agentgrid
```

## 2. Install frontend dependencies

```bash
npm run frontend:install
```

This uses the committed frontend lockfile through `npm ci`.

## 3. Configure PostgreSQL

Create the ignored infrastructure environment file:

```bash
cp infra/postgres/.env.example infra/postgres/.env
```

Set:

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

Set `DATABASE_URL` using the same password:

```dotenv
DATABASE_URL=postgres://agentgrid:<secure-local-password>@127.0.0.1:5432/agentgrid
```

Do not commit either `.env` file. Git tracks only the corresponding
`.env.example` templates.

## 4. Start PostgreSQL

```bash
docker compose \
  --env-file infra/postgres/.env \
  -f infra/postgres/compose.yml \
  up -d
```

Check the container:

```bash
docker ps --filter name=agentgrid-postgres
```

Check PostgreSQL readiness directly:

```bash
docker exec agentgrid-postgres \
  pg_isready -U agentgrid -d agentgrid
```

Expected output includes `accepting connections`.

## 5. Build the deterministic MCP server

```bash
npm run demo:build
npm run demo:path
```

The second command prints the absolute executable path used when registering
the demo MCP server.

## 6. Start the backend

```bash
npm run backend:run
```

On successful startup, the backend:

1. reads `DATABASE_URL`
2. connects to PostgreSQL
3. applies pending migrations
4. starts the HTTP server on `127.0.0.1:8080`

Verify control-plane health:

```bash
curl --fail --silent --show-error \
  http://127.0.0.1:8080/api/v1/status |
python3 -m json.tool
```

Expected fields include:

```json
{
  "status": "operational",
  "service": "agentgrid-api",
  "api_version": "v1",
  "accepting_requests": true,
  "database": "connected"
}
```

Verify MCP session observability:

```bash
curl --fail --silent --show-error \
  http://127.0.0.1:8080/api/v1/mcp-sessions/status |
python3 -m json.tool
```

A fresh process starts with no tracked sessions and zero counters.

## 7. Start the frontend

In another terminal:

```bash
npm run dev
```

Open:

```text
http://localhost:5173
```

The Vite development server proxies `/api` requests to the backend on port
`8080`.

## 8. Stop the stack

Stop the frontend and backend with `Ctrl+C`.

Stop PostgreSQL without deleting its data:

```bash
docker compose \
  --env-file infra/postgres/.env \
  -f infra/postgres/compose.yml \
  stop
```

Stop and remove the container while preserving the named volume:

```bash
docker compose \
  --env-file infra/postgres/.env \
  -f infra/postgres/compose.yml \
  down
```

Remove the local PostgreSQL volume only when a complete database reset is
intended:

```bash
docker compose \
  --env-file infra/postgres/.env \
  -f infra/postgres/compose.yml \
  down --volumes
```

## Verification commands

Frontend production build plus Rust formatting, Clippy, and unit tests:

```bash
npm run verify
```

Database integration tests:

```bash
npm run test:integration
```

MCP end-to-end tests:

```bash
npm run test:mcp:e2e
```

Both integration commands create isolated temporary PostgreSQL roles and
databases and clean them up after completion.

## Troubleshooting

### Port 8080 is already in use

Inspect the listener:

```bash
lsof -nP -iTCP:8080 -sTCP:LISTEN
```

Stop only the confirmed stale AgentGrid process, then restart the backend.

### Docker Desktop is not running

On macOS:

```bash
open -a Docker
```

Wait until this succeeds:

```bash
docker info
```

### PostgreSQL container already exists but is stopped

```bash
docker start agentgrid-postgres
```

### Backend cannot connect to PostgreSQL

Confirm:

- the container is running
- PostgreSQL reports readiness
- the password in `.env` matches `infra/postgres/.env`
- port `5432` is not occupied by another PostgreSQL installation
- `DATABASE_URL` points to `127.0.0.1`
