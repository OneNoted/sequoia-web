use super::types::WynnClass;

/// Spell definition for a class ability.
#[derive(Clone, Debug)]
pub struct SpellDefinition {
    pub name: &'static str,
    /// Damage multiplier (percentage of weapon damage)
    pub multiplier: f64,
    /// Per-element conversion percentages [neutral, earth, thunder, water, fire, air]
    pub conversions: [f64; 6],
    /// Number of hits
    pub hits: u8,
    /// Base mana cost
    pub base_cost: i32,
}

/// Get the 4 spell definitions for a class.
pub fn class_spells(class: WynnClass) -> [SpellDefinition; 4] {
    match class {
        WynnClass::Warrior => [
            SpellDefinition {
                name: "Bash",
                multiplier: 1.3,
                conversions: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                hits: 1,
                base_cost: 6,
            },
            SpellDefinition {
                name: "Charge",
                multiplier: 1.5,
                conversions: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                hits: 1,
                base_cost: 4,
            },
            SpellDefinition {
                name: "Uppercut",
                multiplier: 3.0,
                conversions: [0.6, 0.1, 0.1, 0.1, 0.1, 0.0],
                hits: 1,
                base_cost: 8,
            },
            SpellDefinition {
                name: "War Scream",
                multiplier: 1.5,
                conversions: [0.75, 0.0, 0.0, 0.0, 0.25, 0.0],
                hits: 1,
                base_cost: 6,
            },
        ],
        WynnClass::Archer => [
            SpellDefinition {
                name: "Arrow Storm",
                multiplier: 4.0,
                conversions: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                hits: 5,
                base_cost: 6,
            },
            SpellDefinition {
                name: "Escape",
                multiplier: 1.5,
                conversions: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                hits: 1,
                base_cost: 3,
            },
            SpellDefinition {
                name: "Arrow Bomb",
                multiplier: 2.5,
                conversions: [0.6, 0.0, 0.0, 0.15, 0.25, 0.0],
                hits: 1,
                base_cost: 8,
            },
            SpellDefinition {
                name: "Arrow Shield",
                multiplier: 2.0,
                conversions: [0.7, 0.0, 0.0, 0.0, 0.0, 0.3],
                hits: 1,
                base_cost: 8,
            },
        ],
        WynnClass::Mage => [
            SpellDefinition {
                name: "Heal",
                multiplier: 1.5,
                conversions: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                hits: 1,
                base_cost: 6,
            },
            SpellDefinition {
                name: "Teleport",
                multiplier: 1.0,
                conversions: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                hits: 1,
                base_cost: 4,
            },
            SpellDefinition {
                name: "Meteor",
                multiplier: 5.0,
                conversions: [0.4, 0.0, 0.0, 0.0, 0.3, 0.3],
                hits: 1,
                base_cost: 8,
            },
            SpellDefinition {
                name: "Ice Snake",
                multiplier: 2.0,
                conversions: [0.5, 0.0, 0.0, 0.5, 0.0, 0.0],
                hits: 1,
                base_cost: 4,
            },
        ],
        WynnClass::Assassin => [
            SpellDefinition {
                name: "Spin Attack",
                multiplier: 1.5,
                conversions: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                hits: 1,
                base_cost: 6,
            },
            SpellDefinition {
                name: "Vanish",
                multiplier: 0.0,
                conversions: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                hits: 0,
                base_cost: 2,
            },
            SpellDefinition {
                name: "Multihit",
                multiplier: 3.0,
                conversions: [0.3, 0.1, 0.1, 0.1, 0.1, 0.3],
                hits: 4,
                base_cost: 8,
            },
            SpellDefinition {
                name: "Smoke Bomb",
                multiplier: 2.0,
                conversions: [0.6, 0.0, 0.2, 0.0, 0.0, 0.2],
                hits: 1,
                base_cost: 8,
            },
        ],
        WynnClass::Shaman => [
            SpellDefinition {
                name: "Totem",
                multiplier: 1.0,
                conversions: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                hits: 1,
                base_cost: 4,
            },
            SpellDefinition {
                name: "Haul",
                multiplier: 1.5,
                conversions: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                hits: 1,
                base_cost: 3,
            },
            SpellDefinition {
                name: "Aura",
                multiplier: 2.0,
                conversions: [0.6, 0.2, 0.0, 0.0, 0.2, 0.0],
                hits: 1,
                base_cost: 8,
            },
            SpellDefinition {
                name: "Uproot",
                multiplier: 2.5,
                conversions: [0.5, 0.2, 0.0, 0.0, 0.0, 0.3],
                hits: 1,
                base_cost: 6,
            },
        ],
    }
}

/// Calculate spell mana cost after INT reduction.
/// INT reduces spell cost, but the formula caps the reduction.
pub fn calculate_spell_cost(
    base_cost: i32,
    int_pct: f64,
    raw_spell_cost_reduction: i32,
) -> i32 {
    // INT reduction: cost * (1 - int_percentage), min 1
    let reduced = (base_cost as f64 * (1.0 - int_pct)).ceil() as i32;
    let with_raw = reduced + raw_spell_cost_reduction;
    with_raw.max(1)
}
