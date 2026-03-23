use serde::{Deserialize, Serialize};
use std::collections::HashMap;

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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CraftRange {
    pub minimum: i32,
    pub maximum: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CraftMaterial {
    pub item: String,
    pub amount: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WynnCraftingRecipe {
    pub id: u16,
    pub name: String,
    #[serde(rename = "type")]
    pub recipe_type: String,
    pub skill: String,
    pub materials: Vec<CraftMaterial>,
    #[serde(rename = "healthOrDamage")]
    pub health_or_damage: CraftRange,
    pub durability: CraftRange,
    #[serde(default)]
    pub duration: Option<CraftRange>,
    #[serde(rename = "basicDuration", default)]
    pub basic_duration: Option<CraftRange>,
    #[serde(rename = "lvl")]
    pub level: CraftRange,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WynnCraftingIngredientMods {
    pub left: i32,
    pub right: i32,
    pub above: i32,
    pub under: i32,
    pub touching: i32,
    #[serde(rename = "notTouching")]
    pub not_touching: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WynnCraftingIngredientItemIds {
    pub dura: i32,
    #[serde(rename = "strReq")]
    pub str_req: i32,
    #[serde(rename = "dexReq")]
    pub dex_req: i32,
    #[serde(rename = "intReq")]
    pub int_req: i32,
    #[serde(rename = "defReq")]
    pub def_req: i32,
    #[serde(rename = "agiReq")]
    pub agi_req: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WynnCraftingIngredientConsumableIds {
    pub dura: i32,
    pub charges: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WynnCraftingIngredient {
    pub id: u16,
    pub name: String,
    #[serde(rename = "displayName")]
    pub display_name: String,
    #[serde(rename = "lvl")]
    pub level: i32,
    pub skills: Vec<String>,
    pub tier: i32,
    pub ids: HashMap<String, CraftRange>,
    #[serde(rename = "itemIDs")]
    pub item_ids: WynnCraftingIngredientItemIds,
    #[serde(rename = "consumableIDs")]
    pub consumable_ids: WynnCraftingIngredientConsumableIds,
    #[serde(rename = "posMods")]
    pub pos_mods: WynnCraftingIngredientMods,
}

/// Tome dataset entry from GET /api/builder/tomes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WynnBuilderTome {
    pub id: i32,
    pub name: String,
    pub tome_type: Option<String>,
    pub tier: Option<String>,
    pub level: i32,
    pub data: serde_json::Value,
}

/// Aspect dataset entry from GET /api/builder/aspects.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WynnBuilderAspect {
    pub class_name: String,
    pub id: i32,
    pub name: String,
    pub tier: Option<String>,
    pub level: i32,
    pub data: serde_json::Value,
}

/// Ability tree node from GET /api/builder/atree.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WynnAbilityTreeNode {
    pub class_name: String,
    pub id: i32,
    pub name: String,
    pub level: i32,
    pub data: serde_json::Value,
}

/// Set definition from GET /api/builder/sets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WynnItemSet {
    pub name: String,
    pub level: i32,
    pub item_count: i32,
    pub data: serde_json::Value,
}

/// Major ID metadata from GET /api/builder/majids.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WynnMajorId {
    pub key: String,
    pub name: String,
    pub class_name: Option<String>,
    pub level: i32,
    pub data: serde_json::Value,
}

/// WynnBuilder item map record from GET /api/builder/wb-map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WynnWbItemMapEntry {
    pub id: i32,
    pub name: String,
    pub display_name: Option<String>,
    pub item_type: Option<String>,
    pub level: i32,
    pub data: serde_json::Value,
}
