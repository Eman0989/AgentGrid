# Docker

AgentGrid v1 uses Docker Compose for its local PostgreSQL dependency.

The application frontend, Rust API, and MCP child processes run directly on
the host during development.

Compose file:

```text
infra/postgres/compose.yml
```

Start the database from the repository root:

```bash
docker compose \
  --env-file infra/postgres/.env \
  -f infra/postgres/compose.yml \
  up -d
```

No frontend or backend Docker image is included in v1.
