CREATE TABLE IF NOT EXISTS guide_command_audit (
    id               BIGSERIAL PRIMARY KEY,
    discord_user_id  TEXT NOT NULL,
    discord_username TEXT NOT NULL,
    command          TEXT NOT NULL,
    target_slug      TEXT,
    action           TEXT NOT NULL,
    result           TEXT NOT NULL,
    error            TEXT,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_guide_command_audit_created_at
    ON guide_command_audit(created_at DESC);

CREATE INDEX IF NOT EXISTS idx_guide_command_audit_discord_user
    ON guide_command_audit(discord_user_id);
