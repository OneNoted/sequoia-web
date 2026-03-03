ALTER TABLE recruit_alert_events
    ADD COLUMN IF NOT EXISTS action_status TEXT NOT NULL DEFAULT 'open';

ALTER TABLE recruit_alert_events
    ADD COLUMN IF NOT EXISTS action_by_user_id BIGINT;

ALTER TABLE recruit_alert_events
    ADD COLUMN IF NOT EXISTS action_at TIMESTAMPTZ;

CREATE TABLE IF NOT EXISTS recruit_alert_suppressions (
    source_guild_id BIGINT NOT NULL,
    discord_user_id BIGINT NOT NULL,
    cycle_started_at TIMESTAMPTZ NOT NULL,
    mode TEXT NOT NULL CHECK (mode IN ('resolved_muted', 'muted')),
    set_by_user_id BIGINT NOT NULL,
    set_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (source_guild_id, discord_user_id, cycle_started_at)
);
