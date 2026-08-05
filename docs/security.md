# AgentGrid Security

This document describes the implemented AgentGrid v1 security boundary.

## Policy enforcement

AgentGrid evaluates enabled policies before MCP tool dispatch.

Supported decisions:

| Effect | Result |
| --- | --- |
| `allow` | Execution may proceed to validation and dispatch |
| `deny` | Execution is rejected |
| `require_approval` | Execution waits for an explicit approval decision |

When no policy matches, AgentGrid uses default deny.

Creating an execution does not bypass dispatch policy. Approval status and
execution status are stored as part of the control-plane lifecycle.

## Secret references

MCP servers may contain `secret_refs`, which is a JSON array of environment
variable names.

Example:

```json
{
  "secret_refs": ["MCP_API_KEY"]
}
```

AgentGrid persists the name `MCP_API_KEY`, not its value.

Immediately before starting an MCP process, AgentGrid resolves referenced
values from the AgentGrid backend process environment and injects them into
the child process.

Implemented validation includes:

- `secret_refs` must be an array
- every entry must be a string
- names must be non-empty
- names must use portable environment-variable syntax
- duplicate names are rejected
- a secret reference cannot overwrite a literal configured environment value
- missing referenced values produce a controlled configuration failure

## Environment inheritance

The MCP child-process environment is deliberately constructed by AgentGrid.

Only configured environment entries and explicitly referenced secret values
should be treated as part of the MCP server contract. Do not rely on arbitrary
shell environment inheritance.

## Persistence and API exposure

AgentGrid may persist:

- command and safe server configuration
- literal configured environment values
- secret-reference names
- policies, executions, approvals, and audit events

AgentGrid does not persist resolved secret values.

The MCP session-status endpoint exposes operational metadata only. It does not
return:

- command strings
- arguments
- working directories
- configured environment values
- resolved environment values
- secret values

## Session invalidation

AgentGrid invalidates a persistent MCP session when relevant server state
changes, including configuration changes, disabling, and deletion.

Invalidation prevents an existing process from silently continuing with stale
configuration. A later valid operation starts a new session generation.

## Failure handling

Operational errors are converted into controlled execution failures where
possible. Safe failure records may include a descriptive error category, but
must not include resolved secret values.

Session counters expose the occurrence of crashes and timeouts without
exposing process configuration.

## Local credential files

The following files are local and ignored:

```text
.env
infra/postgres/.env
```

Tracked templates are:

```text
.env.example
infra/postgres/.env.example
```

Use distinct development credentials and never place production credentials
in this repository.

## Logging guidance

Do not add logs containing:

- resolved secret values
- complete process environments
- database passwords
- authorization tokens
- private keys
- sensitive tool input or output without an explicit safe logging policy

Prefer identifiers, state transitions, counter values, and sanitized error
categories.

## v1 limitations

AgentGrid v1 does not provide:

- authentication
- role-based access control
- tenant isolation
- encrypted application-level secret storage
- an external secret-vault integration
- TLS termination
- network isolation for child processes
- operating-system sandboxing
- distributed authorization
- rate limiting

Run v1 only in a trusted local development environment unless these controls
are supplied externally.

## Production hardening requirements

A production platform based on AgentGrid would require, at minimum:

1. authenticated users and service identities
2. authorization and tenant isolation
3. external secret management
4. encrypted transport and secure reverse-proxy configuration
5. process or container sandboxing
6. resource limits and rate limiting
7. structured security audit retention
8. backup, recovery, and database encryption policies
9. dependency and container vulnerability management
10. deployment-specific threat modelling
