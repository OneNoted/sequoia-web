#!/usr/bin/env bash
set -euo pipefail

# Start Postgres, then run server + client with hot reload.
# Ctrl+C stops everything.

trap 'kill 0; docker compose -f docker-compose.dev.yml down' EXIT

echo "Starting Postgres..."
docker compose -f docker-compose.dev.yml up -d --wait

echo "Starting server (cargo-watch)..."
DATABASE_URL="postgres://sequoia:sequoia@localhost:5432/sequoia" \
RUST_LOG="sequoia_home_server=debug" \
PORT=3001 \
POLL_INTERVAL_SECS=300 \
DISCORD_CLIENT_ID="${DISCORD_CLIENT_ID:-}" \
DISCORD_CLIENT_SECRET="${DISCORD_CLIENT_SECRET:-}" \
DISCORD_REDIRECT_URI="${DISCORD_REDIRECT_URI:-http://localhost:3001/api/auth/callback}" \
DISCORD_GUILD_ID="${DISCORD_GUILD_ID:-}" \
EDITOR_ROLE_IDS="${EDITOR_ROLE_IDS:-}" \
SESSION_SECRET="${SESSION_SECRET:-dev-secret-change-in-production-needs-to-be-long-enough!!}" \
FRONTEND_URL="${FRONTEND_URL:-http://localhost:5000}" \
UPLOAD_DIR="${UPLOAD_DIR:-./uploads}" \
cargo watch -C server -x run &

# Give the server a moment to start before Trunk tries to proxy
sleep 3

echo "Starting client (trunk serve)..."
cd client && trunk serve &

wait
