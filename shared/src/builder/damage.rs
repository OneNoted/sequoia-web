use super::powders::apply_weapon_powders;
use super::skill_points::skill_points_to_percentage;
use super::spells::SpellDefinition;
use super::stats::DamageBreakdown;
use super::types::{AttackSpeed, DamageArray, Powder};

/// Calculate melee damage breakdown.
pub fn calculate_melee_damage(
    base_damages: &DamageArray,
    _attack_speed: AttackSpeed,
    weapon_powders: &[Powder],
    total_skill_points: &[i32; 5],
    raw_melee_damage: i32,
    pct_damage_bonus: i32,
    element_damage_pcts: &[i32; 5],
    raw_damage_bonus: i32,
) -> DamageBreakdown {
    // Step 1: Apply weapon powders
    let damages = apply_weapon_powders(base_damages, weapon_powders);

    // Step 2: Calculate per-element damage with boosts
    let mut result: DamageArray = [(0, 0); 6];
    let mut total_min: f64 = 0.0;
    let mut total_max: f64 = 0.0;

    for i in 0..6 {
        let (base_min, base_max) = damages[i];
        if base_min == 0 && base_max == 0 {
            continue;
        }

        let mut min = base_min as f64;
        let mut max = base_max as f64;

        // Apply attack speed multiplier
        // (speed multiplier is applied at the DPS stage, not per-hit for display)

        // Apply percentage damage bonus (global)
        let pct_mult = 1.0 + (pct_damage_bonus as f64 / 100.0);
        min *= pct_mult;
        max *= pct_mult;

        // Apply element-specific percentage bonus (not for neutral)
        if i > 0 {
            let elem_pct = element_damage_pcts[i - 1] as f64 / 100.0;
            min *= 1.0 + elem_pct;
            max *= 1.0 + elem_pct;
        }

        // Apply strength multiplier (element index 0 = Earth = STR)
        let str_pct = skill_points_to_percentage(total_skill_points[0]);
        min *= 1.0 + str_pct;
        max *= 1.0 + str_pct;

        result[i] = (min.round() as i32, max.round() as i32);
        total_min += min;
        total_max += max;
    }

    // Apply raw melee damage (distributed to neutral)
    if raw_melee_damage != 0 {
        result[0].0 += raw_melee_damage;
        result[0].1 += raw_melee_damage;
        total_min += raw_melee_damage as f64;
        total_max += raw_melee_damage as f64;
    }

    // Apply raw damage bonus
    if raw_damage_bonus != 0 {
        result[0].0 += raw_damage_bonus;
        result[0].1 += raw_damage_bonus;
        total_min += raw_damage_bonus as f64;
        total_max += raw_damage_bonus as f64;
    }

    let average = (total_min + total_max) / 2.0;

    DamageBreakdown {
        damage: result,
        total_min,
        total_max,
        average,
    }
}

/// Calculate spell damage breakdown.
pub fn calculate_spell_damage(
    spell: &SpellDefinition,
    base_damages: &DamageArray,
    _attack_speed: AttackSpeed,
    weapon_powders: &[Powder],
    total_skill_points: &[i32; 5],
    raw_spell_damage: i32,
    pct_damage_bonus: i32,
    element_damage_pcts: &[i32; 5],
    spell_pct_bonus: i32,
) -> DamageBreakdown {
    if spell.multiplier == 0.0 {
        return DamageBreakdown::default();
    }

    // Step 1: Apply weapon powders to base damage
    let damages = apply_weapon_powders(base_damages, weapon_powders);

    // Step 2: Apply spell multiplier and conversions
    let mut result: DamageArray = [(0, 0); 6];
    let mut total_min: f64 = 0.0;
    let mut total_max: f64 = 0.0;

    // Total base damage for spell conversion
    let total_base_min: f64 = damages.iter().map(|d| d.0 as f64).sum();
    let total_base_max: f64 = damages.iter().map(|d| d.1 as f64).sum();

    for i in 0..6 {
        let conversion = spell.conversions[i];
        if conversion == 0.0 {
            continue;
        }

        let mut min = total_base_min * conversion * spell.multiplier;
        let mut max = total_base_max * conversion * spell.multiplier;

        // Apply percentage damage bonus (global + spell-specific)
        let total_pct = pct_damage_bonus + spell_pct_bonus;
        let pct_mult = 1.0 + (total_pct as f64 / 100.0);
        min *= pct_mult;
        max *= pct_mult;

        // Apply element-specific percentage bonus (not for neutral)
        if i > 0 {
            let elem_pct = element_damage_pcts[i - 1] as f64 / 100.0;
            min *= 1.0 + elem_pct;
            max *= 1.0 + elem_pct;
        }

        // Apply strength multiplier
        let str_pct = skill_points_to_percentage(total_skill_points[0]);
        min *= 1.0 + str_pct;
        max *= 1.0 + str_pct;

        result[i] = (min.round() as i32, max.round() as i32);
        total_min += min;
        total_max += max;
    }

    // Apply raw spell damage (to neutral)
    if raw_spell_damage != 0 {
        let raw = raw_spell_damage as f64 * spell.multiplier;
        result[0].0 += raw.round() as i32;
        result[0].1 += raw.round() as i32;
        total_min += raw;
        total_max += raw;
    }

    let average = (total_min + total_max) / 2.0;

    DamageBreakdown {
        damage: result,
        total_min,
        total_max,
        average,
    }
}

/// Calculate melee DPS (damage per second).
pub fn melee_dps(breakdown: &DamageBreakdown, attack_speed: AttackSpeed) -> f64 {
    breakdown.average * attack_speed.multiplier()
}
