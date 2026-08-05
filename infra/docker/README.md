# AgentGrid Docker Stack

AgentGrid runs locally as a complete Docker Compose stack with PostgreSQL, the Rust API, the bundled demo MCP server, and the React frontend served by Nginx.

## Requirements

- Docker Desktop
- Docker Compose

## Start

From the repository root:

```bash
docker compose up --build
```

Run in the background and wait for healthy services:

```bash
docker compose up --build --detach --wait
```

Open AgentGrid at `http://localhost:3000`.

## Services

| Service | Container | Address |
| --- | --- | --- |
| Frontend | `agentgrid-frontend` | `http://localhost:3000` |
| API | `agentgrid-api` | `http://localhost:8080` |
| PostgreSQL | `agentgrid-postgres` | `127.0.0.1:5432` |

The frontend proxies `/api/` requests to the Rust API over the internal Docker network.

## Configuration

Copy the example environment file before changing credentials or ports:

```bash
cp .env.example .env
```

The `.env` file is ignored by Git. Do not commit it.

## Health checks

```bash
docker compose ps
curl http://localhost:3000/health
curl http://localhost:3000/api/v1/status
curl http://localhost:8080/api/v1/status
```

## Logs

```bash
docker compose logs --tail=100
docker compose logs --follow
```

Press `Control + C` to exit log-following mode. This does not stop the containers.

## Stop

Preserve PostgreSQL data:

```bash
docker compose down
```

Delete containers and the database volume:

```bash
docker compose down --volumes
```

The second command permanently deletes the local database.

## Database migrations

The Rust API automatically applies embedded SQLx migrations when it starts.
