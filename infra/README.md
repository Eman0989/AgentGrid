# AgentGrid Infrastructure

AgentGrid v1 includes local PostgreSQL infrastructure for development and
integration testing.

## Layout

```text
infra/
├── docker/
│   └── README.md
└── postgres/
    ├── .env.example
    ├── compose.yml
    └── README.md
```

The frontend and backend currently run directly on the development machine.
Only PostgreSQL is defined in Docker Compose.

## Start PostgreSQL

Create the ignored environment file:

```bash
cp infra/postgres/.env.example infra/postgres/.env
```

Start the service:

```bash
docker compose \
  --env-file infra/postgres/.env \
  -f infra/postgres/compose.yml \
  up -d
```

The complete database guide is in
[`postgres/README.md`](postgres/README.md).

## Production boundary

The infrastructure directory does not provide production deployment,
orchestration, TLS, high availability, backups, monitoring, or secret-vault
integration. Those concerns are outside AgentGrid v1.
