use gloo_net::http::Request;
use sequoia_home_shared::items::{AspectSearchParams, ItemSearchParams, WynnAspect, WynnItemSummary};

pub async fn search_items(params: &ItemSearchParams) -> Result<Vec<WynnItemSummary>, String> {
    let mut parts: Vec<String> = Vec::new();

    macro_rules! add_param {
        ($key:expr, $val:expr) => {
            if let Some(ref v) = $val {
                parts.push(format!("{}={}", $key, v));
            }
        };
    }

    add_param!("name", params.name);
    add_param!("item_type", params.item_type);
    add_param!("sub_type", params.sub_type);
    add_param!("rarity", params.rarity);
    add_param!("level_min", params.level_min);
    add_param!("level_max", params.level_max);
    add_param!("limit", params.limit);
    add_param!("offset", params.offset);

    let url = format!("/api/items?{}", parts.join("&"));

    let resp = Request::get(&url)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.ok() {
        return Err(format!("Failed to search items: {}", resp.status()));
    }

    resp.json().await.map_err(|e| e.to_string())
}

pub async fn fetch_item(name: &str) -> Result<WynnItemSummary, String> {
    let resp = Request::get(&format!("/api/items/{name}"))
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if resp.status() == 404 {
        return Err("Item not found".to_string());
    }

    if !resp.ok() {
        return Err(format!("Failed to fetch item: {}", resp.status()));
    }

    resp.json().await.map_err(|e| e.to_string())
}

pub async fn fetch_aspects(params: &AspectSearchParams) -> Result<Vec<WynnAspect>, String> {
    let mut url = String::from("/api/aspects?");
    let mut first = true;

    if let Some(ref d) = params.dungeon {
        url.push_str(&format!("dungeon={d}"));
        first = false;
    }
    if let Some(ref r) = params.rarity {
        if !first { url.push('&'); }
        url.push_str(&format!("rarity={r}"));
    }

    let resp = Request::get(&url)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.ok() {
        return Err(format!("Failed to fetch aspects: {}", resp.status()));
    }

    resp.json().await.map_err(|e| e.to_string())
}
