use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;

use sequoia_home_shared::items::{
    AspectSearchParams, ItemSearchParams, WynnAbilityTreeNode, WynnAspect, WynnBuilderAspect,
    WynnBuilderTome, WynnCraftingIngredient, WynnCraftingRecipe, WynnItemSet, WynnItemSummary,
    WynnMajorId, WynnWbItemMapEntry,
};

use crate::state::AppState;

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

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        if let Ok(recipe) = serde_json::from_value::<WynnCraftingRecipe>(row.data) {
            out.push(recipe);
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

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        if let Ok(ing) = serde_json::from_value::<WynnCraftingIngredient>(row.data) {
            out.push(ing);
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
