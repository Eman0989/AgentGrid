#!/usr/bin/env bash
set -euo pipefail

CONTAINER="${AGENTGRID_POSTGRES_CONTAINER:-agentgrid-postgres}"
ADMIN_USER="${AGENTGRID_POSTGRES_ADMIN_USER:-agentgrid}"
HOST="${AGENTGRID_TEST_DB_HOST:-127.0.0.1}"
PORT="${AGENTGRID_TEST_DB_PORT:-5432}"

if ! docker info >/dev/null 2>&1; then
  echo "Docker Desktop is not running."
  exit 1
fi

if ! docker inspect "$CONTAINER" >/dev/null 2>&1; then
  echo "PostgreSQL container '$CONTAINER' does not exist."
  exit 1
fi

if [ "$(docker inspect -f '{{.State.Running}}' "$CONTAINER")" != "true" ]; then
  echo "Starting PostgreSQL container '$CONTAINER'..."
  docker start "$CONTAINER" >/dev/null
fi

echo "Waiting for PostgreSQL..."
ready=false

for _ in $(seq 1 30); do
  if docker exec "$CONTAINER" \
    pg_isready -U "$ADMIN_USER" -d postgres \
    >/dev/null 2>&1; then
    ready=true
    break
  fi

  sleep 1
done

if [ "$ready" != "true" ]; then
  echo "PostgreSQL did not become ready."
  exit 1
fi

suffix="$(date +%s)_$$"
role="agentgrid_test_${suffix}"
database="agentgrid_test_${suffix}"
password="$(python3 -c 'import secrets; print(secrets.token_hex(24))')"

cleanup() {
  set +e

  docker exec "$CONTAINER" \
    psql -U "$ADMIN_USER" -d postgres \
    -v ON_ERROR_STOP=1 \
    -c "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = '$database' AND pid <> pg_backend_pid();" \
    >/dev/null 2>&1

  docker exec "$CONTAINER" \
    psql -U "$ADMIN_USER" -d postgres \
    -v ON_ERROR_STOP=1 \
    -c "DROP DATABASE IF EXISTS \"$database\";" \
    >/dev/null 2>&1

  docker exec "$CONTAINER" \
    psql -U "$ADMIN_USER" -d postgres \
    -v ON_ERROR_STOP=1 \
    -c "DROP ROLE IF EXISTS \"$role\";" \
    >/dev/null 2>&1
}

trap cleanup EXIT INT TERM

docker exec "$CONTAINER" \
  psql -U "$ADMIN_USER" -d postgres \
  -v ON_ERROR_STOP=1 \
  -c "CREATE ROLE \"$role\" LOGIN PASSWORD '$password';" \
  >/dev/null

docker exec "$CONTAINER" \
  psql -U "$ADMIN_USER" -d postgres \
  -v ON_ERROR_STOP=1 \
  -c "CREATE DATABASE \"$database\" OWNER \"$role\";" \
  >/dev/null

export DATABASE_URL="postgres://$role:$password@$HOST:$PORT/$database"

echo "Running MCP end-to-end tests against temporary database '$database'..."

cargo build \
  --manifest-path backend/Cargo.toml \
  -p agentgrid-mcp \
  --bin agentgrid-demo-mcp

export AGENTGRID_DEMO_MCP_PATH="$(pwd)/backend/target/debug/agentgrid-demo-mcp"

if [ ! -x "$AGENTGRID_DEMO_MCP_PATH" ]; then
  echo "Demo MCP binary was not created at:"
  echo "$AGENTGRID_DEMO_MCP_PATH"
  exit 1
fi

cargo test \
  --manifest-path backend/Cargo.toml \
  -p agentgrid-api \
  --test mcp_e2e \
  -- \
  --ignored \
  --test-threads=1

echo "MCP end-to-end tests passed."
