use gloo_net::http::Request;
use gloo_storage::{LocalStorage, Storage};
use serde::{Deserialize, Serialize};

use super::types::GuildData;

/// In dev (trunk serve), requests go through the Trunk proxy to avoid Cloudflare browser blocks.
/// In production, they go directly to the API.
fn guild_url() -> &'static str {
    let host = web_sys::window()
        .and_then(|w| w.location().hostname().ok())
        .unwrap_or_default();
    if host == "localhost" || host == "127.0.0.1" {
        "/api/v3/guild/Sequoia"
    } else {
        "https://api.wynncraft.com/v3/guild/Sequoia"
    }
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

    let resp = Request::get(guild_url())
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
