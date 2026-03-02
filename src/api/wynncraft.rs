use gloo_net::http::Request;
use gloo_storage::{LocalStorage, Storage};
use serde::{Deserialize, Serialize};

use sequoia_home_shared::PlayersResponse;

use super::types::GuildData;

const GUILD_CACHE_KEY: &str = "seq_guild_data";
const GUILD_CACHE_TTL_MS: f64 = 10.0 * 60.0 * 1000.0; // 10 min

#[derive(Serialize, Deserialize)]
struct CacheEntry<T> {
    data: T,
    timestamp: f64,
}

fn now_ms() -> f64 {
    js_sys::Date::now()
}

fn get_cached<T: for<'de> Deserialize<'de>>(key: &str, ttl_ms: f64) -> Option<T> {
    let entry: CacheEntry<T> = LocalStorage::get(key).ok()?;
    if now_ms() - entry.timestamp < ttl_ms {
        Some(entry.data)
    } else {
        None
    }
}

fn set_cached<T: Serialize>(key: &str, data: &T) {
    let entry = CacheEntry {
        data,
        timestamp: now_ms(),
    };
    let _ = LocalStorage::set(key, &entry);
}

pub async fn fetch_guild() -> Result<GuildData, String> {
    if let Some(cached) = get_cached::<GuildData>(GUILD_CACHE_KEY, GUILD_CACHE_TTL_MS) {
        return Ok(cached);
    }

    let server_resp = Request::get("/api/guild")
        .send()
        .await
        .map_err(|e| format!("Network error: {e}"))?;

    if server_resp.ok() {
        let guild: GuildData = server_resp
            .json()
            .await
            .map_err(|e| format!("Parse error: {e}"))?;
        set_cached(GUILD_CACHE_KEY, &guild);
        return Ok(guild);
    }

    Err(format!("API error: HTTP {}", server_resp.status()))
}

// ── Guild raid completions (from server DB, cached 10 min) ──

const RAIDS_CACHE_KEY: &str = "seq_raid_completions";
const RAIDS_CACHE_TTL_MS: f64 = 10.0 * 60.0 * 1000.0; // 10 min

pub async fn fetch_guild_raid_completions() -> Result<u64, String> {
    if let Some(cached) = get_cached::<u64>(RAIDS_CACHE_KEY, RAIDS_CACHE_TTL_MS) {
        return Ok(cached);
    }

    let server_resp = Request::get("/api/guild/raid-completions")
        .send()
        .await
        .map_err(|e| format!("Network error: {e}"))?;

    if server_resp.ok() {
        let total: u64 = server_resp
            .json()
            .await
            .map_err(|e| format!("Parse error: {e}"))?;
        set_cached(RAIDS_CACHE_KEY, &total);
        return Ok(total);
    }

    Err(format!("API error: HTTP {}", server_resp.status()))
}

// ── Player data (from our server, cached 5 min client-side) ──

const PLAYERS_CACHE_KEY: &str = "seq_player_data";
const PLAYERS_CACHE_TTL_MS: f64 = 5.0 * 60.0 * 1000.0; // 5 min

pub async fn fetch_players() -> Result<PlayersResponse, String> {
    if let Some(cached) = get_cached::<PlayersResponse>(PLAYERS_CACHE_KEY, PLAYERS_CACHE_TTL_MS) {
        return Ok(cached);
    }

    let resp = Request::get("/api/players")
        .send()
        .await
        .map_err(|e| format!("Network error: {e}"))?;

    if !resp.ok() {
        return Err(format!("API error: HTTP {}", resp.status()));
    }

    let data: PlayersResponse = resp.json().await.map_err(|e| format!("Parse error: {e}"))?;
    set_cached(PLAYERS_CACHE_KEY, &data);
    Ok(data)
}
