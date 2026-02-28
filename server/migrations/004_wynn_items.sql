CREATE TABLE IF NOT EXISTS wynn_items (
    internal_name TEXT PRIMARY KEY,
    item_type     TEXT NOT NULL,
    sub_type      TEXT,
    rarity        TEXT,
    level         INTEGER DEFAULT 0,
    data          JSONB NOT NULL,
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_wynn_items_type ON wynn_items(item_type);
CREATE INDEX IF NOT EXISTS idx_wynn_items_sub_type ON wynn_items(sub_type);
CREATE INDEX IF NOT EXISTS idx_wynn_items_rarity ON wynn_items(rarity);
CREATE INDEX IF NOT EXISTS idx_wynn_items_level ON wynn_items(level);
CREATE INDEX IF NOT EXISTS idx_wynn_items_name ON wynn_items USING btree(lower(internal_name));

CREATE TABLE IF NOT EXISTS wynn_aspects (
    name          TEXT NOT NULL,
    dungeon       TEXT NOT NULL,
    rarity        TEXT NOT NULL,
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (name, dungeon)
);
CREATE INDEX IF NOT EXISTS idx_wynn_aspects_dungeon ON wynn_aspects(dungeon);
CREATE INDEX IF NOT EXISTS idx_wynn_aspects_rarity ON wynn_aspects(rarity);
