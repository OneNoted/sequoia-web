use super::skill_points::skill_points_to_percentage;

/// Calculate effective HP considering element defenses.
///
/// EHP = HP / product of (1 - element_reduction) for each element
/// where element_reduction = skill_pct + defense_pct (capped)
pub fn calculate_ehp(
    hp: i32,
    total_skill_points: &[i32; 5],
    element_defense_pcts: &[i32; 5],
) -> f64 {
    let mut reduction_product = 1.0_f64;

    for i in 0..5 {
        let skill_pct = skill_points_to_percentage(total_skill_points[i]);
        let def_pct = element_defense_pcts[i] as f64 / 100.0;
        let total_reduction = (skill_pct + def_pct).min(0.95); // cap at 95%
        reduction_product *= 1.0 - total_reduction;
    }

    if reduction_product <= 0.0 {
        return hp as f64 * 20.0; // fallback cap
    }

    hp as f64 / reduction_product
}

/// Calculate effective health regen per second.
pub fn calculate_health_regen(base_regen: i32, regen_pct: i32, raw_regen: i32) -> f64 {
    let base = base_regen as f64 * (1.0 + regen_pct as f64 / 100.0);
    base + raw_regen as f64
}

/// Calculate total element defense values from all sources.
pub fn aggregate_element_defenses(
    base_defenses: &[[i32; 5]],
    powder_defense_bonuses: &[i32; 5],
    powder_defense_penalties: &[i32; 5],
    id_defense_raw: &[i32; 5],
    id_defense_pct: &[i32; 5],
) -> ([i32; 5], [i32; 5]) {
    let mut raw = [0i32; 5];
    let mut pct = [0i32; 5];

    // Sum base defenses from all armor pieces
    for base in base_defenses {
        for i in 0..5 {
            raw[i] += base[i];
        }
    }

    // Add powder bonuses/penalties
    for i in 0..5 {
        raw[i] += powder_defense_bonuses[i];
        raw[i] -= powder_defense_penalties[i];
    }

    // Add ID defense values
    for i in 0..5 {
        raw[i] += id_defense_raw[i];
        pct[i] += id_defense_pct[i];
    }

    (raw, pct)
}
