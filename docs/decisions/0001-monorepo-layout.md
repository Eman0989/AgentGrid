# ADR 0001: Use a Monorepo Layout

- Status: Accepted
- Date: 2026-08-01

## Context

AgentGrid contains a React frontend, Rust backend, infrastructure configuration and technical documentation.

## Decision

The repository will use this structure:

- frontend
- backend
- docs
- infra
- .github

The frontend and backend will retain separate dependency and build systems.

## Consequences

This provides clear separation, easier navigation and independent frontend and backend workflows.
