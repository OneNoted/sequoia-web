CREATE TABLE IF NOT EXISTS wynn_tomes (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    tome_type TEXT,
    tier TEXT,
    level INTEGER NOT NULL DEFAULT 0,
    data JSONB NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_wynn_tomes_name ON wynn_tomes USING btree(lower(name));
CREATE INDEX IF NOT EXISTS idx_wynn_tomes_type ON wynn_tomes(tome_type);
CREATE INDEX IF NOT EXISTS idx_wynn_tomes_level ON wynn_tomes(level);

CREATE TABLE IF NOT EXISTS wynn_builder_aspects (
    class_name TEXT NOT NULL,
    id INTEGER NOT NULL,
    name TEXT NOT NULL,
    tier TEXT,
    level INTEGER NOT NULL DEFAULT 0,
    data JSONB NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (class_name, id)
);

CREATE INDEX IF NOT EXISTS idx_wynn_builder_aspects_name ON wynn_builder_aspects USING btree(lower(name));
CREATE INDEX IF NOT EXISTS idx_wynn_builder_aspects_tier ON wynn_builder_aspects(tier);
CREATE INDEX IF NOT EXISTS idx_wynn_builder_aspects_class ON wynn_builder_aspects(class_name);

CREATE TABLE IF NOT EXISTS wynn_atree (
    class_name TEXT NOT NULL,
    id INTEGER NOT NULL,
    name TEXT NOT NULL,
    level INTEGER NOT NULL DEFAULT 0,
    data JSONB NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (class_name, id)
);

CREATE INDEX IF NOT EXISTS idx_wynn_atree_name ON wynn_atree USING btree(lower(name));
CREATE INDEX IF NOT EXISTS idx_wynn_atree_level ON wynn_atree(level);
CREATE INDEX IF NOT EXISTS idx_wynn_atree_class ON wynn_atree(class_name);

CREATE TABLE IF NOT EXISTS wynn_sets (
    name TEXT PRIMARY KEY,
    level INTEGER NOT NULL DEFAULT 0,
    item_count INTEGER NOT NULL DEFAULT 0,
    data JSONB NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_wynn_sets_level ON wynn_sets(level);

CREATE TABLE IF NOT EXISTS wynn_majids (
    key TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    class_name TEXT,
    level INTEGER NOT NULL DEFAULT 0,
    data JSONB NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_wynn_majids_name ON wynn_majids USING btree(lower(name));
CREATE INDEX IF NOT EXISTS idx_wynn_majids_class ON wynn_majids(class_name);

CREATE TABLE IF NOT EXISTS wynn_wb_item_map (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    display_name TEXT,
    item_type TEXT,
    level INTEGER NOT NULL DEFAULT 0,
    data JSONB NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_wynn_wb_item_map_name ON wynn_wb_item_map USING btree(lower(name));
CREATE INDEX IF NOT EXISTS idx_wynn_wb_item_map_display_name ON wynn_wb_item_map USING btree(lower(display_name));
CREATE INDEX IF NOT EXISTS idx_wynn_wb_item_map_type ON wynn_wb_item_map(item_type);
CREATE INDEX IF NOT EXISTS idx_wynn_wb_item_map_level ON wynn_wb_item_map(level);
