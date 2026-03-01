use std::collections::HashMap;

use gloo_net::http::Request;
use gloo_storage::{LocalStorage, Storage};
use sequoia_home_shared::items::{WynnCraftingIngredient, WynnCraftingRecipe, WynnItemSummary};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const CACHE_KEY: &str = "sequoia_builder_items";
const WB_IDS_CACHE_KEY: &str = "sequoia_wb_ids";
const CRAFT_RECIPES_CACHE_KEY: &str = "sequoia_craft_recipes_v1";
const CRAFT_INGREDIENTS_CACHE_KEY: &str = "sequoia_craft_ingredients_v1";
const CACHE_TTL_SECS: i64 = 3600; // 1 hour
const WB_IDS_TTL_SECS: i64 = 86400; // 24 hours
const CRAFTING_TTL_SECS: i64 = 86400; // 24 hours

#[derive(Serialize, Deserialize)]
struct CachedItems {
    timestamp: i64,
    items: Vec<WynnItemSummary>,
}

#[derive(Serialize, Deserialize)]
struct CachedWbIds {
    timestamp: i64,
    id_to_name: HashMap<u16, String>,
    name_to_id: HashMap<String, u16>,
}

#[derive(Serialize, Deserialize)]
struct CachedCraftRecipes {
    timestamp: i64,
    recipes: Vec<WynnCraftingRecipe>,
}

#[derive(Serialize, Deserialize)]
struct CachedCraftIngredients {
    timestamp: i64,
    ingredients: Vec<WynnCraftingIngredient>,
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

/// Fetch WynnBuilder item ID mappings from their items.json.
/// Returns (wb_id -> name, name -> wb_id) hashmaps.
pub async fn fetch_wynnbuilder_ids() -> Result<(HashMap<u16, String>, HashMap<String, u16>), String>
{
    // Check cache
    if let Ok(cached) = LocalStorage::get::<CachedWbIds>(WB_IDS_CACHE_KEY) {
        let now = js_sys::Date::now() as i64 / 1000;
        if now - cached.timestamp < WB_IDS_TTL_SECS {
            return Ok((cached.id_to_name, cached.name_to_id));
        }
    }

    let resp = Request::get("https://wynnbuilder.github.io/data/2.1.6.0/items.json")
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.ok() {
        return Err(format!(
            "Failed to fetch WynnBuilder items: {}",
            resp.status()
        ));
    }

    let json: Value = resp.json().await.map_err(|e| e.to_string())?;

    let mut id_to_name = HashMap::new();
    let mut name_to_id = HashMap::new();

    if let Some(items) = json.get("items").and_then(|v| v.as_array()) {
        for item in items {
            let wb_id = item.get("id").and_then(|v| v.as_u64()).map(|v| v as u16);
            let name = item
                .get("name")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let display_name = item
                .get("displayName")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());

            if let (Some(id), Some(name)) = (wb_id, name) {
                // Use displayName as canonical (more likely to match our item DB)
                id_to_name.insert(id, display_name.clone().unwrap_or_else(|| name.clone()));
                name_to_id.insert(name.clone(), id);
                // Also index by displayName if it differs
                if let Some(ref dn) = display_name {
                    if dn != &name {
                        name_to_id.insert(dn.clone(), id);
                    }
                }
            }
        }
    }

    // Cache in localStorage
    let cached = CachedWbIds {
        timestamp: js_sys::Date::now() as i64 / 1000,
        id_to_name: id_to_name.clone(),
        name_to_id: name_to_id.clone(),
    };
    let _ = LocalStorage::set(WB_IDS_CACHE_KEY, &cached);

    Ok((id_to_name, name_to_id))
}

pub async fn fetch_crafting_recipes() -> Result<Vec<WynnCraftingRecipe>, String> {
    if let Ok(cached) = LocalStorage::get::<CachedCraftRecipes>(CRAFT_RECIPES_CACHE_KEY) {
        let now = js_sys::Date::now() as i64 / 1000;
        if now - cached.timestamp < CRAFTING_TTL_SECS {
            return Ok(cached.recipes);
        }
    }

    let resp = Request::get("/api/crafting/recipes")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.ok() {
        return Err(format!(
            "Failed to fetch crafting recipes: {}",
            resp.status()
        ));
    }
    let recipes: Vec<WynnCraftingRecipe> = resp.json().await.map_err(|e| e.to_string())?;

    let cached = CachedCraftRecipes {
        timestamp: js_sys::Date::now() as i64 / 1000,
        recipes: recipes.clone(),
    };
    let _ = LocalStorage::set(CRAFT_RECIPES_CACHE_KEY, &cached);

    Ok(recipes)
}

pub async fn fetch_crafting_ingredients() -> Result<Vec<WynnCraftingIngredient>, String> {
    if let Ok(cached) = LocalStorage::get::<CachedCraftIngredients>(CRAFT_INGREDIENTS_CACHE_KEY) {
        let now = js_sys::Date::now() as i64 / 1000;
        if now - cached.timestamp < CRAFTING_TTL_SECS {
            return Ok(cached.ingredients);
        }
    }

    let resp = Request::get("/api/crafting/ingredients")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.ok() {
        return Err(format!(
            "Failed to fetch crafting ingredients: {}",
            resp.status()
        ));
    }
    let ingredients: Vec<WynnCraftingIngredient> = resp.json().await.map_err(|e| e.to_string())?;

    let cached = CachedCraftIngredients {
        timestamp: js_sys::Date::now() as i64 / 1000,
        ingredients: ingredients.clone(),
    };
    let _ = LocalStorage::set(CRAFT_INGREDIENTS_CACHE_KEY, &cached);

    Ok(ingredients)
}
