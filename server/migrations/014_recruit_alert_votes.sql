CREATE TABLE IF NOT EXISTS recruit_alert_votes (
    source_guild_id BIGINT NOT NULL,
    channel_id BIGINT NOT NULL,
    message_id BIGINT NOT NULL,
    discord_user_id BIGINT NOT NULL,
    cycle_started_at TIMESTAMPTZ NOT NULL,
    threshold_days INT NOT NULL CHECK (threshold_days IN (4, 7)),
    voter_user_id BIGINT NOT NULL,
    vote TEXT NOT NULL CHECK (vote IN ('agree', 'hourglass', 'disagree')),
    voted_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (source_guild_id, channel_id, message_id, voter_user_id)
);

CREATE INDEX IF NOT EXISTS idx_recruit_alert_votes_message
    ON recruit_alert_votes(source_guild_id, channel_id, message_id);
