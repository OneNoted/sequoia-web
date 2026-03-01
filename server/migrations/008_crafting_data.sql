CREATE TABLE IF NOT EXISTS wynn_crafting_recipes (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    recipe_type TEXT NOT NULL,
    skill TEXT NOT NULL,
    level_min INTEGER NOT NULL DEFAULT 0,
    level_max INTEGER NOT NULL DEFAULT 0,
    data JSONB NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_wynn_crafting_recipes_type ON wynn_crafting_recipes(recipe_type);
CREATE INDEX IF NOT EXISTS idx_wynn_crafting_recipes_level ON wynn_crafting_recipes(level_max);

CREATE TABLE IF NOT EXISTS wynn_crafting_ingredients (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    level INTEGER NOT NULL DEFAULT 0,
    data JSONB NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_wynn_crafting_ingredients_level ON wynn_crafting_ingredients(level);
CREATE INDEX IF NOT EXISTS idx_wynn_crafting_ingredients_name ON wynn_crafting_ingredients USING btree(lower(name));
