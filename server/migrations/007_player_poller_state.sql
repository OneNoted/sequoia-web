CREATE TABLE IF NOT EXISTS player_poller_state (
    id                  SMALLINT PRIMARY KEY CHECK (id = 1),
    next_member_offset  INTEGER NOT NULL DEFAULT 0,
    last_polled_at      TIMESTAMPTZ,
    last_member_count   INTEGER NOT NULL DEFAULT 0,
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO player_poller_state (id)
VALUES (1)
ON CONFLICT (id) DO NOTHING;
