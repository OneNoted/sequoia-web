use gloo_net::http::Request;
use sequoia_home_shared::items::{
    AspectSearchParams, ItemSearchParams, WynnAspect, WynnItemSummary,
};

pub async fn search_items(params: &ItemSearchParams) -> Result<Vec<WynnItemSummary>, String> {
    let url = build_items_search_url(params);

    let resp = Request::get(&url).send().await.map_err(|e| e.to_string())?;

    if !resp.ok() {
        return Err(format!("Failed to search items: {}", resp.status()));
    }

    resp.json().await.map_err(|e| e.to_string())
}

fn build_items_search_url(params: &ItemSearchParams) -> String {
    let mut query_params: Vec<(&str, String)> = Vec::new();

    macro_rules! add_param {
        ($key:expr, $val:expr) => {
            if let Some(ref v) = $val {
                query_params.push(($key, v.to_string()));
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

    if query_params.is_empty() {
        "/api/items".to_string()
    } else {
        let query = encode_query_params(&query_params);
        format!("/api/items?{query}")
    }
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
    let url = build_aspects_url(params);

    let resp = Request::get(&url).send().await.map_err(|e| e.to_string())?;

    if !resp.ok() {
        return Err(format!("Failed to fetch aspects: {}", resp.status()));
    }

    resp.json().await.map_err(|e| e.to_string())
}

fn build_aspects_url(params: &AspectSearchParams) -> String {
    let mut query_params: Vec<(&str, String)> = Vec::new();

    if let Some(ref dungeon) = params.dungeon {
        query_params.push(("dungeon", dungeon.clone()));
    }
    if let Some(ref rarity) = params.rarity {
        query_params.push(("rarity", rarity.clone()));
    }

    if query_params.is_empty() {
        "/api/aspects".to_string()
    } else {
        let query = encode_query_params(&query_params);
        format!("/api/aspects?{query}")
    }
}

fn encode_query_params(params: &[(&str, String)]) -> String {
    params
        .iter()
        .map(|(key, value)| {
            format!(
                "{}={}",
                encode_query_component(key),
                encode_query_component(value)
            )
        })
        .collect::<Vec<_>>()
        .join("&")
}

fn encode_query_component(input: &str) -> String {
    let mut encoded = String::with_capacity(input.len());

    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                encoded.push(byte as char)
            }
            b' ' => encoded.push('+'),
            _ => {
                encoded.push('%');
                encoded.push(char::from(HEX[(byte >> 4) as usize]));
                encoded.push(char::from(HEX[(byte & 0x0F) as usize]));
            }
        }
    }

    encoded
}

const HEX: &[u8; 16] = b"0123456789ABCDEF";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_items_search_url_includes_only_present_params() {
        let params = ItemSearchParams {
            name: Some("Cascade".to_string()),
            item_type: Some("weapon".to_string()),
            sub_type: None,
            rarity: Some("mythic".to_string()),
            level_min: Some(80),
            level_max: Some(105),
            limit: Some(25),
            offset: Some(50),
        };

        let url = build_items_search_url(&params);
        assert_eq!(
            url,
            "/api/items?name=Cascade&item_type=weapon&rarity=mythic&level_min=80&level_max=105&limit=25&offset=50"
        );
    }

    #[test]
    fn build_items_search_url_handles_empty_query() {
        let url = build_items_search_url(&ItemSearchParams::default());
        assert_eq!(url, "/api/items");
    }

    #[test]
    fn build_items_search_url_encodes_special_characters() {
        let params = ItemSearchParams {
            name: Some("A&B C".to_string()),
            item_type: Some("weapon".to_string()),
            sub_type: Some("wand/spear".to_string()),
            rarity: None,
            level_min: None,
            level_max: None,
            limit: None,
            offset: None,
        };

        let url = build_items_search_url(&params);
        assert_eq!(
            url,
            "/api/items?name=A%26B+C&item_type=weapon&sub_type=wand%2Fspear"
        );
    }

    #[test]
    fn build_aspects_url_handles_all_filter_combinations() {
        let both = build_aspects_url(&AspectSearchParams {
            dungeon: Some("TNA".to_string()),
            rarity: Some("Mythic".to_string()),
        });
        assert_eq!(both, "/api/aspects?dungeon=TNA&rarity=Mythic");

        let only_dungeon = build_aspects_url(&AspectSearchParams {
            dungeon: Some("NOL".to_string()),
            rarity: None,
        });
        assert_eq!(only_dungeon, "/api/aspects?dungeon=NOL");

        let only_rarity = build_aspects_url(&AspectSearchParams {
            dungeon: None,
            rarity: Some("Fabled".to_string()),
        });
        assert_eq!(only_rarity, "/api/aspects?rarity=Fabled");
    }

    #[test]
    fn encode_query_component_encodes_reserved_and_unicode_chars() {
        assert_eq!(encode_query_component("A&B C"), "A%26B+C");
        assert_eq!(encode_query_component("wand/spear"), "wand%2Fspear");
        assert_eq!(encode_query_component("M\u{00F6}bius"), "M%C3%B6bius");
    }
}
