# Changelog

All notable changes to AgentGrid are documented in this file.

The project follows semantic versioning for repository releases.

## [0.2.0] - 2026-08-05

### Added

- Production multi-stage Docker images for the Rust API and React frontend.
- A one-command Docker Compose stack with PostgreSQL, the API, Nginx, health checks, dependency ordering, and persistent database storage.
- Configurable API binding through `AGENTGRID_BIND_ADDRESS`.
- Localhost-only published ports for safer local operation.
- Docker startup, configuration, health-check, logging, and reset documentation.
- A comprehensive technical case study covering architecture, policy enforcement, persistent MCP sessions, secret handling, persistence, testing, deployment, trade-offs, and limitations.
- Dashboard visual proof in the project documentation.

### Changed

- Expanded the main README into a complete project showcase and operating guide.
- Improved documentation navigation through the root README and documentation index.
- Updated project, frontend, Rust workspace, and internal crate dependency versions to `0.2.0`.

### Validation

- Frontend production build.
- Rust formatting and Clippy with warnings denied.
- Rust workspace unit and documentation tests.
- PostgreSQL repository integration tests.
- MCP end-to-end tests, including policy enforcement, approval handling, failure recovery, concurrency, persistent sessions, and secret injection.
- Docker Compose cold-start and health-check validation.

### Compatibility

- The HTTP API remains under `/api/v1`.
- PostgreSQL migrations remain forward-compatible with the existing local AgentGrid volume.
- This release does not introduce an API-version breaking change.

## [0.1.0] - 2026-08-05

### Added

- Initial AgentGrid control plane.
- MCP server and tool registry.
- Policy-based allow, deny, and human-approval decisions.
- Persistent stdio MCP sessions.
- PostgreSQL execution, approval, and audit persistence.
- React operator dashboard.
- Automated unit, integration, and end-to-end testing.
- GitHub Actions continuous integration.
