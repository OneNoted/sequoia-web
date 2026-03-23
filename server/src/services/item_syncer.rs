use serde::Deserialize;
use sqlx::PgPool;
use std::collections::HashMap;
use std::time::Duration;

use sequoia_home_shared::items::{WynnCraftingIngredient, WynnCraftingRecipe};

const ITEM_SYNC_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60); // 24 hours
const ASPECT_SYNC_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60); // 6 hours
const BUILDER_DATA_SYNC_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60); // 24 hours
const WB_DATA_VERSION: &str = "2.1.6.0";

pub async fn start_syncer(db: PgPool) {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .expect("Failed to build HTTP client");

    // Run all syncers immediately on startup, then on their respective intervals.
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

    let db_builder = db.clone();
    let client_builder = client.clone();
    let builder_handle = tokio::spawn(async move {
        loop {
            if let Err(e) = sync_wynnbuilder_datasets(&client_builder, &db_builder).await {
                tracing::error!("WynnBuilder dataset sync failed: {e}");
            }
            tokio::time::sleep(BUILDER_DATA_SYNC_INTERVAL).await;
        }
    });

    // Wait on all handles (they loop forever).
    let _ = tokio::join!(items_handle, aspects_handle, builder_handle);
}

async fn sync_items(
    client: &reqwest::Client,
    db: &PgPool,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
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
    // The Wynncraft API uses different type fields.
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
    // Try each specific type field.
    for key in &["weaponType", "armourType", "accessoryType", "subType"] {
        if let Some(v) = data.get(*key).and_then(|v| v.as_str()) {
            return Some(v.to_lowercase());
        }
    }
    None
}

/// nori.fish aspect API response shape.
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
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    tracing::info!("Syncing raid aspects...");

    let resp = client.get("https://nori.fish/api/aspects").send().await?;

    if !resp.status().is_success() {
        return Err(format!("nori.fish aspects API returned {}", resp.status()).into());
    }

    let data: AspectResponse = resp.json().await?;

    let mut all_aspects: Vec<(String, String, String, Option<String>)> = Vec::new();

    for (dungeon, rarities) in &data.loot {
        for (rarity, names) in rarities {
            for name in names {
                let icon = data.icon.get(name).cloned();
                all_aspects.push((name.clone(), dungeon.clone(), rarity.clone(), icon));
            }
        }
    }

    tracing::info!("Fetched {} aspects from nori.fish", all_aspects.len());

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

    let current_keys: Vec<(String, String)> = all_aspects
        .iter()
        .map(|(n, d, _, _)| (n.clone(), d.clone()))
        .collect();

    if !current_keys.is_empty() {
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

#[derive(Deserialize)]
struct RecipesPayload {
    recipes: Vec<WynnCraftingRecipe>,
}

#[derive(Deserialize)]
struct TomesPayload {
    tomes: Vec<serde_json::Value>,
}

async fn sync_wynnbuilder_datasets(
    client: &reqwest::Client,
    db: &PgPool,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    tracing::info!("Syncing WynnBuilder datasets (v{})...", WB_DATA_VERSION);
    let mut synced_groups = 0u32;
    let mut failures: Vec<String> = Vec::new();

    match fetch_json::<RecipesPayload>(client, wb_data_url("recipes.json").as_str()).await {
        Ok(payload) => match upsert_recipes(db, &payload.recipes).await {
            Ok(count) => {
                synced_groups += 1;
                tracing::info!("Synced {count} crafting recipes");
            }
            Err(e) => failures.push(format!("recipes upsert failed: {e}")),
        },
        Err(e) => failures.push(format!("recipes fetch failed: {e}")),
    }

    match fetch_json::<Vec<WynnCraftingIngredient>>(client, wb_data_url("ingreds.json").as_str())
        .await
    {
        Ok(payload) => match upsert_ingredients(db, &payload).await {
            Ok(count) => {
                synced_groups += 1;
                tracing::info!("Synced {count} crafting ingredients");
            }
            Err(e) => failures.push(format!("ingredients upsert failed: {e}")),
        },
        Err(e) => failures.push(format!("ingredients fetch failed: {e}")),
    }

    match fetch_json::<TomesPayload>(client, wb_data_url("tomes.json").as_str()).await {
        Ok(payload) => match upsert_tomes(db, &payload.tomes).await {
            Ok(count) => {
                synced_groups += 1;
                tracing::info!("Synced {count} tomes");
            }
            Err(e) => failures.push(format!("tomes upsert failed: {e}")),
        },
        Err(e) => failures.push(format!("tomes fetch failed: {e}")),
    }

    match fetch_json::<serde_json::Value>(client, wb_data_url("aspects.json").as_str()).await {
        Ok(payload) => match upsert_builder_aspects(db, &payload).await {
            Ok(count) => {
                synced_groups += 1;
                tracing::info!("Synced {count} builder aspects");
            }
            Err(e) => failures.push(format!("builder aspects upsert failed: {e}")),
        },
        Err(e) => failures.push(format!("builder aspects fetch failed: {e}")),
    }

    match fetch_json::<serde_json::Value>(client, wb_data_url("atree.json").as_str()).await {
        Ok(payload) => match upsert_atree(db, &payload).await {
            Ok(count) => {
                synced_groups += 1;
                tracing::info!("Synced {count} ability tree nodes");
            }
            Err(e) => failures.push(format!("ability tree upsert failed: {e}")),
        },
        Err(e) => failures.push(format!("ability tree fetch failed: {e}")),
    }

    let sets_payload =
        match fetch_json::<serde_json::Value>(client, wb_data_url("sets.json").as_str()).await {
            Ok(value) => value,
            Err(e) => {
                tracing::warn!("Failed to fetch sets.json, defaulting to empty set list: {e}");
                serde_json::json!({})
            }
        };
    match upsert_sets(db, &sets_payload).await {
        Ok(count) => {
            synced_groups += 1;
            tracing::info!("Synced {count} sets");
        }
        Err(e) => failures.push(format!("sets upsert failed: {e}")),
    }

    match fetch_json::<serde_json::Value>(client, wb_data_url("majid.json").as_str()).await {
        Ok(payload) => match upsert_majids(db, &payload).await {
            Ok(count) => {
                synced_groups += 1;
                tracing::info!("Synced {count} major-id records");
            }
            Err(e) => failures.push(format!("major-id upsert failed: {e}")),
        },
        Err(e) => failures.push(format!("major-id fetch failed: {e}")),
    }

    match fetch_json::<serde_json::Value>(client, wb_data_url("items.json").as_str()).await {
        Ok(payload) => match upsert_wb_item_map(db, &payload).await {
            Ok(count) => {
                synced_groups += 1;
                tracing::info!("Synced {count} WB item map records");
            }
            Err(e) => failures.push(format!("WB item map upsert failed: {e}")),
        },
        Err(e) => failures.push(format!("WB item map fetch failed: {e}")),
    }

    if !failures.is_empty() {
        tracing::warn!(
            "WynnBuilder dataset sync completed with {} issue(s): {}",
            failures.len(),
            failures.join(" | ")
        );
    }

    if synced_groups == 0 {
        return Err("all WynnBuilder dataset sync operations failed".into());
    }

    Ok(())
}

async fn fetch_json<T: for<'de> Deserialize<'de>>(
    client: &reqwest::Client,
    url: &str,
) -> Result<T, Box<dyn std::error::Error + Send + Sync>> {
    let resp = client.get(url).send().await?;
    if !resp.status().is_success() {
        return Err(format!("{} returned {}", url, resp.status()).into());
    }
    Ok(resp.json().await?)
}

fn wb_data_url(file: &str) -> String {
    format!("https://wynnbuilder.github.io/data/{WB_DATA_VERSION}/{file}")
}

async fn upsert_recipes(
    db: &PgPool,
    recipes: &[WynnCraftingRecipe],
) -> Result<u32, Box<dyn std::error::Error + Send + Sync>> {
    let mut success = 0u32;
    for recipe in recipes {
        let result = sqlx::query(
            r#"
            INSERT INTO wynn_crafting_recipes
                (id, name, recipe_type, skill, level_min, level_max, data, updated_at)
            VALUES
                ($1, $2, $3, $4, $5, $6, $7, now())
            ON CONFLICT (id) DO UPDATE SET
                name = EXCLUDED.name,
                recipe_type = EXCLUDED.recipe_type,
                skill = EXCLUDED.skill,
                level_min = EXCLUDED.level_min,
                level_max = EXCLUDED.level_max,
                data = EXCLUDED.data,
                updated_at = now()
            "#,
        )
        .bind(recipe.id as i32)
        .bind(&recipe.name)
        .bind(&recipe.recipe_type)
        .bind(&recipe.skill)
        .bind(recipe.level.minimum)
        .bind(recipe.level.maximum)
        .bind(serde_json::to_value(recipe)?)
        .execute(db)
        .await;

        if let Err(e) = result {
            tracing::warn!("Failed to upsert crafting recipe {}: {e}", recipe.id);
        } else {
            success += 1;
        }
    }

    let recipe_ids: Vec<i32> = recipes.iter().map(|r| r.id as i32).collect();
    if !recipe_ids.is_empty() {
        let _ = sqlx::query("DELETE FROM wynn_crafting_recipes WHERE id <> ALL($1::int[])")
            .bind(&recipe_ids)
            .execute(db)
            .await;
    } else {
        let _ = sqlx::query("DELETE FROM wynn_crafting_recipes")
            .execute(db)
            .await;
    }

    Ok(success)
}

async fn upsert_ingredients(
    db: &PgPool,
    ingredients: &[WynnCraftingIngredient],
) -> Result<u32, Box<dyn std::error::Error + Send + Sync>> {
    let mut success = 0u32;
    for ing in ingredients {
        let result = sqlx::query(
            r#"
            INSERT INTO wynn_crafting_ingredients
                (id, name, level, data, updated_at)
            VALUES
                ($1, $2, $3, $4, now())
            ON CONFLICT (id) DO UPDATE SET
                name = EXCLUDED.name,
                level = EXCLUDED.level,
                data = EXCLUDED.data,
                updated_at = now()
            "#,
        )
        .bind(ing.id as i32)
        .bind(&ing.name)
        .bind(ing.level)
        .bind(serde_json::to_value(ing)?)
        .execute(db)
        .await;

        if let Err(e) = result {
            tracing::warn!("Failed to upsert crafting ingredient {}: {e}", ing.id);
        } else {
            success += 1;
        }
    }

    let ingredient_ids: Vec<i32> = ingredients.iter().map(|i| i.id as i32).collect();
    if !ingredient_ids.is_empty() {
        let _ = sqlx::query("DELETE FROM wynn_crafting_ingredients WHERE id <> ALL($1::int[])")
            .bind(&ingredient_ids)
            .execute(db)
            .await;
    } else {
        let _ = sqlx::query("DELETE FROM wynn_crafting_ingredients")
            .execute(db)
            .await;
    }

    Ok(success)
}

async fn upsert_tomes(
    db: &PgPool,
    tomes: &[serde_json::Value],
) -> Result<u32, Box<dyn std::error::Error + Send + Sync>> {
    let mut success = 0u32;
    let mut ids = Vec::with_capacity(tomes.len());

    for tome in tomes {
        let id = tome.get("id").and_then(|v| v.as_i64()).unwrap_or(-1) as i32;
        if id < 0 {
            continue;
        }

        let name = extract_name(tome);
        let tome_type = tome
            .get("type")
            .and_then(|v| v.as_str())
            .map(ToOwned::to_owned);
        let tier = tome
            .get("tier")
            .and_then(|v| v.as_str())
            .map(ToOwned::to_owned);
        let level = tome.get("lvl").and_then(|v| v.as_i64()).unwrap_or(0) as i32;

        let result = sqlx::query(
            r#"
            INSERT INTO wynn_tomes (id, name, tome_type, tier, level, data, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, now())
            ON CONFLICT (id) DO UPDATE SET
                name = EXCLUDED.name,
                tome_type = EXCLUDED.tome_type,
                tier = EXCLUDED.tier,
                level = EXCLUDED.level,
                data = EXCLUDED.data,
                updated_at = now()
            "#,
        )
        .bind(id)
        .bind(&name)
        .bind(&tome_type)
        .bind(&tier)
        .bind(level)
        .bind(tome)
        .execute(db)
        .await;

        if let Err(e) = result {
            tracing::warn!("Failed to upsert tome {name} ({id}): {e}");
        } else {
            success += 1;
            ids.push(id);
        }
    }

    if !ids.is_empty() {
        let _ = sqlx::query("DELETE FROM wynn_tomes WHERE id <> ALL($1::int[])")
            .bind(&ids)
            .execute(db)
            .await;
    } else {
        let _ = sqlx::query("DELETE FROM wynn_tomes").execute(db).await;
    }

    Ok(success)
}

async fn upsert_builder_aspects(
    db: &PgPool,
    aspects: &serde_json::Value,
) -> Result<u32, Box<dyn std::error::Error + Send + Sync>> {
    let mut success = 0u32;
    let mut class_names = Vec::new();
    let mut ids = Vec::new();

    let Some(classes) = aspects.as_object() else {
        return Ok(0);
    };

    for (class_name, entries) in classes {
        let Some(entries) = entries.as_array() else {
            continue;
        };

        for entry in entries {
            let id = entry.get("id").and_then(|v| v.as_i64()).unwrap_or(-1) as i32;
            if id < 0 {
                continue;
            }

            let name = extract_name(entry);
            let tier = entry
                .get("tier")
                .and_then(|v| v.as_str())
                .map(ToOwned::to_owned);
            let level = aspect_level(entry);

            let result = sqlx::query(
                r#"
                INSERT INTO wynn_builder_aspects
                    (class_name, id, name, tier, level, data, updated_at)
                VALUES
                    ($1, $2, $3, $4, $5, $6, now())
                ON CONFLICT (class_name, id) DO UPDATE SET
                    name = EXCLUDED.name,
                    tier = EXCLUDED.tier,
                    level = EXCLUDED.level,
                    data = EXCLUDED.data,
                    updated_at = now()
                "#,
            )
            .bind(class_name)
            .bind(id)
            .bind(&name)
            .bind(&tier)
            .bind(level)
            .bind(entry)
            .execute(db)
            .await;

            if let Err(e) = result {
                tracing::warn!("Failed to upsert builder aspect {class_name}/{id}: {e}");
            } else {
                success += 1;
                class_names.push(class_name.clone());
                ids.push(id);
            }
        }
    }

    if !ids.is_empty() {
        let _ = sqlx::query(
            r#"
            DELETE FROM wynn_builder_aspects a
            WHERE NOT EXISTS (
                SELECT 1 FROM unnest($1::text[], $2::int[]) AS t(class_name, id)
                WHERE a.class_name = t.class_name AND a.id = t.id
            )
            "#,
        )
        .bind(&class_names)
        .bind(&ids)
        .execute(db)
        .await;
    } else {
        let _ = sqlx::query("DELETE FROM wynn_builder_aspects")
            .execute(db)
            .await;
    }

    Ok(success)
}

async fn upsert_atree(
    db: &PgPool,
    atree: &serde_json::Value,
) -> Result<u32, Box<dyn std::error::Error + Send + Sync>> {
    let mut success = 0u32;
    let mut class_names = Vec::new();
    let mut ids = Vec::new();

    let Some(classes) = atree.as_object() else {
        return Ok(0);
    };

    for (class_name, nodes) in classes {
        let Some(nodes) = nodes.as_array() else {
            continue;
        };

        for node in nodes {
            let id = node.get("id").and_then(|v| v.as_i64()).unwrap_or(-1) as i32;
            if id < 0 {
                continue;
            }
            let name = node
                .get("display_name")
                .and_then(|v| v.as_str())
                .or_else(|| node.get("name").and_then(|v| v.as_str()))
                .unwrap_or("Unnamed Node")
                .to_string();
            let level = node.get("level").and_then(|v| v.as_i64()).unwrap_or(0) as i32;

            let result = sqlx::query(
                r#"
                INSERT INTO wynn_atree (class_name, id, name, level, data, updated_at)
                VALUES ($1, $2, $3, $4, $5, now())
                ON CONFLICT (class_name, id) DO UPDATE SET
                    name = EXCLUDED.name,
                    level = EXCLUDED.level,
                    data = EXCLUDED.data,
                    updated_at = now()
                "#,
            )
            .bind(class_name)
            .bind(id)
            .bind(&name)
            .bind(level)
            .bind(node)
            .execute(db)
            .await;

            if let Err(e) = result {
                tracing::warn!("Failed to upsert atree node {class_name}/{id}: {e}");
            } else {
                success += 1;
                class_names.push(class_name.clone());
                ids.push(id);
            }
        }
    }

    if !ids.is_empty() {
        let _ = sqlx::query(
            r#"
            DELETE FROM wynn_atree a
            WHERE NOT EXISTS (
                SELECT 1 FROM unnest($1::text[], $2::int[]) AS t(class_name, id)
                WHERE a.class_name = t.class_name AND a.id = t.id
            )
            "#,
        )
        .bind(&class_names)
        .bind(&ids)
        .execute(db)
        .await;
    } else {
        let _ = sqlx::query("DELETE FROM wynn_atree").execute(db).await;
    }

    Ok(success)
}

async fn upsert_sets(
    db: &PgPool,
    sets: &serde_json::Value,
) -> Result<u32, Box<dyn std::error::Error + Send + Sync>> {
    let mut success = 0u32;
    let mut set_names = Vec::new();

    let Some(sets_obj) = sets.as_object() else {
        return Ok(0);
    };

    for (name, payload) in sets_obj {
        let item_count = payload
            .get("items")
            .and_then(|v| v.as_array())
            .map(|v| v.len() as i32)
            .unwrap_or(0);
        let level = payload.get("level").and_then(|v| v.as_i64()).unwrap_or(0) as i32;

        let result = sqlx::query(
            r#"
            INSERT INTO wynn_sets (name, level, item_count, data, updated_at)
            VALUES ($1, $2, $3, $4, now())
            ON CONFLICT (name) DO UPDATE SET
                level = EXCLUDED.level,
                item_count = EXCLUDED.item_count,
                data = EXCLUDED.data,
                updated_at = now()
            "#,
        )
        .bind(name)
        .bind(level)
        .bind(item_count)
        .bind(payload)
        .execute(db)
        .await;

        if let Err(e) = result {
            tracing::warn!("Failed to upsert set {name}: {e}");
        } else {
            success += 1;
            set_names.push(name.clone());
        }
    }

    if !set_names.is_empty() {
        let _ = sqlx::query("DELETE FROM wynn_sets WHERE name <> ALL($1::text[])")
            .bind(&set_names)
            .execute(db)
            .await;
    } else {
        let _ = sqlx::query("DELETE FROM wynn_sets").execute(db).await;
    }

    Ok(success)
}

async fn upsert_majids(
    db: &PgPool,
    majids: &serde_json::Value,
) -> Result<u32, Box<dyn std::error::Error + Send + Sync>> {
    let mut success = 0u32;
    let mut keys = Vec::new();

    let Some(majid_obj) = majids.as_object() else {
        return Ok(0);
    };

    for (key, payload) in majid_obj {
        let name = payload
            .get("displayName")
            .and_then(|v| v.as_str())
            .unwrap_or(key)
            .to_string();
        let class_name = payload
            .get("abilities")
            .and_then(|v| v.as_array())
            .and_then(|arr| arr.first())
            .and_then(|abil| abil.get("class"))
            .and_then(|v| v.as_str())
            .map(ToOwned::to_owned);
        let level = payload.get("level").and_then(|v| v.as_i64()).unwrap_or(0) as i32;

        let result = sqlx::query(
            r#"
            INSERT INTO wynn_majids (key, name, class_name, level, data, updated_at)
            VALUES ($1, $2, $3, $4, $5, now())
            ON CONFLICT (key) DO UPDATE SET
                name = EXCLUDED.name,
                class_name = EXCLUDED.class_name,
                level = EXCLUDED.level,
                data = EXCLUDED.data,
                updated_at = now()
            "#,
        )
        .bind(key)
        .bind(&name)
        .bind(&class_name)
        .bind(level)
        .bind(payload)
        .execute(db)
        .await;

        if let Err(e) = result {
            tracing::warn!("Failed to upsert major-id {key}: {e}");
        } else {
            success += 1;
            keys.push(key.clone());
        }
    }

    if !keys.is_empty() {
        let _ = sqlx::query("DELETE FROM wynn_majids WHERE key <> ALL($1::text[])")
            .bind(&keys)
            .execute(db)
            .await;
    } else {
        let _ = sqlx::query("DELETE FROM wynn_majids").execute(db).await;
    }

    Ok(success)
}

async fn upsert_wb_item_map(
    db: &PgPool,
    wb_items: &serde_json::Value,
) -> Result<u32, Box<dyn std::error::Error + Send + Sync>> {
    let items = wb_items
        .get("items")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let mut success = 0u32;
    let mut ids = Vec::with_capacity(items.len());

    for payload in items {
        let id = payload.get("id").and_then(|v| v.as_i64()).unwrap_or(-1) as i32;
        if id < 0 {
            continue;
        }

        let name = payload
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        if name.is_empty() {
            continue;
        }

        let display_name = payload
            .get("displayName")
            .and_then(|v| v.as_str())
            .map(ToOwned::to_owned);
        let item_type = payload
            .get("type")
            .and_then(|v| v.as_str())
            .map(ToOwned::to_owned);
        let level = payload.get("lvl").and_then(|v| v.as_i64()).unwrap_or(0) as i32;

        let result = sqlx::query(
            r#"
            INSERT INTO wynn_wb_item_map (id, name, display_name, item_type, level, data, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, now())
            ON CONFLICT (id) DO UPDATE SET
                name = EXCLUDED.name,
                display_name = EXCLUDED.display_name,
                item_type = EXCLUDED.item_type,
                level = EXCLUDED.level,
                data = EXCLUDED.data,
                updated_at = now()
            "#,
        )
        .bind(id)
        .bind(&name)
        .bind(&display_name)
        .bind(&item_type)
        .bind(level)
        .bind(&payload)
        .execute(db)
        .await;

        if let Err(e) = result {
            tracing::warn!("Failed to upsert wb-map record {} ({id}): {e}", name);
        } else {
            success += 1;
            ids.push(id);
        }
    }

    if !ids.is_empty() {
        let _ = sqlx::query("DELETE FROM wynn_wb_item_map WHERE id <> ALL($1::int[])")
            .bind(&ids)
            .execute(db)
            .await;
    } else {
        let _ = sqlx::query("DELETE FROM wynn_wb_item_map")
            .execute(db)
            .await;
    }

    Ok(success)
}

fn extract_name(value: &serde_json::Value) -> String {
    value
        .get("displayName")
        .and_then(|v| v.as_str())
        .or_else(|| value.get("name").and_then(|v| v.as_str()))
        .unwrap_or("Unknown")
        .to_string()
}

fn aspect_level(value: &serde_json::Value) -> i32 {
    value
        .get("tiers")
        .and_then(|v| v.as_array())
        .map(|tiers| {
            tiers
                .iter()
                .filter_map(|tier| tier.get("threshold").and_then(|v| v.as_i64()))
                .max()
                .unwrap_or(0) as i32
        })
        .unwrap_or(0)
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

    #[test]
    fn extract_name_prefers_display_name() {
        let data = json!({"displayName": "Shown", "name": "Internal"});
        assert_eq!(extract_name(&data), "Shown");
    }

    #[test]
    fn aspect_level_uses_max_threshold() {
        let data = json!({
            "tiers": [
                {"threshold": 1},
                {"threshold": 15},
                {"threshold": 75}
            ]
        });
        assert_eq!(aspect_level(&data), 75);
    }
}
