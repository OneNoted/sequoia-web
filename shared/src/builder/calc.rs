use std::collections::HashMap;

use super::build::BuildDefinition;
use super::crafting::crafted_entry_key;
use super::damage::{calculate_melee_damage, calculate_spell_damage, melee_dps};
use super::defense::{aggregate_element_defenses, calculate_ehp, calculate_health_regen};
use super::item::BuilderItem;
use super::powders::{armor_powder_stats, check_powder_specials};
use super::skill_points::{level_to_available_sp, level_to_base_hp, skill_points_to_percentage};
use super::spells::{calculate_spell_cost, class_spells};
use super::stats::{BuildStats, PowderSpecialActive, SetBonusActive, SpellDamage};
use super::types::{AttackSpeed, BuffToggles, Element, EquipmentEntry, EquipmentSlot};

/// Main build calculation function. Pure, no side effects.
pub fn calculate_build(
    def: &BuildDefinition,
    items: &HashMap<String, BuilderItem>,
    buffs: BuffToggles,
) -> BuildStats {
    let mut stats = BuildStats::default();

    // Warn on entries we currently cannot resolve into stat payloads.
    for &slot in &EquipmentSlot::ALL {
        match &def.equipment[slot.index()] {
            EquipmentEntry::Crafted {
                source,
                display_name,
            } => {
                let key = display_name
                    .as_deref()
                    .map(ToOwned::to_owned)
                    .unwrap_or_else(|| crafted_entry_key(source));
                if !items.contains_key(&key) {
                    stats.warnings.push(format!(
                        "{}: crafted source present but unresolved (missing recipe/ingredient data)",
                        slot.label()
                    ));
                }
            }
            EquipmentEntry::Custom { .. } => stats.warnings.push(format!(
                "{}: custom item stats are not applied yet",
                slot.label()
            )),
            EquipmentEntry::Empty | EquipmentEntry::Normal { .. } => {}
        }
    }

    // Collect equipped items
    let equipped: Vec<(EquipmentSlot, &BuilderItem)> = EquipmentSlot::ALL
        .iter()
        .filter_map(|&slot| {
            match &def.equipment[slot.index()] {
                EquipmentEntry::Normal { name } => items.get(name),
                EquipmentEntry::Crafted {
                    source,
                    display_name,
                } => {
                    let key = display_name
                        .as_deref()
                        .map(ToOwned::to_owned)
                        .unwrap_or_else(|| crafted_entry_key(source));
                    items.get(&key)
                }
                EquipmentEntry::Empty | EquipmentEntry::Custom { .. } => None,
            }
            .map(|item| (slot, item))
        })
        .collect();

    // Collect tome entries independently from equipment slots.
    let tome_items: Vec<&BuilderItem> = def
        .tomes
        .iter()
        .filter_map(|name| {
            let Some(name) = name.as_ref() else {
                return None;
            };
            match items.get(name) {
                Some(item) => Some(item),
                None => {
                    stats
                        .warnings
                        .push(format!("Tome not found in item database: {name}"));
                    None
                }
            }
        })
        .collect();

    // ── Skill points ──
    let available_sp = level_to_available_sp(def.level);
    stats.available_skill_points = available_sp;
    stats.assigned_skill_points = def.skill_points;

    // Total SP = manual + guild tome bonus + item bonuses.
    let mut total_sp = def.skill_points;
    for i in 0..5 {
        total_sp[i] += def.guild_tome_skill_points[i];
    }
    for (_, item) in &equipped {
        for i in 0..5 {
            total_sp[i] += item.skill_bonuses[i];
        }
    }
    for item in &tome_items {
        for i in 0..5 {
            total_sp[i] += item.skill_bonuses[i];
        }
    }
    stats.total_skill_points = total_sp;

    let assigned_total: i32 = def.skill_points.iter().sum();
    stats.remaining_skill_points = available_sp - assigned_total;

    // ── Warnings ──
    if assigned_total > available_sp {
        stats.warnings.push(format!(
            "Over-allocated SP: {assigned_total}/{available_sp}"
        ));
    }

    // Check item requirements
    for (slot, item) in &equipped {
        if item.requirements.level > def.level as i32 {
            stats.warnings.push(format!(
                "{}: requires level {}",
                slot.label(),
                item.requirements.level
            ));
        }
        for i in 0..5 {
            if item.requirements.skills[i] > total_sp[i] {
                stats.warnings.push(format!(
                    "{}: requires {} {}",
                    slot.label(),
                    item.requirements.skills[i],
                    Element::ALL[i].short_name()
                ));
            }
        }
        if let Some(required_class) = item.requirements.class {
            if required_class != def.class {
                stats.warnings.push(format!(
                    "{}: requires class {}",
                    slot.label(),
                    required_class.label()
                ));
            }
        }
        if *slot == EquipmentSlot::Weapon {
            if let Some(sub_type) = item.sub_type.as_deref() {
                if !sub_type.eq_ignore_ascii_case(def.class.weapon_type()) {
                    stats.warnings.push(format!(
                        "Weapon: {} is for {}, but build class is {}",
                        sub_type,
                        class_label_for_weapon(sub_type),
                        def.class.label()
                    ));
                }
            }
        }
    }

    // ── HP ──
    let base_hp = level_to_base_hp(def.level);
    let armor_hp: i32 = equipped.iter().map(|(_, item)| item.base_health).sum();
    let base_hp_total = base_hp + armor_hp;

    // ── Aggregate identifications ──
    let mut id_totals: HashMap<String, i32> = HashMap::new();
    for (_, item) in &equipped {
        for (key, range) in &item.identifications {
            *id_totals.entry(key.clone()).or_default() += range.raw;
        }
    }
    for item in &tome_items {
        for (key, range) in &item.identifications {
            *id_totals.entry(key.clone()).or_default() += range.raw;
        }
    }
    apply_stat_boost(&mut id_totals, buffs);

    let id_hp = *id_totals.get("rawHealth").unwrap_or(&0);
    let hp_pct = *id_totals.get("healthBonus").unwrap_or(&0);
    let raw_hp = base_hp_total + id_hp;
    stats.hp = ((raw_hp as f64) * (1.0 + hp_pct as f64 / 100.0)).round() as i32;

    // ── Active set tracking ──
    let mut set_counts: HashMap<String, u8> = HashMap::new();
    for (_, item) in &equipped {
        if let Some(set_name) = item
            .set_name
            .as_ref()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        {
            *set_counts.entry(set_name.to_string()).or_default() += 1;
        }
    }
    let mut active_sets: Vec<SetBonusActive> = set_counts
        .into_iter()
        .map(|(set_name, pieces)| SetBonusActive {
            set_name,
            pieces,
            bonuses: Vec::new(),
        })
        .collect();
    active_sets.sort_by(|a, b| a.set_name.cmp(&b.set_name));
    stats.set_bonuses = active_sets;

    // ── Element defenses ──
    let base_defs: Vec<[i32; 5]> = equipped
        .iter()
        .map(|(_, item)| item.base_defenses)
        .collect();

    // Powder defense bonuses/penalties (armor only)
    let mut powder_def_bonus = [0i32; 5];
    let mut powder_def_penalty = [0i32; 5];
    for &slot in &[
        EquipmentSlot::Helmet,
        EquipmentSlot::Chestplate,
        EquipmentSlot::Leggings,
        EquipmentSlot::Boots,
    ] {
        for powder in &def.powders[slot.index()] {
            let pstats = armor_powder_stats(powder);
            powder_def_bonus[powder.element.index()] += pstats.defense_bonus;
            let opposing_idx = powder.element.opposing().index();
            powder_def_penalty[opposing_idx] += pstats.opposing_penalty;
        }
    }

    let id_def_raw = [
        *id_totals.get("rawEarthDefence").unwrap_or(&0),
        *id_totals.get("rawThunderDefence").unwrap_or(&0),
        *id_totals.get("rawWaterDefence").unwrap_or(&0),
        *id_totals.get("rawFireDefence").unwrap_or(&0),
        *id_totals.get("rawAirDefence").unwrap_or(&0),
    ];
    let id_def_pct = [
        *id_totals.get("earthDefence").unwrap_or(&0),
        *id_totals.get("thunderDefence").unwrap_or(&0),
        *id_totals.get("waterDefence").unwrap_or(&0),
        *id_totals.get("fireDefence").unwrap_or(&0),
        *id_totals.get("airDefence").unwrap_or(&0),
    ];

    let (mut elem_raw, mut elem_pct) = aggregate_element_defenses(
        &base_defs,
        &powder_def_bonus,
        &powder_def_penalty,
        &id_def_raw,
        &id_def_pct,
    );
    let resistance_buff = buffs.resistance_bonus_pct();
    if resistance_buff != 0 {
        for pct in &mut elem_pct {
            *pct += resistance_buff;
        }
    }
    let stat_boost = buffs.stat_boost_multiplier();
    if stat_boost > 1.0 {
        for raw in &mut elem_raw {
            if *raw > 0 {
                *raw = (*raw as f64 * stat_boost).round() as i32;
            }
        }
    }
    stats.element_defense_raw = elem_raw;
    stats.element_defense_pct = elem_pct;

    // ── EHP ──
    stats.ehp = calculate_ehp(stats.hp, &total_sp, &elem_pct);

    // ── Health regen ──
    stats.health_regen_raw = *id_totals.get("rawHealthRegen").unwrap_or(&0);
    stats.health_regen_pct = *id_totals.get("healthRegen").unwrap_or(&0);
    stats.effective_health_regen =
        calculate_health_regen(stats.health_regen_raw, stats.health_regen_pct, 0);

    // ── Utility stats ──
    stats.mana_regen = *id_totals.get("rawManaRegen").unwrap_or(&0);
    stats.mana_steal = *id_totals.get("manaSteal").unwrap_or(&0);
    stats.life_steal = *id_totals.get("lifeSteal").unwrap_or(&0);
    stats.walk_speed = *id_totals.get("walkSpeed").unwrap_or(&0);
    stats.sprint = *id_totals.get("sprint").unwrap_or(&0);
    stats.soul_points = *id_totals.get("soulPointRegen").unwrap_or(&0);
    stats.xp_bonus = *id_totals.get("xpBonus").unwrap_or(&0);
    stats.loot_bonus = *id_totals.get("lootBonus").unwrap_or(&0);
    stats.loot_quality = *id_totals.get("lootQuality").unwrap_or(&0);
    stats.stealing = *id_totals.get("stealing").unwrap_or(&0);
    stats.thorns = *id_totals.get("thorns").unwrap_or(&0);
    stats.reflection = *id_totals.get("reflection").unwrap_or(&0);
    stats.exploding = *id_totals.get("exploding").unwrap_or(&0);
    stats.poison = *id_totals.get("poison").unwrap_or(&0);

    // ── Damage calculations ──
    let weapon = equipped.iter().find(|(s, _)| *s == EquipmentSlot::Weapon);

    if let Some((_, weapon_item)) = weapon {
        let attack_speed = weapon_item.attack_speed.unwrap_or(AttackSpeed::Normal);
        let weapon_powders = &def.powders[EquipmentSlot::Weapon.index()];
        let external_damage_pct = buffs.outgoing_damage_bonus_pct();

        // Aggregate damage IDs
        let raw_melee = *id_totals.get("rawMainAttackDamage").unwrap_or(&0);
        let pct_damage = *id_totals.get("mainAttackDamage").unwrap_or(&0) + external_damage_pct;
        let raw_damage = *id_totals.get("rawDamage").unwrap_or(&0);
        let element_damage_pcts = [
            *id_totals.get("earthDamage").unwrap_or(&0),
            *id_totals.get("thunderDamage").unwrap_or(&0),
            *id_totals.get("waterDamage").unwrap_or(&0),
            *id_totals.get("fireDamage").unwrap_or(&0),
            *id_totals.get("airDamage").unwrap_or(&0),
        ];

        // Melee damage
        stats.melee_damage = calculate_melee_damage(
            &weapon_item.base_damages,
            attack_speed,
            weapon_powders,
            &total_sp,
            raw_melee,
            pct_damage,
            &element_damage_pcts,
            raw_damage,
        );
        stats.melee_dps = melee_dps(&stats.melee_damage, attack_speed);

        // ── Spell damage ──
        let spells = class_spells(def.class);
        let raw_spell = *id_totals.get("rawSpellDamage").unwrap_or(&0);
        let pct_spell = *id_totals.get("spellDamage").unwrap_or(&0) + external_damage_pct;
        let int_pct = skill_points_to_percentage(total_sp[2]); // Water = INT
        let raw_cost_reduction = *id_totals.get("rawSpellCost").unwrap_or(&0);

        for (i, spell_def) in spells.iter().enumerate() {
            let breakdown = calculate_spell_damage(
                spell_def,
                &weapon_item.base_damages,
                attack_speed,
                weapon_powders,
                &total_sp,
                raw_spell,
                pct_damage,
                &element_damage_pcts,
                pct_spell,
            );

            let cost = calculate_spell_cost(spell_def.base_cost, int_pct, raw_cost_reduction);

            let total_min = breakdown.total_min * spell_def.hits as f64;
            let total_max = breakdown.total_max * spell_def.hits as f64;

            stats.spells[i] = SpellDamage {
                name: spell_def.name.to_string(),
                cost,
                damage: breakdown,
                hits: spell_def.hits,
                total_damage_min: total_min,
                total_damage_max: total_max,
                dps: (total_min + total_max) / 2.0,
            };
        }

        // ── Powder specials ──
        let specials = check_powder_specials(weapon_powders);
        for special in specials {
            let qualifying: usize = weapon_powders
                .iter()
                .filter(|p| p.element == special.element && p.tier >= 4)
                .count();
            stats.powder_specials.push(PowderSpecialActive {
                name: special.name.to_string(),
                element: special.element.name().to_string(),
                damage: special.base_damage + special.per_powder_damage * qualifying as f64,
                duration: special.duration,
            });
        }
    }

    // ── Identification summary ──
    let mut id_list: Vec<(String, i32)> = id_totals.into_iter().filter(|(_, v)| *v != 0).collect();
    id_list.sort_by(|a, b| a.0.cmp(&b.0));
    stats.identifications = id_list;

    stats
}

fn class_label_for_weapon(weapon_type: &str) -> &'static str {
    match weapon_type.to_ascii_lowercase().as_str() {
        "spear" => "Warrior",
        "dagger" => "Assassin",
        "wand" => "Mage",
        "bow" => "Archer",
        "relik" => "Shaman",
        _ => "Unknown",
    }
}

fn apply_stat_boost(id_totals: &mut HashMap<String, i32>, buffs: BuffToggles) {
    let mult = buffs.stat_boost_multiplier();
    if mult <= 1.0 {
        return;
    }

    for (key, value) in id_totals.iter_mut() {
        if *value == 0 {
            continue;
        }

        if id_is_reversed(key) {
            if *value < 0 {
                *value = (*value as f64 * mult).round() as i32;
            }
        } else if *value > 0 {
            *value = (*value as f64 * mult).round() as i32;
        }
    }
}

fn id_is_reversed(key: &str) -> bool {
    matches!(
        key,
        "spellCostPct1"
            | "spellCostRaw1"
            | "spellCostPct2"
            | "spellCostRaw2"
            | "spellCostPct3"
            | "spellCostRaw3"
            | "spellCostPct4"
            | "spellCostRaw4"
            | "rawSpellCost"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builder::crafting::{crafted_entry_key, reconstruct_crafted_item};
    use crate::builder::encode::decode_build;
    use crate::items::{
        CraftMaterial, CraftRange, WynnCraftingIngredient, WynnCraftingIngredientConsumableIds,
        WynnCraftingIngredientItemIds, WynnCraftingIngredientMods, WynnCraftingRecipe,
    };

    fn sample_recipe_615() -> WynnCraftingRecipe {
        WynnCraftingRecipe {
            id: 615,
            name: "Chestplate-103-105".to_string(),
            recipe_type: "CHESTPLATE".to_string(),
            skill: "ARMOURING".to_string(),
            materials: vec![
                CraftMaterial {
                    item: "Refined Dernic Ingot".to_string(),
                    amount: 12,
                },
                CraftMaterial {
                    item: "Refined Dernic Paper".to_string(),
                    amount: 6,
                },
            ],
            health_or_damage: CraftRange {
                minimum: 2475,
                maximum: 2513,
            },
            durability: CraftRange {
                minimum: 525,
                maximum: 527,
            },
            duration: None,
            basic_duration: None,
            level: CraftRange {
                minimum: 103,
                maximum: 105,
            },
        }
    }

    fn sample_ingredient(id: u16, name: &str) -> WynnCraftingIngredient {
        WynnCraftingIngredient {
            id,
            name: name.to_string(),
            display_name: name.to_string(),
            level: 100,
            skills: vec!["ARMOURING".to_string()],
            tier: 3,
            ids: HashMap::new(),
            item_ids: WynnCraftingIngredientItemIds {
                dura: 0,
                str_req: 0,
                dex_req: 0,
                int_req: 0,
                def_req: 0,
                agi_req: 0,
            },
            consumable_ids: WynnCraftingIngredientConsumableIds {
                dura: 0,
                charges: 0,
            },
            pos_mods: WynnCraftingIngredientMods {
                left: 0,
                right: 0,
                above: 0,
                under: 0,
                touching: 0,
                not_touching: 0,
            },
        }
    }

    #[test]
    fn crafted_vector_has_no_unresolved_warning_when_data_is_available() {
        let hash = "CN0Q07z8GqGqGqGqGDntuCH2sL7h9NdGDZwpu3gmG15kmWkcHkyluz3pZQR0";
        let def = decode_build(hash, &HashMap::new()).expect("failed to decode regression hash");
        let chestplate_idx = EquipmentSlot::Chestplate.index();

        let source = match &def.equipment[chestplate_idx] {
            EquipmentEntry::Crafted { source, .. } => source,
            other => panic!("expected crafted chestplate slot, got {other:?}"),
        };

        let mut recipes = HashMap::new();
        recipes.insert(615, sample_recipe_615());

        let mut ingredients = HashMap::new();
        ingredients.insert(418, sample_ingredient(418, "Enhanced Behaviour Microchip"));
        ingredients.insert(618, sample_ingredient(618, "Mega Fern"));
        ingredients.insert(446, sample_ingredient(446, "Hellish Cinders"));

        let crafted_item = reconstruct_crafted_item(source, &recipes, &ingredients, None)
            .expect("crafted reconstruction should succeed with available datasets");
        let key = crafted_entry_key(source);
        let mut item_db = HashMap::new();
        item_db.insert(key, crafted_item);

        let stats = calculate_build(&def, &item_db, BuffToggles::default());
        assert!(
            !stats
                .warnings
                .iter()
                .any(|w| w.contains("crafted source present but unresolved")),
            "unexpected warnings: {:?}",
            stats.warnings
        );
    }

    #[test]
    fn crafted_vector_emits_unresolved_warning_when_dataset_is_missing() {
        let hash = "CN0Q07z8GqGqGqGqGDntuCH2sL7h9NdGDZwpu3gmG15kmWkcHkyluz3pZQR0";
        let def = decode_build(hash, &HashMap::new()).expect("failed to decode regression hash");
        let item_db: HashMap<String, BuilderItem> = HashMap::new();
        let stats = calculate_build(&def, &item_db, BuffToggles::default());
        assert!(
            stats
                .warnings
                .iter()
                .any(|w| w.contains("crafted source present but unresolved")),
            "expected unresolved crafted warning, got {:?}",
            stats.warnings
        );
    }
}
