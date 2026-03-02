ALTER TABLE player_data
    ADD COLUMN IF NOT EXISTS raw_payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    ADD COLUMN IF NOT EXISTS is_current_member BOOLEAN NOT NULL DEFAULT true,
    ADD COLUMN IF NOT EXISTS first_seen_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS last_seen_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS left_at TIMESTAMPTZ;

UPDATE player_data
SET
    raw_payload = COALESCE(raw_payload, '{}'::jsonb),
    is_current_member = COALESCE(is_current_member, true),
    first_seen_at = COALESCE(first_seen_at, updated_at),
    last_seen_at = COALESCE(last_seen_at, updated_at);

CREATE INDEX IF NOT EXISTS idx_player_data_current_member
    ON player_data (is_current_member, username);

CREATE TABLE IF NOT EXISTS player_data_history (
    id BIGSERIAL PRIMARY KEY,
    username TEXT NOT NULL,
    uuid TEXT NOT NULL,
    raw_payload JSONB NOT NULL,
    global_data JSONB NOT NULL,
    playtime REAL,
    first_join TIMESTAMPTZ,
    last_join TIMESTAMPTZ,
    online BOOLEAN NOT NULL DEFAULT false,
    server TEXT,
    scraped_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_player_data_history_username_scraped_at
    ON player_data_history (username, scraped_at DESC);

CREATE INDEX IF NOT EXISTS idx_player_data_history_scraped_at
    ON player_data_history (scraped_at DESC);

CREATE TABLE IF NOT EXISTS scrape_status (
    id SMALLINT PRIMARY KEY CHECK (id = 1),
    status_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO scrape_status (id)
VALUES (1)
ON CONFLICT (id) DO NOTHING;
