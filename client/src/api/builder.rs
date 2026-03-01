use gloo_net::http::Request;
use gloo_storage::{LocalStorage, Storage};
use serde::{Deserialize, Serialize};
use sequoia_home_shared::items::WynnItemSummary;

const CACHE_KEY: &str = "sequoia_builder_items";
const CACHE_TTL_SECS: i64 = 3600; // 1 hour

#[derive(Serialize, Deserialize)]
struct CachedItems {
    timestamp: i64,
    items: Vec<WynnItemSummary>,
}

/// Fetch all items for the builder, using localStorage cache.
pub async fn fetch_all_items() -> Result<Vec<WynnItemSummary>, String> {
    // Check cache
    if let Ok(cached) = LocalStorage::get::<CachedItems>(CACHE_KEY) {
        let now = js_sys::Date::now() as i64 / 1000;
        if now - cached.timestamp < CACHE_TTL_SECS {
            return Ok(cached.items);
        }
    }

    // Fetch from server
    let resp = Request::get("/api/items/all")
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.ok() {
        return Err(format!("Failed to fetch items: {}", resp.status()));
    }

    let items: Vec<WynnItemSummary> = resp.json().await.map_err(|e| e.to_string())?;

    // Cache in localStorage
    let cached = CachedItems {
        timestamp: js_sys::Date::now() as i64 / 1000,
        items: items.clone(),
    };
    let _ = LocalStorage::set(CACHE_KEY, &cached);

    Ok(items)
}
