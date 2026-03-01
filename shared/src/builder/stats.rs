use serde::{Deserialize, Serialize};

use super::types::DamageArray;

/// Complete calculated build statistics output.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BuildStats {
    // Health & defense
    pub hp: i32,
    pub ehp: f64,
    pub health_regen_raw: i32,
    pub health_regen_pct: i32,
    pub effective_health_regen: f64,
    pub mana_regen: i32,
    pub mana_steal: i32,
    pub life_steal: i32,

    // Skill points
    pub total_skill_points: [i32; 5],
    pub assigned_skill_points: [i32; 5],
    pub remaining_skill_points: i32,
    pub available_skill_points: i32,

    // Element defenses [earth, thunder, water, fire, air]
    pub element_defense_raw: [i32; 5],
    pub element_defense_pct: [i32; 5],

    // Melee damage
    pub melee_damage: DamageBreakdown,
    pub melee_dps: f64,

    // Spell damages (4 per class)
    pub spells: [SpellDamage; 4],

    // Utility
    pub walk_speed: i32,
    pub sprint: i32,
    pub soul_points: i32,
    pub xp_bonus: i32,
    pub loot_bonus: i32,
    pub loot_quality: i32,
    pub stealing: i32,
    pub thorns: i32,
    pub reflection: i32,
    pub exploding: i32,
    pub poison: i32,

    // Aggregated identifications (for display)
    pub identifications: Vec<(String, i32)>,

    // Powder specials
    pub powder_specials: Vec<PowderSpecialActive>,

    // Set bonuses active
    pub set_bonuses: Vec<SetBonusActive>,

    // Warnings
    pub warnings: Vec<String>,
}

/// Per-element damage breakdown for a single hit type.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DamageBreakdown {
    pub damage: DamageArray,
    pub total_min: f64,
    pub total_max: f64,
    pub average: f64,
}

/// Calculated spell damage for one of the 4 class spells.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpellDamage {
    pub name: String,
    pub cost: i32,
    pub damage: DamageBreakdown,
    pub hits: u8,
    pub total_damage_min: f64,
    pub total_damage_max: f64,
    pub dps: f64,
}

/// An active powder special on the build.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PowderSpecialActive {
    pub name: String,
    pub element: String,
    pub damage: f64,
    pub duration: f64,
}

/// An active set bonus.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SetBonusActive {
    pub set_name: String,
    pub pieces: u8,
    pub bonuses: Vec<(String, i32)>,
}
