use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use serde::Deserialize;

use sequoia_home_shared::items::{
    AspectSearchParams, ItemSearchParams, WynnAbilityTreeNode, WynnAspect, WynnBuilderAspect,
    WynnBuilderTome, WynnCraftingIngredient, WynnCraftingRecipe, WynnItemSet, WynnItemSummary,
    WynnMajorId, WynnWbItemMapEntry,
};

use crate::state::AppState;

const WB_DATA_VERSION: &str = "2.1.6.0";
const WB_EXPECTED_RECIPES_COUNT: usize = 630;
const WB_EXPECTED_INGREDIENTS_COUNT: usize = 853;

#[derive(Deserialize)]
struct RecipesPayload {
    recipes: Vec<WynnCraftingRecipe>,
}

fn wb_data_url(file: &str) -> String {
    format!("https://wynnbuilder.github.io/data/{WB_DATA_VERSION}/{file}")
}

async fn fetch_upstream_crafting_recipes() -> Result<Vec<WynnCraftingRecipe>, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .get(wb_data_url("recipes.json"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!(
            "recipes upstream request failed with status {}",
            resp.status()
        ));
    }
    let payload: RecipesPayload = resp.json().await.map_err(|e| e.to_string())?;
    Ok(payload.recipes)
}

async fn fetch_upstream_crafting_ingredients() -> Result<Vec<WynnCraftingIngredient>, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .get(wb_data_url("ingreds.json"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!(
            "ingredients upstream request failed with status {}",
            resp.status()
        ));
    }
    resp.json().await.map_err(|e| e.to_string())
}

fn should_use_upstream_fallback(
    total_rows: usize,
    parsed_rows: usize,
    expected_count_floor: usize,
) -> bool {
    parsed_rows == 0 || parsed_rows < total_rows || parsed_rows < expected_count_floor
}

#[derive(sqlx::FromRow)]
struct ItemRow {
    internal_name: String,
    item_type: String,
    sub_type: Option<String>,
    rarity: Option<String>,
    level: Option<i32>,
    data: serde_json::Value,
}

impl From<ItemRow> for WynnItemSummary {
    fn from(row: ItemRow) -> Self {
        Self {
            internal_name: row.internal_name,
            item_type: row.item_type,
            sub_type: row.sub_type,
            rarity: row.rarity,
            level: row.level,
            data: row.data,
        }
    }
}

pub async fn search_items(
    State(state): State<AppState>,
    Query(params): Query<ItemSearchParams>,
) -> Result<Json<Vec<WynnItemSummary>>, StatusCode> {
    let limit = params.limit.unwrap_or(100).min(500);
    let offset = params.offset.unwrap_or(0);

    let rows: Vec<ItemRow> = sqlx::query_as(
        r#"
        SELECT internal_name, item_type, sub_type, rarity, level, data
        FROM wynn_items
        WHERE ($1::text IS NULL OR lower(internal_name) LIKE '%' || lower($1) || '%')
          AND ($2::text IS NULL OR item_type = $2)
          AND ($3::text IS NULL OR sub_type = $3)
          AND ($4::text IS NULL OR rarity = $4)
          AND ($5::int IS NULL OR level >= $5)
          AND ($6::int IS NULL OR level <= $6)
        ORDER BY level DESC, internal_name
        LIMIT $7 OFFSET $8
        "#,
    )
    .bind(&params.name)
    .bind(&params.item_type)
    .bind(&params.sub_type)
    .bind(&params.rarity)
    .bind(params.level_min)
    .bind(params.level_max)
    .bind(limit)
    .bind(offset)
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to search items: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

pub async fn get_item(
    State(state): State<AppState>,
    Path(name): Path<String>,
) -> Result<Json<WynnItemSummary>, StatusCode> {
    let row: ItemRow = sqlx::query_as(
        "SELECT internal_name, item_type, sub_type, rarity, level, data FROM wynn_items WHERE internal_name = $1",
    )
    .bind(&name)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to query item {name}: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?
    .ok_or(StatusCode::NOT_FOUND)?;

    Ok(Json(row.into()))
}

#[derive(sqlx::FromRow)]
struct AspectRow {
    name: String,
    dungeon: String,
    rarity: String,
    icon: Option<String>,
}

pub async fn get_all_items(
    State(state): State<AppState>,
) -> Result<Json<Vec<WynnItemSummary>>, StatusCode> {
    let rows: Vec<ItemRow> = sqlx::query_as(
        r#"
        SELECT internal_name, item_type, sub_type, rarity, level, data
        FROM wynn_items
        ORDER BY level DESC, internal_name
        "#,
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to fetch all items: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

pub async fn search_aspects(
    State(state): State<AppState>,
    Query(params): Query<AspectSearchParams>,
) -> Result<Json<Vec<WynnAspect>>, StatusCode> {
    let rows: Vec<AspectRow> = sqlx::query_as(
        r#"
        SELECT name, dungeon, rarity, icon
        FROM wynn_aspects
        WHERE ($1::text IS NULL OR dungeon = $1)
          AND ($2::text IS NULL OR rarity = $2)
        ORDER BY dungeon, rarity, name
        "#,
    )
    .bind(&params.dungeon)
    .bind(&params.rarity)
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to search aspects: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(
        rows.into_iter()
            .map(|r| WynnAspect {
                name: r.name,
                dungeon: r.dungeon,
                rarity: r.rarity,
                icon: r.icon,
            })
            .collect(),
    ))
}

#[derive(sqlx::FromRow)]
struct CraftingRecipeRow {
    data: serde_json::Value,
}

pub async fn get_crafting_recipes(
    State(state): State<AppState>,
) -> Result<Json<Vec<WynnCraftingRecipe>>, StatusCode> {
    let rows: Vec<CraftingRecipeRow> = sqlx::query_as(
        r#"
        SELECT data
        FROM wynn_crafting_recipes
        ORDER BY level_max DESC, id ASC
        "#,
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to fetch crafting recipes: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let total_rows = rows.len();
    let mut out = Vec::with_capacity(total_rows);
    let mut parse_failures = 0usize;
    for row in rows {
        match serde_json::from_value::<WynnCraftingRecipe>(row.data) {
            Ok(recipe) => out.push(recipe),
            Err(e) => {
                parse_failures += 1;
                if parse_failures <= 3 {
                    tracing::warn!("Failed to parse crafting recipe row payload: {e}");
                }
            }
        }
    }

    if should_use_upstream_fallback(total_rows, out.len(), WB_EXPECTED_RECIPES_COUNT) {
        tracing::warn!(
            "Crafting recipe table is incomplete (rows={total_rows}, parsed={}, failures={parse_failures}, expected_floor={WB_EXPECTED_RECIPES_COUNT}); serving upstream fallback data",
            out.len(),
        );
        if let Ok(upstream) = fetch_upstream_crafting_recipes().await {
            if !upstream.is_empty() {
                return Ok(Json(upstream));
            }
        }
    }

    Ok(Json(out))
}

#[derive(sqlx::FromRow)]
struct CraftingIngredientRow {
    data: serde_json::Value,
}

pub async fn get_crafting_ingredients(
    State(state): State<AppState>,
) -> Result<Json<Vec<WynnCraftingIngredient>>, StatusCode> {
    let rows: Vec<CraftingIngredientRow> = sqlx::query_as(
        r#"
        SELECT data
        FROM wynn_crafting_ingredients
        ORDER BY level DESC, id ASC
        "#,
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to fetch crafting ingredients: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let total_rows = rows.len();
    let mut out = Vec::with_capacity(total_rows);
    let mut parse_failures = 0usize;
    for row in rows {
        match serde_json::from_value::<WynnCraftingIngredient>(row.data) {
            Ok(ing) => out.push(ing),
            Err(e) => {
                parse_failures += 1;
                if parse_failures <= 3 {
                    tracing::warn!("Failed to parse crafting ingredient row payload: {e}");
                }
            }
        }
    }

    if should_use_upstream_fallback(total_rows, out.len(), WB_EXPECTED_INGREDIENTS_COUNT) {
        tracing::warn!(
            "Crafting ingredient table is incomplete (rows={total_rows}, parsed={}, failures={parse_failures}, expected_floor={WB_EXPECTED_INGREDIENTS_COUNT}); serving upstream fallback data",
            out.len(),
        );
        if let Ok(upstream) = fetch_upstream_crafting_ingredients().await {
            if !upstream.is_empty() {
                return Ok(Json(upstream));
            }
        }
    }

    Ok(Json(out))
}

#[derive(sqlx::FromRow)]
struct BuilderTomeRow {
    id: i32,
    name: String,
    tome_type: Option<String>,
    tier: Option<String>,
    level: i32,
    data: serde_json::Value,
}

pub async fn get_builder_tomes(
    State(state): State<AppState>,
) -> Result<Json<Vec<WynnBuilderTome>>, StatusCode> {
    let rows: Vec<BuilderTomeRow> = sqlx::query_as(
        r#"
        SELECT id, name, tome_type, tier, level, data
        FROM wynn_tomes
        ORDER BY level DESC, name ASC
        "#,
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to fetch builder tomes: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(
        rows.into_iter()
            .map(|r| WynnBuilderTome {
                id: r.id,
                name: r.name,
                tome_type: r.tome_type,
                tier: r.tier,
                level: r.level,
                data: r.data,
            })
            .collect(),
    ))
}

#[derive(sqlx::FromRow)]
struct BuilderAspectRow {
    class_name: String,
    id: i32,
    name: String,
    tier: Option<String>,
    level: i32,
    data: serde_json::Value,
}

pub async fn get_builder_aspects(
    State(state): State<AppState>,
) -> Result<Json<Vec<WynnBuilderAspect>>, StatusCode> {
    let rows: Vec<BuilderAspectRow> = sqlx::query_as(
        r#"
        SELECT class_name, id, name, tier, level, data
        FROM wynn_builder_aspects
        ORDER BY class_name ASC, id ASC
        "#,
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to fetch builder aspects: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(
        rows.into_iter()
            .map(|r| WynnBuilderAspect {
                class_name: r.class_name,
                id: r.id,
                name: r.name,
                tier: r.tier,
                level: r.level,
                data: r.data,
            })
            .collect(),
    ))
}

#[derive(sqlx::FromRow)]
struct ATreeNodeRow {
    class_name: String,
    id: i32,
    name: String,
    level: i32,
    data: serde_json::Value,
}

pub async fn get_builder_atree(
    State(state): State<AppState>,
) -> Result<Json<Vec<WynnAbilityTreeNode>>, StatusCode> {
    let rows: Vec<ATreeNodeRow> = sqlx::query_as(
        r#"
        SELECT class_name, id, name, level, data
        FROM wynn_atree
        ORDER BY class_name ASC, id ASC
        "#,
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to fetch ability tree data: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(
        rows.into_iter()
            .map(|r| WynnAbilityTreeNode {
                class_name: r.class_name,
                id: r.id,
                name: r.name,
                level: r.level,
                data: r.data,
            })
            .collect(),
    ))
}

#[derive(sqlx::FromRow)]
struct SetRow {
    name: String,
    level: i32,
    item_count: i32,
    data: serde_json::Value,
}

pub async fn get_builder_sets(
    State(state): State<AppState>,
) -> Result<Json<Vec<WynnItemSet>>, StatusCode> {
    let rows: Vec<SetRow> = sqlx::query_as(
        r#"
        SELECT name, level, item_count, data
        FROM wynn_sets
        ORDER BY name ASC
        "#,
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to fetch set data: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(
        rows.into_iter()
            .map(|r| WynnItemSet {
                name: r.name,
                level: r.level,
                item_count: r.item_count,
                data: r.data,
            })
            .collect(),
    ))
}

#[derive(sqlx::FromRow)]
struct MajIdRow {
    key: String,
    name: String,
    class_name: Option<String>,
    level: i32,
    data: serde_json::Value,
}

pub async fn get_builder_majids(
    State(state): State<AppState>,
) -> Result<Json<Vec<WynnMajorId>>, StatusCode> {
    let rows: Vec<MajIdRow> = sqlx::query_as(
        r#"
        SELECT key, name, class_name, level, data
        FROM wynn_majids
        ORDER BY name ASC, key ASC
        "#,
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to fetch major-id data: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(
        rows.into_iter()
            .map(|r| WynnMajorId {
                key: r.key,
                name: r.name,
                class_name: r.class_name,
                level: r.level,
                data: r.data,
            })
            .collect(),
    ))
}

#[derive(sqlx::FromRow)]
struct WbMapRow {
    id: i32,
    name: String,
    display_name: Option<String>,
    item_type: Option<String>,
    level: i32,
    data: serde_json::Value,
}

pub async fn get_builder_wb_map(
    State(state): State<AppState>,
) -> Result<Json<Vec<WynnWbItemMapEntry>>, StatusCode> {
    let rows: Vec<WbMapRow> = sqlx::query_as(
        r#"
        SELECT id, name, display_name, item_type, level, data
        FROM wynn_wb_item_map
        ORDER BY id ASC
        "#,
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        tracing::error!("Failed to fetch wb item map: {e}");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(
        rows.into_iter()
            .map(|r| WynnWbItemMapEntry {
                id: r.id,
                name: r.name,
                display_name: r.display_name,
                item_type: r.item_type,
                level: r.level,
                data: r.data,
            })
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn should_use_upstream_fallback_when_no_rows_parse() {
        assert!(should_use_upstream_fallback(5, 0, 1));
    }

    #[test]
    fn should_use_upstream_fallback_when_some_rows_fail_to_parse() {
        assert!(should_use_upstream_fallback(5, 4, 1));
    }

    #[test]
    fn should_not_use_upstream_fallback_when_all_rows_parse() {
        assert!(!should_use_upstream_fallback(5, 5, 1));
    }

    #[test]
    fn should_use_upstream_fallback_when_dataset_below_expected_floor() {
        assert!(should_use_upstream_fallback(
            600,
            600,
            WB_EXPECTED_RECIPES_COUNT
        ));
        assert!(should_use_upstream_fallback(
            800,
            800,
            WB_EXPECTED_INGREDIENTS_COUNT
        ));
    }

    #[test]
    fn parse_upstream_recipes_payload_shape() {
        let payload = json!({
            "recipes": [{
                "id": 615,
                "name": "Chestplate-103-105",
                "type": "CHESTPLATE",
                "skill": "ARMOURING",
                "materials": [
                    {"item": "Refined Dernic Ingot", "amount": 12},
                    {"item": "Refined Dernic Paper", "amount": 6}
                ],
                "healthOrDamage": {"minimum": 2475, "maximum": 2513},
                "durability": {"minimum": 525, "maximum": 527},
                "lvl": {"minimum": 103, "maximum": 105}
            }]
        });

        let parsed: RecipesPayload = serde_json::from_value(payload).unwrap();
        assert_eq!(parsed.recipes.len(), 1);
        assert_eq!(parsed.recipes[0].id, 615);
        assert_eq!(parsed.recipes[0].recipe_type, "CHESTPLATE");
    }

    #[test]
    fn parse_upstream_ingredients_payload_shape() {
        let payload = json!([{
            "id": 418,
            "name": "enhancedBehaviourMicrochip",
            "displayName": "Enhanced Behaviour Microchip",
            "lvl": 101,
            "skills": ["ARMOURING"],
            "tier": 3,
            "ids": {},
            "itemIDs": {
                "dura": 0,
                "strReq": 0,
                "dexReq": 0,
                "intReq": 0,
                "defReq": 0,
                "agiReq": 0
            },
            "consumableIDs": {
                "dura": 0,
                "charges": 0
            },
            "posMods": {
                "left": 0,
                "right": 0,
                "above": 0,
                "under": 0,
                "touching": 0,
                "notTouching": 0
            }
        }]);

        let parsed: Vec<WynnCraftingIngredient> = serde_json::from_value(payload).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].id, 418);
    }
}
