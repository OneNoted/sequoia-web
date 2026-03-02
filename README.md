# sequoia-home-web

Standalone Sequoia homepage repo with a Rust frontend, API server, and Discord recruit monitor bot.

## What this includes

- Front page UI (WASM + Trunk)
- Server API:
  - `/api/players`
  - `/api/players/:username`
  - `/api/guild`
  - `/api/scrape-status`
  - `/api/guild/raid-completions`
  - `/api/health`
- Background Wynncraft poller for homepage data
- App-side Postgres migrations (including recruit monitoring tables)
- Discord bot recruit monitor:
  - 4-day warning alerts
  - 7-day escalation alerts

## Data model

This repo is fully self-managed for homepage data.

- `DATABASE_URL`: homepage cache/snapshot DB (`sequoia-web-db`)
  - `player_data`
  - `player_data_history`
  - `player_poller_state`
  - `guild_snapshot`
  - `guild_metrics`
  - `scrape_status`
- `BOT_DATABASE_URL` or `APP_DATABASE_URL`: recruit monitor DB (`app-db`)

No runtime reads or writes to `sequoia-backend`, canonical DBs, or `api.seqwawa.com`/`staging.seqwawa.com`.

## Server behavior

- Runs two background jobs on startup and on wall-clock schedules (`Europe/Stockholm`):
  - Guild refresh every `900` seconds (`GUILD_POLL_INTERVAL_SECS`)
  - Full player sweep every `3600` seconds (`PLAYER_FULL_SWEEP_INTERVAL_SECS`)
- Player sweeps are async and bounded (`PLAYER_MAX_CONCURRENCY=8`, `PLAYER_SUCCESSES_PER_MINUTE=30`, `PLAYER_ATTEMPTS_PER_MINUTE=45`) and continue minute-to-minute until the target set is done.
- Guild membership additions detected in guild refreshes enqueue incremental player sweeps for only newly-added members.
- Retention pruning runs daily and removes rows older than `RETENTION_DAYS` from `guild_snapshot`, `guild_metrics`, and `player_data_history`.
- Cold start responses are stable (`200`) even before first successful poll:
  - `/api/guild` returns default empty guild object
  - `/api/players` returns `{ "players": {}, "updated_at": null }`
  - `/api/guild/raid-completions` returns `0`
  - `/api/scrape-status` returns the current scheduler/run status JSON

## Coolify / production env

Required server env vars:

- `DATABASE_URL`
- `ENVIRONMENT=production`
- `PORT=3000`
- `CLIENT_DIST_DIR=/app/dist`
- `RUST_LOG=sequoia_home_server=info`
- `FRONTEND_URL=https://your-domain.com` (recommended)

Optional server env vars (defaults shown):

- `GUILD_POLL_INTERVAL_SECS=900`
- `PLAYER_FULL_SWEEP_INTERVAL_SECS=3600`
- `SCRAPE_TIMEZONE=Europe/Stockholm`
- `PLAYER_SUCCESSES_PER_MINUTE=30`
- `PLAYER_ATTEMPTS_PER_MINUTE=45`
- `PLAYER_MAX_CONCURRENCY=8`
- `PLAYER_MAX_RETRIES=2`
- `RETENTION_DAYS=90`
- `RETENTION_HOUR_LOCAL=0`
- `RETENTION_MINUTE_LOCAL=5`

Required bot env vars:

- `DISCORD_BOT_TOKEN`
- `BOT_DATABASE_URL` (or `APP_DATABASE_URL`)
- `DISCORD_SOURCE_GUILD_ID`
- `DISCORD_RECRUIT_ROLE_ID`
- `DISCORD_PROMOTED_ROLE_IDS`
- `DISCORD_WARNING_CHANNEL_ID`
- `DISCORD_ESCALATION_CHANNEL_ID`
- `BOT_ENABLE_LEGACY_COMMANDS=false`

Optional bot env vars:

- `RECRUIT_SCAN_INTERVAL_SECS` (default `3600`)
- `RECRUIT_FULL_SYNC_INTERVAL_SECS` (default `900`)

## Coolify deployment with Docker Compose

1. In Coolify, create a **Docker Compose** resource pointing at this repository.
2. Set compose file path to `docker-compose.coolify.yml`.
3. Add environment variables from `.env.coolify.example` (at minimum: `FRONTEND_URL`, Discord token/IDs, and strong DB passwords).
4. Deploy the stack. Coolify should expose the `web` service (internal port `3000`).

Notes:
- This stack runs both Postgres databases in-container with persistent volumes (`sequoia_web_db_data`, `app_db_data`).
- `web` and `bot` both auto-create required tables/schemas on startup.

## Local development

1. Start local databases:

```bash
docker compose -f docker-compose.dev.yml up -d app-db sequoia-web-db
```

- `app-db` on `localhost:5432` (bot/recruit monitor state)
- `sequoia-web-db` on `localhost:5434` (homepage cache/snapshots)

2. Run backend API server:

```bash
DATABASE_URL=postgres://sequoia:sequoia@localhost:5434/sequoia_web \
GUILD_POLL_INTERVAL_SECS=900 \
PLAYER_FULL_SWEEP_INTERVAL_SECS=3600 \
SCRAPE_TIMEZONE=Europe/Stockholm \
PLAYER_SUCCESSES_PER_MINUTE=30 \
PLAYER_ATTEMPTS_PER_MINUTE=45 \
PLAYER_MAX_CONCURRENCY=8 \
PLAYER_MAX_RETRIES=2 \
RETENTION_DAYS=90 \
RETENTION_HOUR_LOCAL=0 \
RETENTION_MINUTE_LOCAL=5 \
PORT=3001 \
RUST_LOG=sequoia_home_server=debug \
cargo run --manifest-path server/Cargo.toml
```

3. Run frontend:

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
trunk serve
```

Trunk proxies `/api/*` to `http://127.0.0.1:3001/api/*`.

4. Run recruit monitor bot:

```bash
DISCORD_BOT_TOKEN=... \
BOT_DATABASE_URL=postgres://sequoia:sequoia@localhost:5432/sequoia_app \
DISCORD_SOURCE_GUILD_ID=... \
DISCORD_RECRUIT_ROLE_ID=... \
DISCORD_PROMOTED_ROLE_IDS=... \
DISCORD_WARNING_CHANNEL_ID=... \
DISCORD_ESCALATION_CHANNEL_ID=... \
cargo run --manifest-path bot/Cargo.toml
```
