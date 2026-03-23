CREATE TABLE IF NOT EXISTS discord_runtime_config (
    guild_id           TEXT PRIMARY KEY,
    editor_role_ids    JSONB NOT NULL DEFAULT '[]'::jsonb,
    guides_channel_ids JSONB NOT NULL DEFAULT '[]'::jsonb,
    audit_channel_id   TEXT,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);
