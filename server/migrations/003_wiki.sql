CREATE TABLE IF NOT EXISTS wiki_articles (
    id                SERIAL PRIMARY KEY,
    slug              TEXT UNIQUE NOT NULL,
    title             TEXT NOT NULL,
    content           TEXT NOT NULL DEFAULT '',
    category          TEXT NOT NULL DEFAULT 'general',
    author_discord_id TEXT NOT NULL REFERENCES users(discord_id),
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_wiki_articles_slug ON wiki_articles(slug);
CREATE INDEX IF NOT EXISTS idx_wiki_articles_category ON wiki_articles(category);

CREATE TABLE IF NOT EXISTS wiki_revisions (
    id                SERIAL PRIMARY KEY,
    article_id        INTEGER NOT NULL REFERENCES wiki_articles(id) ON DELETE CASCADE,
    content           TEXT NOT NULL,
    editor_discord_id TEXT NOT NULL REFERENCES users(discord_id),
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now()
);
