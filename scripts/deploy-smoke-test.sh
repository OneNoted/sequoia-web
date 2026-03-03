#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'USAGE'
Usage:
  scripts/deploy-smoke-test.sh api <base_url>
  scripts/deploy-smoke-test.sh db <bot_database_url> [source_guild_id]

Environment fallbacks:
  BASE_URL        Used when api <base_url> is omitted
  BOT_DATABASE_URL Used when db <bot_database_url> is omitted
  SOURCE_GUILD_ID Used when db [source_guild_id] is omitted
USAGE
}

need_cmd() {
  if ! command -v "$1" >/dev/null 2>&1; then
    echo "Missing required command: $1" >&2
    exit 1
  fi
}

check_api() {
  need_cmd curl

  local base_url="${1:-${BASE_URL:-}}"
  if [[ -z "$base_url" ]]; then
    echo "Missing base URL. Pass it as an argument or set BASE_URL." >&2
    exit 1
  fi
  base_url="${base_url%/}"

  echo "== API smoke test: $base_url =="

  local health guild players raids scrape

  health="$(curl -fsS --retry 2 --max-time 20 "$base_url/api/health")"
  if [[ "$health" != *'"status":"ok"'* ]]; then
    echo "FAIL /api/health unexpected payload: $health" >&2
    exit 1
  fi
  echo "PASS /api/health"

  guild="$(curl -fsS --retry 2 --max-time 20 "$base_url/api/guild")"
  if [[ "$guild" != *'"members"'* ]]; then
    echo "FAIL /api/guild missing members field" >&2
    exit 1
  fi
  echo "PASS /api/guild"

  players="$(curl -fsS --retry 2 --max-time 20 "$base_url/api/players")"
  if [[ "$players" != *'"players"'* ]]; then
    echo "FAIL /api/players missing players field" >&2
    exit 1
  fi
  echo "PASS /api/players"

  raids="$(curl -fsS --retry 2 --max-time 20 "$base_url/api/guild/raid-completions")"
  if [[ ! "$raids" =~ ^[0-9]+$ ]]; then
    echo "FAIL /api/guild/raid-completions expected numeric JSON response, got: $raids" >&2
    exit 1
  fi
  echo "PASS /api/guild/raid-completions"

  scrape="$(curl -fsS --retry 2 --max-time 20 "$base_url/api/scrape-status")"
  if [[ ! "$scrape" =~ ^\{.*\}$ ]]; then
    echo "FAIL /api/scrape-status expected JSON object, got: $scrape" >&2
    exit 1
  fi
  echo "PASS /api/scrape-status"

  echo "API smoke test passed."
}

check_db() {
  need_cmd psql

  local db_url="${1:-${BOT_DATABASE_URL:-}}"
  local source_guild_id="${2:-${SOURCE_GUILD_ID:-}}"

  if [[ -z "$db_url" ]]; then
    echo "Missing bot database URL. Pass it as an argument or set BOT_DATABASE_URL." >&2
    exit 1
  fi

  local where_clause=""
  if [[ -n "$source_guild_id" ]]; then
    if [[ ! "$source_guild_id" =~ ^[0-9]+$ ]]; then
      echo "source_guild_id must be numeric." >&2
      exit 1
    fi
    where_clause=" AND source_guild_id = $source_guild_id"
  fi

  echo "== Recruit monitor DB checks =="
  if [[ -n "$source_guild_id" ]]; then
    echo "Filtering SOURCE_GUILD_ID=$source_guild_id"
  else
    echo "No SOURCE_GUILD_ID filter supplied; showing all guilds."
  fi

  psql "$db_url" -v ON_ERROR_STOP=1 <<SQL
\\pset pager off
\\echo
\\echo [1/4] Tracking state counts
SELECT state, count(*)
FROM recruit_tracking_state
WHERE TRUE $where_clause
GROUP BY state
ORDER BY state;

\\echo
\\echo [2/4] Active recruit aging summary
SELECT
  count(*) FILTER (WHERE state = 'recruit') AS active_recruits,
  count(*) FILTER (WHERE state = 'recruit' AND recruit_since IS NULL) AS unmatched_name_or_missing_join,
  count(*) FILTER (WHERE state = 'recruit' AND recruit_since IS NOT NULL AND now() - recruit_since >= interval '4 days') AS overdue_4d,
  count(*) FILTER (WHERE state = 'recruit' AND recruit_since IS NOT NULL AND now() - recruit_since >= interval '7 days') AS overdue_7d
FROM recruit_tracking_state
WHERE TRUE $where_clause;

\\echo
\\echo [3/4] Alert events by threshold
SELECT
  threshold_days,
  count(*) AS sent_count,
  max(sent_at) AS most_recent_sent_at
FROM recruit_alert_events
WHERE TRUE $where_clause
GROUP BY threshold_days
ORDER BY threshold_days;

\\echo
\\echo [4/4] Latest 10 alert events
SELECT
  discord_user_id,
  threshold_days,
  sent_at,
  message_id
FROM recruit_alert_events
WHERE TRUE $where_clause
ORDER BY sent_at DESC
LIMIT 10;
SQL

  echo "DB checks completed."
}

main() {
  local mode="${1:-}"
  case "$mode" in
    api)
      check_api "${2:-}"
      ;;
    db)
      check_db "${2:-}" "${3:-}"
      ;;
    -h|--help|help|"")
      usage
      ;;
    *)
      echo "Unknown mode: $mode" >&2
      usage
      exit 1
      ;;
  esac
}

main "$@"
