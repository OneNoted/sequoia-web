use serde::{Deserialize, Serialize};

/// Summary returned from GET /api/items
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WynnItemSummary {
    pub internal_name: String,
    pub item_type: String,
    pub sub_type: Option<String>,
    pub rarity: Option<String>,
    pub level: Option<i32>,
    pub data: serde_json::Value,
}

/// Query params for GET /api/items
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ItemSearchParams {
    pub name: Option<String>,
    pub item_type: Option<String>,
    pub sub_type: Option<String>,
    pub rarity: Option<String>,
    pub level_min: Option<i32>,
    pub level_max: Option<i32>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

/// Aspect returned from GET /api/aspects
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WynnAspect {
    pub name: String,
    pub dungeon: String,
    pub rarity: String,
    pub icon: Option<String>,
}

/// Query params for GET /api/aspects
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AspectSearchParams {
    pub dungeon: Option<String>,
    pub rarity: Option<String>,
}
