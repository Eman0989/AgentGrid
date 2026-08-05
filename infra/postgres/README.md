# PostgreSQL

AgentGrid persists control-plane state in PostgreSQL.

## Local configuration

Create the ignored environment file:

```bash
cp infra/postgres/.env.example infra/postgres/.env
```

Configure:

```dotenv
POSTGRES_DB=agentgrid
POSTGRES_USER=agentgrid
POSTGRES_PASSWORD=<secure-local-password>
POSTGRES_PORT=5432
```

Use the same password in the root `.env` file:

```dotenv
DATABASE_URL=postgres://agentgrid:<secure-local-password>@127.0.0.1:5432/agentgrid
```

Neither local `.env` file should be committed.

## Start

```bash
docker compose \
  --env-file infra/postgres/.env \
  -f infra/postgres/compose.yml \
  up -d
```

The Compose service:

- uses PostgreSQL 18.4
- exposes the configured local port, defaulting to `5432`
- stores data in the named `agentgrid_postgres_data` volume
- includes a `pg_isready` health check
- restarts unless explicitly stopped

## Check status

```bash
docker ps --filter name=agentgrid-postgres
```

```bash
docker exec agentgrid-postgres \
  pg_isready -U agentgrid -d agentgrid
```

## Stop

Preserve the named volume:

```bash
docker compose \
  --env-file infra/postgres/.env \
  -f infra/postgres/compose.yml \
  down
```

Remove the named volume only for an intentional reset:

```bash
docker compose \
  --env-file infra/postgres/.env \
  -f infra/postgres/compose.yml \
  down --volumes
```

## Integration tests

The local integration scripts use the running `agentgrid-postgres` container
as an administrator connection. Each script creates a temporary role and
database, exports an isolated `DATABASE_URL`, runs its test suite, and removes
the temporary resources on exit.

Run:

```bash
npm run test:integration
npm run test:mcp:e2e
```

## CI

GitHub Actions starts a separate PostgreSQL 18.4 service with test-only
credentials. CI does not use the developer's local `.env` files.
