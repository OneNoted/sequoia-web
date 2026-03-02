CREATE TABLE IF NOT EXISTS recruit_tracking_state (
    source_guild_id BIGINT NOT NULL,
    discord_user_id BIGINT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('recruit', 'promoted', 'other', 'left')),
    recruit_since TIMESTAMPTZ,
    promoted_at TIMESTAMPTZ,
    promoted_role_id BIGINT,
    last_synced_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (source_guild_id, discord_user_id)
);

CREATE TABLE IF NOT EXISTS recruit_alert_events (
    id BIGSERIAL PRIMARY KEY,
    source_guild_id BIGINT NOT NULL,
    discord_user_id BIGINT NOT NULL,
    cycle_started_at TIMESTAMPTZ NOT NULL,
    threshold_days INT NOT NULL CHECK (threshold_days IN (4, 7)),
    channel_id BIGINT NOT NULL,
    message_id BIGINT NOT NULL,
    sent_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (source_guild_id, discord_user_id, cycle_started_at, threshold_days)
);

CREATE INDEX IF NOT EXISTS idx_recruit_tracking_state_state_since
    ON recruit_tracking_state(state, recruit_since);

CREATE INDEX IF NOT EXISTS idx_recruit_tracking_state_updated_desc
    ON recruit_tracking_state(source_guild_id, updated_at DESC);
