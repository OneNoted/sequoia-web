use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;

use sequoia_home_shared::items::{
    AspectSearchParams, ItemSearchParams, WynnAspect, WynnCraftingIngredient, WynnCraftingRecipe,
    WynnItemSummary,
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
