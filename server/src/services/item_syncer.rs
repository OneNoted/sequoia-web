use serde::Deserialize;
use sqlx::PgPool;
use std::collections::HashMap;
use std::time::Duration;

const ITEM_SYNC_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60); // 24 hours
const ASPECT_SYNC_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60); // 6 hours

pub async fn start_syncer(db: PgPool) {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .expect("Failed to build HTTP client");

    // Run both syncs immediately on startup, then on their respective intervals
    let db_items = db.clone();
    let client_items = client.clone();
    let items_handle = tokio::spawn(async move {
        loop {
            if let Err(e) = sync_items(&client_items, &db_items).await {
                tracing::error!("Item sync failed: {e}");
            }
            tokio::time::sleep(ITEM_SYNC_INTERVAL).await;
        }
    });

    let db_aspects = db.clone();
    let client_aspects = client.clone();
    let aspects_handle = tokio::spawn(async move {
        loop {
            if let Err(e) = sync_aspects(&client_aspects, &db_aspects).await {
                tracing::error!("Aspect sync failed: {e}");
            }
            tokio::time::sleep(ASPECT_SYNC_INTERVAL).await;
        }
    });

    // Wait on both (they loop forever)
    let _ = tokio::join!(items_handle, aspects_handle);
}

async fn sync_items(
    client: &reqwest::Client,
    db: &PgPool,
) -> Result<(), Box<dyn std::error::Error>> {
    tracing::info!("Syncing Wynncraft items...");

    let resp = client
        .post("https://api.wynncraft.com/v3/item/search?fullResult")
        .json(&serde_json::json!({"query": ""}))
        .send()
        .await?;

    if !resp.status().is_success() {
        return Err(format!("Wynncraft items API returned {}", resp.status()).into());
    }

    let items: HashMap<String, serde_json::Value> = resp.json().await?;
    tracing::info!("Fetched {} items from Wynncraft API", items.len());

    let mut success = 0u32;
    let mut failed = 0u32;

    for (name, data) in &items {
        let item_type = extract_item_type(data);
        let sub_type = extract_sub_type(data);
        let rarity = data["rarity"].as_str().map(|s| s.to_lowercase());
        let level = data["requirements"]
            .get("level")
            .and_then(|v| v.as_i64())
            .map(|v| v as i32)
            .unwrap_or(0);

        let result = sqlx::query(
            r#"
            INSERT INTO wynn_items (internal_name, item_type, sub_type, rarity, level, data, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, now())
            ON CONFLICT (internal_name) DO UPDATE SET
                item_type = EXCLUDED.item_type,
                sub_type = EXCLUDED.sub_type,
                rarity = EXCLUDED.rarity,
                level = EXCLUDED.level,
                data = EXCLUDED.data,
                updated_at = now()
            "#,
        )
        .bind(name)
        .bind(&item_type)
        .bind(&sub_type)
        .bind(&rarity)
        .bind(level)
        .bind(data)
        .execute(db)
        .await;

        match result {
            Ok(_) => success += 1,
            Err(e) => {
                tracing::warn!("Failed to upsert item {name}: {e}");
                failed += 1;
            }
        }
    }

    tracing::info!("Item sync complete: {success} upserted, {failed} failed");
    Ok(())
}

fn extract_item_type(data: &serde_json::Value) -> String {
    // The Wynncraft API uses different type fields
    if let Some(t) = data.get("type").and_then(|v| v.as_str()) {
        return t.to_lowercase();
    }
    if data.get("weaponType").is_some() {
        return "weapon".to_string();
    }
    if data.get("armourType").is_some() {
        return "armour".to_string();
    }
    if data.get("accessoryType").is_some() {
        return "accessory".to_string();
    }
    "unknown".to_string()
}

fn extract_sub_type(data: &serde_json::Value) -> Option<String> {
    // Try each specific type field
    for key in &["weaponType", "armourType", "accessoryType", "subType"] {
        if let Some(v) = data.get(*key).and_then(|v| v.as_str()) {
            return Some(v.to_lowercase());
        }
    }
    None
}

/// nori.fish aspect API response shape
#[derive(Deserialize)]
struct AspectResponse {
    #[serde(rename = "Loot")]
    loot: HashMap<String, HashMap<String, Vec<String>>>,
    #[serde(rename = "Icon", default)]
    icon: HashMap<String, String>,
}

async fn sync_aspects(
    client: &reqwest::Client,
    db: &PgPool,
) -> Result<(), Box<dyn std::error::Error>> {
    tracing::info!("Syncing raid aspects...");

    let resp = client.get("https://nori.fish/api/aspects").send().await?;

    if !resp.status().is_success() {
        return Err(format!("nori.fish aspects API returned {}", resp.status()).into());
    }

    let data: AspectResponse = resp.json().await?;

    let mut all_aspects: Vec<(String, String, String, Option<String>)> = Vec::new(); // (name, dungeon, rarity, icon)

    for (dungeon, rarities) in &data.loot {
        for (rarity, names) in rarities {
            for name in names {
                let icon = data.icon.get(name).cloned();
                all_aspects.push((name.clone(), dungeon.clone(), rarity.clone(), icon));
            }
        }
    }

    tracing::info!("Fetched {} aspects from nori.fish", all_aspects.len());

    // Upsert all aspects
    let mut success = 0u32;
    for (name, dungeon, rarity, icon) in &all_aspects {
        let result = sqlx::query(
            r#"
            INSERT INTO wynn_aspects (name, dungeon, rarity, icon, updated_at)
            VALUES ($1, $2, $3, $4, now())
            ON CONFLICT (name, dungeon) DO UPDATE SET
                rarity = EXCLUDED.rarity,
                icon = EXCLUDED.icon,
                updated_at = now()
            "#,
        )
        .bind(name)
        .bind(dungeon)
        .bind(rarity)
        .bind(icon)
        .execute(db)
        .await;

        if let Err(e) = result {
            tracing::warn!("Failed to upsert aspect {name}/{dungeon}: {e}");
        } else {
            success += 1;
        }
    }

    // Delete stale aspects not in current response
    let current_keys: Vec<(String, String)> = all_aspects
        .iter()
        .map(|(n, d, _, _)| (n.clone(), d.clone()))
        .collect();

    if !current_keys.is_empty() {
        // Build arrays for the NOT IN check
        let names: Vec<&str> = current_keys.iter().map(|(n, _)| n.as_str()).collect();
        let dungeons: Vec<&str> = current_keys.iter().map(|(_, d)| d.as_str()).collect();

        let deleted = sqlx::query(
            r#"
            DELETE FROM wynn_aspects
            WHERE NOT EXISTS (
                SELECT 1 FROM unnest($1::text[], $2::text[]) AS t(n, d)
                WHERE wynn_aspects.name = t.n AND wynn_aspects.dungeon = t.d
            )
            "#,
        )
        .bind(&names)
        .bind(&dungeons)
        .execute(db)
        .await;

        if let Ok(result) = deleted {
            let count = result.rows_affected();
            if count > 0 {
                tracing::info!("Removed {count} stale aspects");
            }
        }
    }

    tracing::info!("Aspect sync complete: {success} upserted");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn extract_item_type_prefers_explicit_type_field() {
        let data = json!({
            "type": "Tome",
            "weaponType": "bow",
            "armourType": "helmet",
            "accessoryType": "ring"
        });
        assert_eq!(extract_item_type(&data), "tome");
    }

    #[test]
    fn extract_item_type_uses_specific_fallback_fields() {
        assert_eq!(extract_item_type(&json!({"weaponType": "bow"})), "weapon");
        assert_eq!(
            extract_item_type(&json!({"armourType": "helmet"})),
            "armour"
        );
        assert_eq!(
            extract_item_type(&json!({"accessoryType": "ring"})),
            "accessory"
        );
    }

    #[test]
    fn extract_item_type_returns_unknown_when_no_type_data_exists() {
        assert_eq!(extract_item_type(&json!({})), "unknown");
    }

    #[test]
    fn extract_sub_type_checks_keys_in_expected_order() {
        let data = json!({
            "weaponType": "Bow",
            "armourType": "Helmet",
            "accessoryType": "Ring",
            "subType": "Other"
        });
        assert_eq!(extract_sub_type(&data), Some("bow".to_string()));
    }

    #[test]
    fn extract_sub_type_falls_back_to_sub_type_key() {
        let data = json!({"subType": "Special"});
        assert_eq!(extract_sub_type(&data), Some("special".to_string()));
    }

    #[test]
    fn extract_sub_type_returns_none_when_missing() {
        assert_eq!(extract_sub_type(&json!({})), None);
    }
}
