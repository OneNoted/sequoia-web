CREATE TABLE IF NOT EXISTS guild_snapshot (
    id          BIGSERIAL PRIMARY KEY,
    guild_data  JSONB NOT NULL,
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_guild_snapshot_updated_at_desc
    ON guild_snapshot (updated_at DESC);

CREATE TABLE IF NOT EXISTS guild_metrics (
    id                BIGSERIAL PRIMARY KEY,
    raid_completions  BIGINT NOT NULL,
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_guild_metrics_updated_at_desc
    ON guild_metrics (updated_at DESC);
