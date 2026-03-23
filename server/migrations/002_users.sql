CREATE TABLE IF NOT EXISTS users (
    discord_id    TEXT PRIMARY KEY,
    username      TEXT NOT NULL,
    avatar_url    TEXT,
    roles         JSONB NOT NULL DEFAULT '[]',
    last_login    TIMESTAMPTZ NOT NULL DEFAULT now()
);
