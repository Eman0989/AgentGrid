# AgentGrid Documentation

This directory contains the authoritative documentation for AgentGrid v1.

## Start here

| Document | Purpose |
| --- | --- |
| [Project README](../README.md) | Product overview, quick start, and verification commands |
| [Local setup](setup.md) | Complete local installation and startup instructions |
| [Architecture](architecture/README.md) | Components, request flow, persistence, and session lifecycle |
| [Security](security.md) | Policy boundaries, secret handling, observability, and limitations |
| [Deterministic demo](demo/README.md) | End-to-end demonstration using the bundled MCP server |
| [Monorepo decision](decisions/0001-monorepo-layout.md) | Repository-layout decision record |

## Documentation principles

The v1 documentation describes behavior implemented and tested in this
repository. Planned production capabilities are listed as limitations rather
than presented as completed features.

Local credentials belong only in ignored `.env` files. Documentation and
tracked examples must contain placeholders rather than usable secrets.

## Case study

- [Technical case study](case-study/README.md) — engineering design, execution lifecycle, trade-offs, testing, and results

## Releases

- [AgentGrid v0.2.0](releases/v0.2.0.md) — release highlights, validation, compatibility, and startup
- [Project changelog](../CHANGELOG.md) — version history
