-- Core MCP server registry.
CREATE TABLE agentgrid.mcp_servers (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name TEXT NOT NULL,
    transport TEXT NOT NULL,
    configuration JSONB NOT NULL DEFAULT '{}'::jsonb,
    secret_refs JSONB NOT NULL DEFAULT '[]'::jsonb,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT mcp_servers_name_unique UNIQUE (name),
    CONSTRAINT mcp_servers_name_nonempty
        CHECK (BTRIM(name) <> ''),
    CONSTRAINT mcp_servers_transport_nonempty
        CHECK (BTRIM(transport) <> ''),
    CONSTRAINT mcp_servers_configuration_object
        CHECK (JSONB_TYPEOF(configuration) = 'object'),
    CONSTRAINT mcp_servers_secret_refs_array
        CHECK (JSONB_TYPEOF(secret_refs) = 'array')
);

-- Tools discovered from registered MCP servers.
CREATE TABLE agentgrid.tools (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    server_id BIGINT NOT NULL,
    name TEXT NOT NULL,
    description TEXT,
    input_schema JSONB NOT NULL DEFAULT '{}'::jsonb,
    annotations JSONB NOT NULL DEFAULT '{}'::jsonb,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    discovered_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT tools_server_fk
        FOREIGN KEY (server_id)
        REFERENCES agentgrid.mcp_servers(id)
        ON DELETE CASCADE,

    CONSTRAINT tools_server_name_unique
        UNIQUE (server_id, name),

    CONSTRAINT tools_id_server_unique
        UNIQUE (id, server_id),

    CONSTRAINT tools_name_nonempty
        CHECK (BTRIM(name) <> ''),

    CONSTRAINT tools_input_schema_object
        CHECK (JSONB_TYPEOF(input_schema) = 'object'),

    CONSTRAINT tools_annotations_object
        CHECK (JSONB_TYPEOF(annotations) = 'object')
);

-- Allow, deny, and approval policies.
CREATE TABLE agentgrid.policies (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name TEXT NOT NULL,
    scope_kind TEXT NOT NULL,
    server_id BIGINT,
    tool_id BIGINT,
    effect TEXT NOT NULL,
    priority INTEGER NOT NULL DEFAULT 100,
    conditions JSONB NOT NULL DEFAULT '{}'::jsonb,
    enabled BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT policies_name_unique UNIQUE (name),

    CONSTRAINT policies_name_nonempty
        CHECK (BTRIM(name) <> ''),

    CONSTRAINT policies_scope_kind_valid
        CHECK (scope_kind IN ('global', 'server', 'tool')),

    CONSTRAINT policies_effect_valid
        CHECK (effect IN ('allow', 'deny', 'require_approval')),

    CONSTRAINT policies_priority_nonnegative
        CHECK (priority >= 0),

    CONSTRAINT policies_conditions_object
        CHECK (JSONB_TYPEOF(conditions) = 'object'),

    CONSTRAINT policies_scope_fields_valid
        CHECK (
            (
                scope_kind = 'global'
                AND server_id IS NULL
                AND tool_id IS NULL
            )
            OR
            (
                scope_kind = 'server'
                AND server_id IS NOT NULL
                AND tool_id IS NULL
            )
            OR
            (
                scope_kind = 'tool'
                AND server_id IS NOT NULL
                AND tool_id IS NOT NULL
            )
        ),

    CONSTRAINT policies_server_fk
        FOREIGN KEY (server_id)
        REFERENCES agentgrid.mcp_servers(id)
        ON DELETE CASCADE,

    CONSTRAINT policies_tool_server_fk
        FOREIGN KEY (tool_id, server_id)
        REFERENCES agentgrid.tools(id, server_id)
        ON DELETE CASCADE
);

-- Every requested tool execution.
CREATE TABLE agentgrid.executions (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    server_id BIGINT NOT NULL,
    tool_id BIGINT NOT NULL,
    policy_id BIGINT,
    status TEXT NOT NULL DEFAULT 'pending',
    requested_by TEXT NOT NULL,
    input JSONB NOT NULL DEFAULT '{}'::jsonb,
    output JSONB,
    error_message TEXT,
    requested_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    started_at TIMESTAMPTZ,
    completed_at TIMESTAMPTZ,
    duration_ms BIGINT,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT executions_tool_server_fk
        FOREIGN KEY (tool_id, server_id)
        REFERENCES agentgrid.tools(id, server_id)
        ON DELETE RESTRICT,

    CONSTRAINT executions_policy_fk
        FOREIGN KEY (policy_id)
        REFERENCES agentgrid.policies(id)
        ON DELETE SET NULL,

    CONSTRAINT executions_status_valid
        CHECK (
            status IN (
                'pending',
                'awaiting_approval',
                'running',
                'succeeded',
                'failed',
                'denied',
                'cancelled'
            )
        ),

    CONSTRAINT executions_requested_by_nonempty
        CHECK (BTRIM(requested_by) <> ''),

    CONSTRAINT executions_input_object
        CHECK (JSONB_TYPEOF(input) = 'object'),

    CONSTRAINT executions_duration_nonnegative
        CHECK (duration_ms IS NULL OR duration_ms >= 0),

    CONSTRAINT executions_timestamps_valid
        CHECK (
            completed_at IS NULL
            OR started_at IS NULL
            OR completed_at >= started_at
        )
);

-- Human or automated approval decisions.
CREATE TABLE agentgrid.approvals (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    execution_id BIGINT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending',
    requested_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    decided_at TIMESTAMPTZ,
    decided_by TEXT,
    decision_reason TEXT,
    expires_at TIMESTAMPTZ,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT approvals_execution_unique
        UNIQUE (execution_id),

    CONSTRAINT approvals_execution_fk
        FOREIGN KEY (execution_id)
        REFERENCES agentgrid.executions(id)
        ON DELETE CASCADE,

    CONSTRAINT approvals_status_valid
        CHECK (
            status IN (
                'pending',
                'approved',
                'rejected',
                'expired',
                'cancelled'
            )
        ),

    CONSTRAINT approvals_decision_timestamp_valid
        CHECK (
            (status = 'pending' AND decided_at IS NULL)
            OR
            (status <> 'pending' AND decided_at IS NOT NULL)
        ),

    CONSTRAINT approvals_expiry_valid
        CHECK (
            expires_at IS NULL
            OR expires_at >= requested_at
        )
);

-- Immutable security and operational audit trail.
CREATE TABLE agentgrid.audit_events (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    execution_id BIGINT,
    actor TEXT NOT NULL,
    event_type TEXT NOT NULL,
    details JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),

    CONSTRAINT audit_events_execution_fk
        FOREIGN KEY (execution_id)
        REFERENCES agentgrid.executions(id)
        ON DELETE SET NULL,

    CONSTRAINT audit_events_actor_nonempty
        CHECK (BTRIM(actor) <> ''),

    CONSTRAINT audit_events_type_nonempty
        CHECK (BTRIM(event_type) <> ''),

    CONSTRAINT audit_events_details_object
        CHECK (JSONB_TYPEOF(details) = 'object')
);

-- Query-performance indexes.
CREATE INDEX mcp_servers_enabled_idx
    ON agentgrid.mcp_servers (enabled);

CREATE INDEX tools_server_enabled_idx
    ON agentgrid.tools (server_id, enabled);

CREATE INDEX policies_active_priority_idx
    ON agentgrid.policies (priority, id)
    WHERE enabled = TRUE;

CREATE INDEX policies_scope_idx
    ON agentgrid.policies (scope_kind, server_id, tool_id);

CREATE INDEX executions_status_requested_at_idx
    ON agentgrid.executions (status, requested_at DESC);

CREATE INDEX executions_tool_requested_at_idx
    ON agentgrid.executions (tool_id, requested_at DESC);

CREATE INDEX approvals_status_requested_at_idx
    ON agentgrid.approvals (status, requested_at DESC);

CREATE INDEX audit_events_execution_created_at_idx
    ON agentgrid.audit_events (execution_id, created_at DESC);

CREATE INDEX audit_events_created_at_idx
    ON agentgrid.audit_events (created_at DESC);

-- Automatically maintain updated_at columns.
CREATE OR REPLACE FUNCTION agentgrid.set_updated_at()
RETURNS TRIGGER
LANGUAGE plpgsql
AS $$
BEGIN
    NEW.updated_at = NOW();
    RETURN NEW;
END;
$$;

CREATE TRIGGER mcp_servers_set_updated_at
BEFORE UPDATE ON agentgrid.mcp_servers
FOR EACH ROW
EXECUTE FUNCTION agentgrid.set_updated_at();

CREATE TRIGGER tools_set_updated_at
BEFORE UPDATE ON agentgrid.tools
FOR EACH ROW
EXECUTE FUNCTION agentgrid.set_updated_at();

CREATE TRIGGER policies_set_updated_at
BEFORE UPDATE ON agentgrid.policies
FOR EACH ROW
EXECUTE FUNCTION agentgrid.set_updated_at();

CREATE TRIGGER executions_set_updated_at
BEFORE UPDATE ON agentgrid.executions
FOR EACH ROW
EXECUTE FUNCTION agentgrid.set_updated_at();

CREATE TRIGGER approvals_set_updated_at
BEFORE UPDATE ON agentgrid.approvals
FOR EACH ROW
EXECUTE FUNCTION agentgrid.set_updated_at();
