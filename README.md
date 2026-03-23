# Sequoia Web

Sequoia Web is a Rust workspace with a WASM frontend, an Axum backend, and a Discord bot.

## Project Layout

- `client/`: Leptos + Trunk frontend (WASM)
- `server/`: Axum API and static file host
- `shared/`: Shared domain logic used by client/server
- `bot/`: Discord bot for internal workflows
- `vendor/`: vendored dependency overrides

## Development

1. Copy `.env.example` to `.env`.
2. Fill `.env` as needed for your setup (`dev.sh` will provide local-safe fallbacks for required dev-only secrets).
3. Start the stack:

```bash
./dev.sh
```

This starts local Postgres from `docker-compose.dev.yml`, then runs:
- backend with `cargo watch`
- frontend with `trunk serve`

Default ports:
- API: `http://localhost:3001`
- Frontend: `http://localhost:5000`

### Discord Runtime Config

- Mutable Discord bot settings are now managed through Discord slash commands under `/config`.
- The runtime-managed settings are editor roles, guide channels, and the audit channel.
- `EDITOR_ROLE_IDS`, `GUIDES_CHANNEL_IDS`, and `AUDIT_CHANNEL_ID` remain supported as bootstrap fallbacks until `/config` writes the persisted runtime config row.
- The server resolves the effective runtime config, so those bootstrap fallback values must be available to the server process during migration.
- The bot still requires immutable env config such as `DISCORD_BOT_TOKEN`, `DISCORD_GUILD_ID`, `API_BASE_URL`, and `INTERNAL_BOT_TOKEN`.

## Production (Docker Compose)

1. Copy `.env.example` to `.env`.
2. Fill all required production values.
3. Build and run:

```bash
docker compose up -d --build
```

After the bot is online, use `/config show` to confirm the effective runtime config and `/config ...` subcommands to move the remaining mutable settings out of env.

## Notes for Public Repository Use

- Build outputs (`dist/`, `target/`) are intentionally not tracked.
- Local secrets (`.env`, `.env.*`) are ignored; keep `.env.example` as the template.
- Upload/runtime data (`uploads/`) is ignored and should be managed per environment.
