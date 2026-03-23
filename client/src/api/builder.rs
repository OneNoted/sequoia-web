use std::collections::HashMap;

use gloo_net::http::Request;
use gloo_storage::{LocalStorage, Storage};
use sequoia_home_shared::items::{
    WynnAbilityTreeNode, WynnBuilderAspect, WynnBuilderTome, WynnCraftingIngredient,
    WynnCraftingRecipe, WynnItemSet, WynnItemSummary, WynnMajorId, WynnWbItemMapEntry,
};
use serde::{Deserialize, Serialize};

const ITEMS_CACHE_KEY: &str = "sequoia_builder_items_v1";
const WB_MAP_CACHE_KEY: &str = "sequoia_wb_item_map_v2";
const WB_IDS_CACHE_KEY: &str = "sequoia_wb_ids_v3";
const CRAFT_RECIPES_CACHE_KEY: &str = "sequoia_craft_recipes_v2";
const CRAFT_INGREDIENTS_CACHE_KEY: &str = "sequoia_craft_ingredients_v2";
const TOMES_CACHE_KEY: &str = "sequoia_builder_tomes_v1";
const ASPECTS_CACHE_KEY: &str = "sequoia_builder_aspects_v1";
const ATREE_CACHE_KEY: &str = "sequoia_builder_atree_v1";
const SETS_CACHE_KEY: &str = "sequoia_builder_sets_v1";
const MAJIDS_CACHE_KEY: &str = "sequoia_builder_majids_v1";

const ITEMS_TTL_SECS: i64 = 3600; // 1 hour
const WB_DATA_TTL_SECS: i64 = 86400; // 24 hours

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

#[derive(Serialize, Deserialize)]
struct CachedTomes {
    timestamp: i64,
    tomes: Vec<WynnBuilderTome>,
}

#[derive(Serialize, Deserialize)]
struct CachedAspects {
    timestamp: i64,
    aspects: Vec<WynnBuilderAspect>,
}

#[derive(Serialize, Deserialize)]
struct CachedAtree {
    timestamp: i64,
    nodes: Vec<WynnAbilityTreeNode>,
}

#[derive(Serialize, Deserialize)]
struct CachedSets {
    timestamp: i64,
    sets: Vec<WynnItemSet>,
}

#[derive(Serialize, Deserialize)]
struct CachedMajIds {
    timestamp: i64,
    majids: Vec<WynnMajorId>,
}

#[derive(Serialize, Deserialize)]
struct CachedWbMap {
    timestamp: i64,
    records: Vec<WynnWbItemMapEntry>,
}

fn now_unix() -> i64 {
    js_sys::Date::now() as i64 / 1000
}

/// Fetch all items for the builder, using localStorage cache.
pub async fn fetch_all_items() -> Result<Vec<WynnItemSummary>, String> {
    if let Ok(cached) = LocalStorage::get::<CachedItems>(ITEMS_CACHE_KEY) {
        if now_unix() - cached.timestamp < ITEMS_TTL_SECS && !cached.items.is_empty() {
            return Ok(cached.items);
        }
    }

    let resp = Request::get("/api/items/all")
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.ok() {
        return Err(format!("Failed to fetch items: {}", resp.status()));
    }

    let items: Vec<WynnItemSummary> = resp.json().await.map_err(|e| e.to_string())?;

    let cached = CachedItems {
        timestamp: now_unix(),
        items: items.clone(),
    };
    if !items.is_empty() {
        let _ = LocalStorage::set(ITEMS_CACHE_KEY, &cached);
    }

    Ok(items)
}

pub async fn fetch_builder_wb_map() -> Result<Vec<WynnWbItemMapEntry>, String> {
    if let Ok(cached) = LocalStorage::get::<CachedWbMap>(WB_MAP_CACHE_KEY) {
        if now_unix() - cached.timestamp < WB_DATA_TTL_SECS && !cached.records.is_empty() {
            return Ok(cached.records);
        }
    }

    let resp = Request::get("/api/builder/wb-map")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.ok() {
        return Err(format!(
            "Failed to fetch WynnBuilder map: {}",
            resp.status()
        ));
    }

    let records: Vec<WynnWbItemMapEntry> = resp.json().await.map_err(|e| e.to_string())?;
    let cached = CachedWbMap {
        timestamp: now_unix(),
        records: records.clone(),
    };
    if !records.is_empty() {
        let _ = LocalStorage::set(WB_MAP_CACHE_KEY, &cached);
    }

    Ok(records)
}

/// Returns (wb_id -> name, name -> wb_id) hashmaps.
pub async fn fetch_wynnbuilder_ids() -> Result<(HashMap<u16, String>, HashMap<String, u16>), String>
{
    if let Ok(cached) = LocalStorage::get::<CachedWbIds>(WB_IDS_CACHE_KEY) {
        if now_unix() - cached.timestamp < WB_DATA_TTL_SECS && !cached.id_to_name.is_empty() {
            return Ok((cached.id_to_name, cached.name_to_id));
        }
    }

    let records = fetch_builder_wb_map().await?;

    let mut id_to_name = HashMap::new();
    let mut name_to_id = HashMap::new();

    for record in records {
        if !(0..=u16::MAX as i32).contains(&record.id) {
            continue;
        }
        let id = record.id as u16;
        let display = record
            .display_name
            .clone()
            .unwrap_or_else(|| record.name.clone());

        id_to_name.insert(id, display.clone());
        name_to_id.insert(record.name.clone(), id);
        name_to_id.insert(display, id);
    }

    let cached = CachedWbIds {
        timestamp: now_unix(),
        id_to_name: id_to_name.clone(),
        name_to_id: name_to_id.clone(),
    };
    if !id_to_name.is_empty() {
        let _ = LocalStorage::set(WB_IDS_CACHE_KEY, &cached);
    }

    Ok((id_to_name, name_to_id))
}

pub async fn fetch_crafting_recipes() -> Result<Vec<WynnCraftingRecipe>, String> {
    if let Ok(cached) = LocalStorage::get::<CachedCraftRecipes>(CRAFT_RECIPES_CACHE_KEY) {
        if now_unix() - cached.timestamp < WB_DATA_TTL_SECS && !cached.recipes.is_empty() {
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
        timestamp: now_unix(),
        recipes: recipes.clone(),
    };
    if !recipes.is_empty() {
        let _ = LocalStorage::set(CRAFT_RECIPES_CACHE_KEY, &cached);
    }

    Ok(recipes)
}

pub async fn fetch_crafting_ingredients() -> Result<Vec<WynnCraftingIngredient>, String> {
    if let Ok(cached) = LocalStorage::get::<CachedCraftIngredients>(CRAFT_INGREDIENTS_CACHE_KEY) {
        if now_unix() - cached.timestamp < WB_DATA_TTL_SECS && !cached.ingredients.is_empty() {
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
        timestamp: now_unix(),
        ingredients: ingredients.clone(),
    };
    if !ingredients.is_empty() {
        let _ = LocalStorage::set(CRAFT_INGREDIENTS_CACHE_KEY, &cached);
    }

    Ok(ingredients)
}

pub async fn fetch_builder_tomes() -> Result<Vec<WynnBuilderTome>, String> {
    if let Ok(cached) = LocalStorage::get::<CachedTomes>(TOMES_CACHE_KEY) {
        if now_unix() - cached.timestamp < WB_DATA_TTL_SECS && !cached.tomes.is_empty() {
            return Ok(cached.tomes);
        }
    }

    let resp = Request::get("/api/builder/tomes")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.ok() {
        return Err(format!("Failed to fetch builder tomes: {}", resp.status()));
    }
    let tomes: Vec<WynnBuilderTome> = resp.json().await.map_err(|e| e.to_string())?;

    let cached = CachedTomes {
        timestamp: now_unix(),
        tomes: tomes.clone(),
    };
    if !tomes.is_empty() {
        let _ = LocalStorage::set(TOMES_CACHE_KEY, &cached);
    }

    Ok(tomes)
}

pub async fn fetch_builder_aspects() -> Result<Vec<WynnBuilderAspect>, String> {
    if let Ok(cached) = LocalStorage::get::<CachedAspects>(ASPECTS_CACHE_KEY) {
        if now_unix() - cached.timestamp < WB_DATA_TTL_SECS && !cached.aspects.is_empty() {
            return Ok(cached.aspects);
        }
    }

    let resp = Request::get("/api/builder/aspects")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.ok() {
        return Err(format!(
            "Failed to fetch builder aspects: {}",
            resp.status()
        ));
    }
    let aspects: Vec<WynnBuilderAspect> = resp.json().await.map_err(|e| e.to_string())?;

    let cached = CachedAspects {
        timestamp: now_unix(),
        aspects: aspects.clone(),
    };
    if !aspects.is_empty() {
        let _ = LocalStorage::set(ASPECTS_CACHE_KEY, &cached);
    }

    Ok(aspects)
}

pub async fn fetch_builder_atree() -> Result<Vec<WynnAbilityTreeNode>, String> {
    if let Ok(cached) = LocalStorage::get::<CachedAtree>(ATREE_CACHE_KEY) {
        if now_unix() - cached.timestamp < WB_DATA_TTL_SECS && !cached.nodes.is_empty() {
            return Ok(cached.nodes);
        }
    }

    let resp = Request::get("/api/builder/atree")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.ok() {
        return Err(format!(
            "Failed to fetch ability tree data: {}",
            resp.status()
        ));
    }
    let nodes: Vec<WynnAbilityTreeNode> = resp.json().await.map_err(|e| e.to_string())?;

    let cached = CachedAtree {
        timestamp: now_unix(),
        nodes: nodes.clone(),
    };
    if !nodes.is_empty() {
        let _ = LocalStorage::set(ATREE_CACHE_KEY, &cached);
    }

    Ok(nodes)
}

pub async fn fetch_builder_sets() -> Result<Vec<WynnItemSet>, String> {
    if let Ok(cached) = LocalStorage::get::<CachedSets>(SETS_CACHE_KEY) {
        if now_unix() - cached.timestamp < WB_DATA_TTL_SECS {
            return Ok(cached.sets);
        }
    }

    let resp = Request::get("/api/builder/sets")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.ok() {
        return Err(format!("Failed to fetch set data: {}", resp.status()));
    }
    let sets: Vec<WynnItemSet> = resp.json().await.map_err(|e| e.to_string())?;

    let cached = CachedSets {
        timestamp: now_unix(),
        sets: sets.clone(),
    };
    let _ = LocalStorage::set(SETS_CACHE_KEY, &cached);

    Ok(sets)
}

pub async fn fetch_builder_majids() -> Result<Vec<WynnMajorId>, String> {
    if let Ok(cached) = LocalStorage::get::<CachedMajIds>(MAJIDS_CACHE_KEY) {
        if now_unix() - cached.timestamp < WB_DATA_TTL_SECS && !cached.majids.is_empty() {
            return Ok(cached.majids);
        }
    }

    let resp = Request::get("/api/builder/majids")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.ok() {
        return Err(format!("Failed to fetch major-id data: {}", resp.status()));
    }
    let majids: Vec<WynnMajorId> = resp.json().await.map_err(|e| e.to_string())?;

    let cached = CachedMajIds {
        timestamp: now_unix(),
        majids: majids.clone(),
    };
    if !majids.is_empty() {
        let _ = LocalStorage::set(MAJIDS_CACHE_KEY, &cached);
    }

    Ok(majids)
}
