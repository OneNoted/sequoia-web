CREATE TABLE IF NOT EXISTS player_data (
    username      TEXT PRIMARY KEY,
    uuid          TEXT NOT NULL,
    global_data   JSONB NOT NULL,
    playtime      REAL,
    first_join    TIMESTAMPTZ,
    last_join     TIMESTAMPTZ,
    online        BOOLEAN NOT NULL DEFAULT false,
    server        TEXT,
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_player_data_updated ON player_data (updated_at);
