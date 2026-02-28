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
POLL_INTERVAL_SECS=300 \
cargo watch -C server -x run &

# Give the server a moment to start before Trunk tries to proxy
sleep 3

echo "Starting client (trunk serve)..."
cd client && trunk serve &

wait
