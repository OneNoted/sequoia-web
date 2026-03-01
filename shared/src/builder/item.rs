use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::types::{AttackSpeed, DamageArray, IdRange, ItemRequirements, SkillPoints, WynnClass};
use crate::items::WynnItemSummary;

/// Parsed item with only the fields needed for build calculations.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BuilderItem {
    pub internal_name: String,
    pub item_type: String,
    pub sub_type: Option<String>,
    pub rarity: Option<String>,
    pub level: i32,

    pub attack_speed: Option<AttackSpeed>,
    pub powder_slots: u8,

    /// Weapon base damages: [neutral, earth, thunder, water, fire, air]
    pub base_damages: DamageArray,

    /// Armor base health
    pub base_health: i32,

    /// Element defenses [earth, thunder, water, fire, air]
    pub base_defenses: [i32; 5],

    /// All identifications parsed from the item data
    pub identifications: HashMap<String, IdRange>,

    /// Skill point bonuses from the item
    pub skill_bonuses: SkillPoints,

    /// Equip requirements
    pub requirements: ItemRequirements,

    /// Set this item belongs to, if any
    pub set_name: Option<String>,

    /// Major ID names
    pub major_ids: Vec<String>,

    /// Raw restriction tags from the API, e.g. "untradable", "quest item".
    pub restrictions: Vec<String>,
}

/// Parse a WynnItemSummary into a BuilderItem for the calculation engine.
pub fn parse_builder_item(summary: &WynnItemSummary) -> BuilderItem {
    let data = &summary.data;
    let base = data.get("base");

    // Attack speed
    let attack_speed = data
        .get("attackSpeed")
        .and_then(|v| v.as_str())
        .and_then(AttackSpeed::from_api_str);

    // Powder slots
    let powder_slots = data
        .get("powderSlots")
        .and_then(|v| v.as_i64())
        .unwrap_or(0) as u8;

    // Base damages (weapon only)
    let base_damages = parse_base_damages(base);

    // Base health (armor)
    let base_health = base
        .and_then(|b| b.get("baseHealth"))
        .and_then(|v| v.as_i64())
        .unwrap_or(0) as i32;

    // Base element defenses
    let base_defenses = parse_base_defenses(base);

    // Identifications
    let identifications = parse_identifications(data.get("identifications"));

    // Skill bonuses from identifications
    let skill_bonuses = extract_skill_bonuses(&identifications);

    // Requirements
    let requirements = parse_requirements(data.get("requirements"));

    // Set name
    let set_name = data.get("set").and_then(|v| v.as_str()).map(String::from);

    // Major IDs
    let major_ids = data
        .get("majorIds")
        .and_then(|v| v.as_object())
        .map(|obj| obj.keys().cloned().collect())
        .unwrap_or_default();

    // Restrictions
    let restrictions = data
        .get("restrictions")
        .and_then(|v| v.as_str())
        .map(|s| {
            s.split(',')
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .map(|part| part.to_ascii_lowercase())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    BuilderItem {
        internal_name: summary.internal_name.clone(),
        item_type: summary.item_type.clone(),
        sub_type: summary.sub_type.clone(),
        rarity: summary.rarity.clone(),
        level: summary.level.unwrap_or(0),
        attack_speed,
        powder_slots,
        base_damages,
        base_health,
        base_defenses,
        identifications,
        skill_bonuses,
        requirements,
        set_name,
        major_ids,
        restrictions,
    }
}

fn parse_damage_range(obj: Option<&serde_json::Value>, key: &str) -> (i32, i32) {
    obj.and_then(|b| b.get(key))
        .and_then(|v| {
            let min = v.get("min").and_then(|m| m.as_i64()).unwrap_or(0) as i32;
            let max = v.get("max").and_then(|m| m.as_i64()).unwrap_or(0) as i32;
            if min == 0 && max == 0 {
                None
            } else {
                Some((min, max))
            }
        })
        .unwrap_or((0, 0))
}

fn parse_base_damages(base: Option<&serde_json::Value>) -> DamageArray {
    [
        parse_damage_range(base, "baseDamage"),
        parse_damage_range(base, "baseEarthDamage"),
        parse_damage_range(base, "baseThunderDamage"),
        parse_damage_range(base, "baseWaterDamage"),
        parse_damage_range(base, "baseFireDamage"),
        parse_damage_range(base, "baseAirDamage"),
    ]
}

fn parse_base_defenses(base: Option<&serde_json::Value>) -> [i32; 5] {
    let keys = [
        "baseEarthDefence",
        "baseThunderDefence",
        "baseWaterDefence",
        "baseFireDefence",
        "baseAirDefence",
    ];
    let mut defs = [0i32; 5];
    if let Some(b) = base {
        for (i, key) in keys.iter().enumerate() {
            defs[i] = b.get(*key).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        }
    }
    defs
}

fn parse_identifications(ids: Option<&serde_json::Value>) -> HashMap<String, IdRange> {
    let mut map = HashMap::new();
    if let Some(obj) = ids.and_then(|v| v.as_object()) {
        for (key, val) in obj {
            let range = if val.is_object() {
                let min = val.get("min").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                let raw = val.get("raw").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                let max = val.get("max").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                IdRange { min, raw, max }
            } else if let Some(v) = val.as_i64() {
                IdRange {
                    min: v as i32,
                    raw: v as i32,
                    max: v as i32,
                }
            } else {
                continue;
            };
            if range.min != 0 || range.max != 0 {
                map.insert(key.clone(), range);
            }
        }
    }
    map
}

fn extract_skill_bonuses(ids: &HashMap<String, IdRange>) -> SkillPoints {
    let skill_keys = [
        "rawStrength",
        "rawDexterity",
        "rawIntelligence",
        "rawDefence",
        "rawAgility",
    ];
    let mut bonuses = [0i32; 5];
    for (i, key) in skill_keys.iter().enumerate() {
        if let Some(range) = ids.get(*key) {
            bonuses[i] = range.raw;
        }
    }
    bonuses
}

fn parse_requirements(reqs: Option<&serde_json::Value>) -> ItemRequirements {
    let mut req = ItemRequirements::default();
    if let Some(r) = reqs {
        req.level = r.get("level").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        req.class = r
            .get("classRequirement")
            .and_then(|v| v.as_str())
            .and_then(WynnClass::from_api_str);
        req.quest = r
            .get("quest")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(ToOwned::to_owned);

        let skill_keys = [
            "strength",
            "dexterity",
            "intelligence",
            "defence",
            "agility",
        ];
        for (i, key) in skill_keys.iter().enumerate() {
            req.skills[i] = r.get(*key).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        }
    }
    req
}
