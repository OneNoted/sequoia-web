#!/usr/bin/env bash
set -euo pipefail

# Start Postgres, then run server + client with hot reload.
# Ctrl+C stops everything.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

SERVER_PORT="${SERVER_PORT:-3001}"
CLIENT_PORT="${CLIENT_PORT:-5000}"

SERVER_WATCH_PID=""
TRUNK_PID=""
DEV_SESSION_SECRET="dev-secret-change-in-production-needs-to-be-long-enough-for-local-testing-1234"
DEV_INTERNAL_BOT_TOKEN="dev-internal-bot-token-local-only-change-in-production"

kill_port_listener() {
  local port="$1"
  local pids
  pids="$(lsof -tiTCP:"$port" -sTCP:LISTEN || true)"
  if [[ -z "$pids" ]]; then
    return 0
  fi

  echo "Stopping stale listener(s) on port $port: $pids"
  kill $pids 2>/dev/null || true
  sleep 0.5

  pids="$(lsof -tiTCP:"$port" -sTCP:LISTEN || true)"
  if [[ -n "$pids" ]]; then
    echo "Force stopping listener(s) on port $port: $pids"
    kill -9 $pids 2>/dev/null || true
  fi
}

cleanup() {
  set +e

  if [[ -n "$SERVER_WATCH_PID" ]]; then
    kill "$SERVER_WATCH_PID" 2>/dev/null || true
    pkill -P "$SERVER_WATCH_PID" 2>/dev/null || true
  fi

  if [[ -n "$TRUNK_PID" ]]; then
    kill "$TRUNK_PID" 2>/dev/null || true
    pkill -P "$TRUNK_PID" 2>/dev/null || true
  fi

  kill_port_listener "$SERVER_PORT"
  kill_port_listener "$CLIENT_PORT"
  docker compose -f docker-compose.dev.yml down
}

trap cleanup EXIT INT TERM

if [[ -f .env ]]; then
  echo "Loading environment from .env..."
  set -a
  # shellcheck disable=SC1091
  source .env
  set +a
fi

echo "Checking for stale dev listeners..."
kill_port_listener "$SERVER_PORT"
kill_port_listener "$CLIENT_PORT"

if [[ -z "${SESSION_SECRET:-}" || ${#SESSION_SECRET} -lt 64 ]]; then
  echo "SESSION_SECRET is missing or too short; using local dev fallback."
  export SESSION_SECRET="$DEV_SESSION_SECRET"
fi

if [[ -z "${INTERNAL_BOT_TOKEN:-}" ]]; then
  echo "INTERNAL_BOT_TOKEN is missing; using local dev fallback."
  export INTERNAL_BOT_TOKEN="$DEV_INTERNAL_BOT_TOKEN"
fi

echo "Starting Postgres..."
docker compose -f docker-compose.dev.yml up -d --wait

echo "Starting server (cargo-watch)..."
DATABASE_URL="postgres://sequoia:sequoia@localhost:5432/sequoia" \
RUST_LOG="sequoia_home_server=debug" \
PORT="$SERVER_PORT" \
POLL_INTERVAL_SECS=3600 \
DISCORD_CLIENT_ID="${DISCORD_CLIENT_ID:-}" \
DISCORD_CLIENT_SECRET="${DISCORD_CLIENT_SECRET:-}" \
DISCORD_REDIRECT_URI="${DISCORD_REDIRECT_URI:-http://localhost:${SERVER_PORT}/api/auth/callback}" \
DISCORD_GUILD_ID="${DISCORD_GUILD_ID:-}" \
EDITOR_ROLE_IDS="${EDITOR_ROLE_IDS:-}" \
GUIDES_CHANNEL_IDS="${GUIDES_CHANNEL_IDS:-}" \
AUDIT_CHANNEL_ID="${AUDIT_CHANNEL_ID:-}" \
SESSION_SECRET="${SESSION_SECRET}" \
FRONTEND_URL="${FRONTEND_URL:-http://localhost:${CLIENT_PORT}}" \
INTERNAL_BOT_TOKEN="${INTERNAL_BOT_TOKEN}" \
UPLOAD_DIR="${UPLOAD_DIR:-./uploads}" \
cargo watch -C server -x run &
SERVER_WATCH_PID=$!

# Give the server a moment to start before Trunk tries to proxy
sleep 3

echo "Starting client (trunk serve)..."
(cd client && env -u NO_COLOR trunk serve --port "$CLIENT_PORT") &
TRUNK_PID=$!

wait -n "$SERVER_WATCH_PID" "$TRUNK_PID"
