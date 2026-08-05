FROM rust:1.97.1-bookworm AS builder

WORKDIR /app

COPY backend/Cargo.toml backend/Cargo.lock ./backend/
COPY backend/crates ./backend/crates

RUN cargo build \
      --manifest-path backend/Cargo.toml \
      --release \
      -p agentgrid-api \
      --bin agentgrid-api \
 && cargo build \
      --manifest-path backend/Cargo.toml \
      --release \
      -p agentgrid-mcp \
      --bin agentgrid-demo-mcp

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
 && apt-get install --yes --no-install-recommends \
      ca-certificates \
      curl \
      libssl3 \
 && rm -rf /var/lib/apt/lists/* \
 && groupadd --system agentgrid \
 && useradd \
      --system \
      --gid agentgrid \
      --home-dir /nonexistent \
      --shell /usr/sbin/nologin \
      agentgrid

COPY --from=builder \
  /app/backend/target/release/agentgrid-api \
  /usr/local/bin/agentgrid-api

COPY --from=builder \
  /app/backend/target/release/agentgrid-demo-mcp \
  /usr/local/bin/agentgrid-demo-mcp

ENV AGENTGRID_BIND_ADDRESS=0.0.0.0:8080
ENV AGENTGRID_DEMO_MCP_PATH=/usr/local/bin/agentgrid-demo-mcp
ENV RUST_LOG=agentgrid_api=info,tower_http=info

EXPOSE 8080

USER agentgrid

ENTRYPOINT ["/usr/local/bin/agentgrid-api"]
