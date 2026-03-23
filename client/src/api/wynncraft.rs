use gloo_net::http::Request;
use gloo_storage::{LocalStorage, Storage};
use serde::{Deserialize, Serialize};

use sequoia_home_shared::PlayersResponse;

use super::types::GuildData;

/// In dev (trunk serve), guild requests go through the Trunk proxy to avoid Cloudflare browser blocks.
/// In production, they go directly to the API.
fn wynn_api_base() -> &'static str {
    let host = web_sys::window()
        .and_then(|w| w.location().hostname().ok())
        .unwrap_or_default();
    if host == "localhost" || host == "127.0.0.1" {
        "/wynn/v3"
    } else {
        "https://api.wynncraft.com/v3"
    }
}

fn guild_url() -> String {
    format!("{}/guild/Sequoia", wynn_api_base())
}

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

    let resp = Request::get(&guild_url())
        .send()
        .await
        .map_err(|e| format!("Network error: {e}"))?;

    if !resp.ok() {
        return Err(format!("API error: HTTP {}", resp.status()));
    }

    let guild: GuildData = resp.json().await.map_err(|e| format!("Parse error: {e}"))?;
    set_cached(GUILD_CACHE_KEY, &guild);
    Ok(guild)
}

// ── Guild raid completions (from Wynncraft leaderboards, cached 10 min) ──

const RAIDS_CACHE_KEY: &str = "seq_raid_completions";
const RAIDS_CACHE_TTL_MS: f64 = 10.0 * 60.0 * 1000.0; // 10 min

const GUILD_UUID: &str = "ee860b7c-9a1d-49cf-9f19-ab673ba0f23b";

const RAID_LEADERBOARDS: &[&str] = &[
    "namelessSrGuilds",
    "colossusSrGuilds",
    "orphionSrGuilds",
    "grootslangSrGuilds",
];

pub async fn fetch_guild_raid_completions() -> Result<u64, String> {
    if let Some(cached) = get_cached::<u64>(RAIDS_CACHE_KEY, RAIDS_CACHE_TTL_MS) {
        return Ok(cached);
    }

    let base = wynn_api_base();
    let mut total: u64 = 0;

    for lb in RAID_LEADERBOARDS {
        let url = format!("{base}/leaderboards/{lb}?resultLimit=1000");
        let resp = Request::get(&url)
            .send()
            .await
            .map_err(|e| format!("Network error ({lb}): {e}"))?;

        if !resp.ok() {
            continue;
        }

        let entries: std::collections::HashMap<String, serde_json::Value> = resp
            .json()
            .await
            .map_err(|e| format!("Parse error ({lb}): {e}"))?;

        for entry in entries.values() {
            if entry["uuid"].as_str() == Some(GUILD_UUID) {
                total += entry["metadata"]["completions"].as_u64().unwrap_or(0);
                break;
            }
        }
    }

    set_cached(RAIDS_CACHE_KEY, &total);
    Ok(total)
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
