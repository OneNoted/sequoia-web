use super::types::{Element, Powder};

/// Powder stats when applied to a weapon.
#[derive(Clone, Debug)]
pub struct WeaponPowderStats {
    /// Percentage of neutral damage converted to this element
    pub conversion_pct: f64,
    /// Flat damage added (min, max)
    pub flat_min: i32,
    pub flat_max: i32,
}

/// Powder stats when applied to armor.
#[derive(Clone, Debug)]
pub struct ArmorPowderStats {
    /// Defense added for this element
    pub defense_bonus: i32,
    /// Defense removed from opposing element
    pub opposing_penalty: i32,
}

/// Get weapon powder stats for a specific powder.
pub fn weapon_powder_stats(powder: &Powder) -> WeaponPowderStats {
    // Data from WynnBuilder: 5 elements x 6 tiers
    // [conversion%, flat_min, flat_max]
    let stats: (f64, i32, i32) = match (powder.element, powder.tier) {
        (Element::Earth, 1) => (0.17, 2, 4),
        (Element::Earth, 2) => (0.21, 4, 8),
        (Element::Earth, 3) => (0.25, 8, 14),
        (Element::Earth, 4) => (0.31, 14, 22),
        (Element::Earth, 5) => (0.38, 22, 36),
        (Element::Earth, 6) => (0.46, 30, 50),

        (Element::Thunder, 1) => (0.09, 1, 8),
        (Element::Thunder, 2) => (0.11, 1, 12),
        (Element::Thunder, 3) => (0.13, 2, 18),
        (Element::Thunder, 4) => (0.17, 3, 32),
        (Element::Thunder, 5) => (0.22, 5, 48),
        (Element::Thunder, 6) => (0.28, 7, 68),

        (Element::Water, 1) => (0.13, 3, 4),
        (Element::Water, 2) => (0.15, 5, 8),
        (Element::Water, 3) => (0.17, 8, 12),
        (Element::Water, 4) => (0.21, 12, 18),
        (Element::Water, 5) => (0.26, 18, 28),
        (Element::Water, 6) => (0.32, 24, 40),

        (Element::Fire, 1) => (0.14, 2, 5),
        (Element::Fire, 2) => (0.16, 4, 9),
        (Element::Fire, 3) => (0.19, 7, 15),
        (Element::Fire, 4) => (0.24, 12, 24),
        (Element::Fire, 5) => (0.30, 18, 36),
        (Element::Fire, 6) => (0.37, 26, 52),

        (Element::Air, 1) => (0.11, 2, 6),
        (Element::Air, 2) => (0.14, 4, 10),
        (Element::Air, 3) => (0.17, 7, 14),
        (Element::Air, 4) => (0.22, 12, 20),
        (Element::Air, 5) => (0.28, 16, 30),
        (Element::Air, 6) => (0.35, 22, 44),

        _ => (0.0, 0, 0),
    };
    WeaponPowderStats {
        conversion_pct: stats.0,
        flat_min: stats.1,
        flat_max: stats.2,
    }
}

/// Get armor powder stats for a specific powder.
pub fn armor_powder_stats(powder: &Powder) -> ArmorPowderStats {
    // [defense_bonus, opposing_penalty]
    let stats: (i32, i32) = match (powder.element, powder.tier) {
        (Element::Earth, 1) => (2, 1),
        (Element::Earth, 2) => (4, 2),
        (Element::Earth, 3) => (8, 3),
        (Element::Earth, 4) => (14, 5),
        (Element::Earth, 5) => (22, 9),
        (Element::Earth, 6) => (30, 13),

        (Element::Thunder, 1) => (1, 2),
        (Element::Thunder, 2) => (3, 4),
        (Element::Thunder, 3) => (5, 7),
        (Element::Thunder, 4) => (9, 12),
        (Element::Thunder, 5) => (14, 18),
        (Element::Thunder, 6) => (20, 24),

        (Element::Water, 1) => (3, 1),
        (Element::Water, 2) => (5, 2),
        (Element::Water, 3) => (9, 4),
        (Element::Water, 4) => (14, 7),
        (Element::Water, 5) => (20, 10),
        (Element::Water, 6) => (28, 14),

        (Element::Fire, 1) => (2, 1),
        (Element::Fire, 2) => (5, 2),
        (Element::Fire, 3) => (9, 4),
        (Element::Fire, 4) => (14, 7),
        (Element::Fire, 5) => (22, 12),
        (Element::Fire, 6) => (30, 16),

        (Element::Air, 1) => (2, 1),
        (Element::Air, 2) => (4, 3),
        (Element::Air, 3) => (7, 5),
        (Element::Air, 4) => (12, 9),
        (Element::Air, 5) => (18, 14),
        (Element::Air, 6) => (24, 18),

        _ => (0, 0),
    };
    ArmorPowderStats {
        defense_bonus: stats.0,
        opposing_penalty: stats.1,
    }
}

/// Powder special types and their properties.
#[derive(Clone, Debug)]
pub struct PowderSpecial {
    pub name: &'static str,
    pub element: Element,
    pub base_damage: f64,
    pub per_powder_damage: f64,
    pub duration: f64,
}

/// Get powder special for an element (requires 2+ T4+ powders of same element on weapon).
pub fn powder_special(element: Element) -> PowderSpecial {
    match element {
        Element::Earth => PowderSpecial {
            name: "Quake",
            element: Element::Earth,
            base_damage: 155.0,
            per_powder_damage: 35.0,
            duration: 0.0,
        },
        Element::Thunder => PowderSpecial {
            name: "Chain Lightning",
            element: Element::Thunder,
            base_damage: 200.0,
            per_powder_damage: 40.0,
            duration: 0.0,
        },
        Element::Water => PowderSpecial {
            name: "Curse",
            element: Element::Water,
            base_damage: 0.0,
            per_powder_damage: 0.0,
            duration: 3.0,
        },
        Element::Fire => PowderSpecial {
            name: "Courage",
            element: Element::Fire,
            base_damage: 0.0,
            per_powder_damage: 0.0,
            duration: 5.0,
        },
        Element::Air => PowderSpecial {
            name: "Wind Prison",
            element: Element::Air,
            base_damage: 100.0,
            per_powder_damage: 50.0,
            duration: 3.0,
        },
    }
}

/// Check if powders on a weapon qualify for a powder special.
/// Requires 2+ powders of the same element at T4 or higher.
pub fn check_powder_specials(weapon_powders: &[Powder]) -> Vec<PowderSpecial> {
    let mut specials = Vec::new();
    for element in Element::ALL {
        let qualifying_count = weapon_powders
            .iter()
            .filter(|p| p.element == element && p.tier >= 4)
            .count();
        if qualifying_count >= 2 {
            specials.push(powder_special(element));
        }
    }
    specials
}

/// Apply weapon powders: converts neutral damage and adds flat elemental damage.
/// Returns the modified DamageArray.
pub fn apply_weapon_powders(
    base_damages: &super::types::DamageArray,
    powders: &[Powder],
) -> super::types::DamageArray {
    let mut result = *base_damages;

    for powder in powders {
        let stats = weapon_powder_stats(powder);
        let elem_idx = powder.element.index() + 1; // +1 because index 0 is neutral

        // Convert neutral to elemental
        let neutral_min = result[0].0 as f64;
        let neutral_max = result[0].1 as f64;
        let convert_min = (neutral_min * stats.conversion_pct).round() as i32;
        let convert_max = (neutral_max * stats.conversion_pct).round() as i32;

        result[0].0 -= convert_min;
        result[0].1 -= convert_max;
        result[elem_idx].0 += convert_min;
        result[elem_idx].1 += convert_max;

        // Add flat damage
        result[elem_idx].0 += stats.flat_min;
        result[elem_idx].1 += stats.flat_max;
    }

    result
}
