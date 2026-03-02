use std::collections::HashMap;

use super::item::BuilderItem;
use super::types::{AttackSpeed, CraftedSourceData, IdRange, WynnClass};
use crate::items::{WynnCraftingIngredient, WynnCraftingRecipe};

const WB_B64: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz+-";
const EMPTY_INGREDIENT_ID: u16 = 4000;

const TIER_TO_MULT: [f64; 4] = [0.0, 1.0, 1.25, 1.4];

const WEAPON_TYPES: &[&str] = &["SPEAR", "BOW", "WAND", "DAGGER", "RELIK"];
const ARMOR_TYPES: &[&str] = &["HELMET", "CHESTPLATE", "LEGGINGS", "BOOTS"];
const ACCESSORY_TYPES: &[&str] = &["RING", "BRACELET", "NECKLACE"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CraftAttackSpeed {
    Slow,
    Normal,
    Fast,
}

impl CraftAttackSpeed {
    fn from_index(i: u8) -> Self {
        match i {
            0 => CraftAttackSpeed::Slow,
            2 => CraftAttackSpeed::Fast,
            _ => CraftAttackSpeed::Normal,
        }
    }

    fn to_attack_speed(self) -> AttackSpeed {
        match self {
            CraftAttackSpeed::Slow => AttackSpeed::Slow,
            CraftAttackSpeed::Normal => AttackSpeed::Normal,
            CraftAttackSpeed::Fast => AttackSpeed::Fast,
        }
    }
}

#[derive(Clone, Debug)]
struct CraftResult {
    item_type: String,
    item_category: String,
    level: i32,
    powder_slots: u8,
    base_health: i32,
    base_damage: (i32, i32),
    attack_speed: Option<AttackSpeed>,
    skill_reqs: [i32; 5],
    ids: HashMap<String, (i32, i32)>,
}

/// Encode crafted source as a WB-compatible `CR-` hash.
pub fn encode_crafted_hash(source: &CraftedSourceData) -> String {
    let mut bw = BitWriter::new();
    bw.write(0, 1); // binary flag
    bw.write(2, 7); // crafted encoding version
    for id in source.ingredient_ids {
        bw.write(id as u32, 12);
    }
    bw.write(source.recipe_id as u32, 12);
    bw.write(source.material_tiers[0].saturating_sub(1) as u32, 3);
    bw.write(source.material_tiers[1].saturating_sub(1) as u32, 3);
    bw.write(source.attack_speed_index as u32, 4);
    format!("CR-{}", bw.to_base64())
}

/// Stable lookup key for reconstructed crafted items inside runtime item maps.
pub fn crafted_entry_key(source: &CraftedSourceData) -> String {
    let cr = encode_crafted_hash(source);
    format!("Crafted#{}", cr.trim_start_matches("CR-"))
}

/// Decode a WB-compatible crafted hash (with optional `CR-` prefix).
pub fn decode_crafted_hash(hash: &str) -> Option<CraftedSourceData> {
    let raw = hash
        .strip_prefix("CR-")
        .or_else(|| hash.strip_prefix("cr-"))
        .unwrap_or(hash);

    if raw.len() < 17 {
        return None;
    }

    let mut cursor = BitCursor::from_b64(raw)?;
    let _legacy = cursor.read(1)?;
    let _version = cursor.read(7)?;

    let mut ingredient_ids = [EMPTY_INGREDIENT_ID; 6];
    for id in &mut ingredient_ids {
        *id = cursor.read(12)? as u16;
    }

    let recipe_id = cursor.read(12)? as u16;
    let tier0 = (cursor.read(3)? as u8).saturating_add(1);
    let tier1 = (cursor.read(3)? as u8).saturating_add(1);
    let attack_speed_index = cursor.read(4)? as u8;

    Some(CraftedSourceData {
        ingredient_ids,
        recipe_id,
        material_tiers: [tier0.clamp(1, 3), tier1.clamp(1, 3)],
        attack_speed_index,
    })
}

/// Reconstruct a crafted item into the same calculation representation as normal items.
pub fn reconstruct_crafted_item(
    source: &CraftedSourceData,
    recipes: &HashMap<u16, WynnCraftingRecipe>,
    ingredients: &HashMap<u16, WynnCraftingIngredient>,
    display_name: Option<&str>,
) -> Option<BuilderItem> {
    let recipe = recipes.get(&source.recipe_id)?;
    let result = calculate_craft_result(source, recipe, ingredients)?;

    // Convert IDs into BuilderItem identification map
    let mut ids: HashMap<String, IdRange> = HashMap::new();
    for (key, (min, max)) in result.ids {
        if min == 0 && max == 0 {
            continue;
        }
        ids.insert(key, IdRange { min, raw: max, max });
    }

    let name = display_name
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| crafted_entry_key(source));

    let class_req = match result.item_type.as_str() {
        "spear" => Some(WynnClass::Warrior),
        "bow" => Some(WynnClass::Archer),
        "wand" => Some(WynnClass::Mage),
        "dagger" => Some(WynnClass::Assassin),
        "relik" => Some(WynnClass::Shaman),
        _ => None,
    };

    let mut skill_bonuses = [0i32; 5];
    skill_bonuses[0] = ids.get("rawStrength").map(|v| v.raw).unwrap_or(0);
    skill_bonuses[1] = ids.get("rawDexterity").map(|v| v.raw).unwrap_or(0);
    skill_bonuses[2] = ids.get("rawIntelligence").map(|v| v.raw).unwrap_or(0);
    skill_bonuses[3] = ids.get("rawDefence").map(|v| v.raw).unwrap_or(0);
    skill_bonuses[4] = ids.get("rawAgility").map(|v| v.raw).unwrap_or(0);

    Some(BuilderItem {
        internal_name: name,
        item_type: result.item_category,
        sub_type: Some(result.item_type),
        rarity: Some("crafted".to_string()),
        level: result.level,
        attack_speed: result.attack_speed,
        powder_slots: result.powder_slots,
        base_damages: [result.base_damage, (0, 0), (0, 0), (0, 0), (0, 0), (0, 0)],
        base_health: result.base_health,
        base_defenses: [0; 5],
        identifications: ids,
        skill_bonuses,
        requirements: super::types::ItemRequirements {
            level: result.level,
            class: class_req,
            skills: result.skill_reqs,
            quest: None,
        },
        set_name: None,
        major_ids: Vec::new(),
        restrictions: Vec::new(),
    })
}

fn calculate_craft_result(
    source: &CraftedSourceData,
    recipe: &WynnCraftingRecipe,
    ingredients: &HashMap<u16, WynnCraftingIngredient>,
) -> Option<CraftResult> {
    let recipe_type_upper = recipe.recipe_type.to_ascii_uppercase();

    let is_weapon = WEAPON_TYPES.contains(&recipe_type_upper.as_str());
    let is_armor = ARMOR_TYPES.contains(&recipe_type_upper.as_str());
    let is_accessory = ACCESSORY_TYPES.contains(&recipe_type_upper.as_str());

    if !(is_weapon || is_armor || is_accessory) {
        return None;
    }

    let mut slots: [Option<&WynnCraftingIngredient>; 6] = [None, None, None, None, None, None];
    for (idx, id) in source.ingredient_ids.iter().enumerate() {
        if *id != EMPTY_INGREDIENT_ID {
            slots[idx] = ingredients.get(id);
        }
    }

    let effect = calc_effectiveness(&slots);

    let amounts = [
        recipe
            .materials
            .first()
            .map(|m| m.amount)
            .unwrap_or(1)
            .max(1) as f64,
        recipe
            .materials
            .get(1)
            .map(|m| m.amount)
            .unwrap_or(1)
            .max(1) as f64,
    ];

    let mt0 = source.material_tiers[0].clamp(1, 3) as usize;
    let mt1 = source.material_tiers[1].clamp(1, 3) as usize;
    let mat_mult = (TIER_TO_MULT[mt0] * amounts[0] + TIER_TO_MULT[mt1] * amounts[1])
        / (amounts[0] + amounts[1]);

    let mut durability_min = recipe.durability.minimum as f64 * mat_mult;
    let mut durability_max = recipe.durability.maximum as f64 * mat_mult;

    let level_min = recipe.level.minimum;
    let level_max = recipe.level.maximum;

    let powder_slots = if is_weapon || is_armor {
        if level_min < 30 {
            1
        } else if level_min < 70 {
            2
        } else {
            3
        }
    } else {
        0
    };

    let mut base_health = 0;
    let mut base_damage = (0, 0);

    if is_armor {
        base_health = (recipe.health_or_damage.maximum as f64 * mat_mult).floor() as i32;
    } else if is_weapon {
        let speed = CraftAttackSpeed::from_index(source.attack_speed_index);
        let mut ratio = 2.05;
        match speed {
            CraftAttackSpeed::Slow => ratio /= 1.5,
            CraftAttackSpeed::Normal => ratio = 1.0,
            CraftAttackSpeed::Fast => ratio /= 2.5,
        }

        let low = ((recipe.health_or_damage.minimum as f64 * mat_mult).floor() * ratio).floor();
        let high = ((recipe.health_or_damage.maximum as f64 * mat_mult).floor() * ratio).floor();

        base_damage = ((low * 0.9).floor() as i32, (high * 1.1).floor() as i32);
    }

    let mut reqs = [0i32; 5];
    let mut id_mins: HashMap<String, i32> = HashMap::new();
    let mut id_maxs: HashMap<String, i32> = HashMap::new();

    for (n, maybe_ing) in slots.iter().enumerate() {
        let Some(ing) = maybe_ing else {
            continue;
        };

        let eff_mult = ((effect[n] as f64 / 100.0) * 100.0).round() / 100.0;

        reqs[0] = (reqs[0] as f64 + ing.item_ids.str_req as f64 * eff_mult).round() as i32;
        reqs[1] = (reqs[1] as f64 + ing.item_ids.dex_req as f64 * eff_mult).round() as i32;
        reqs[2] = (reqs[2] as f64 + ing.item_ids.int_req as f64 * eff_mult).round() as i32;
        reqs[3] = (reqs[3] as f64 + ing.item_ids.def_req as f64 * eff_mult).round() as i32;
        reqs[4] = (reqs[4] as f64 + ing.item_ids.agi_req as f64 * eff_mult).round() as i32;

        durability_min += ing.item_ids.dura as f64;
        durability_max += ing.item_ids.dura as f64;

        for (key, range) in &ing.ids {
            if range.minimum == 0 && range.maximum == 0 {
                continue;
            }
            let mut rolls = [
                (range.minimum as f64 * eff_mult).floor() as i32,
                (range.maximum as f64 * eff_mult).floor() as i32,
            ];
            rolls.sort();

            *id_mins.entry(key.clone()).or_insert(0) += rolls[0];
            *id_maxs.entry(key.clone()).or_insert(0) += rolls[1];
        }
    }

    let _ = durability_min.max(1.0).floor() as i32;
    let _ = durability_max.max(1.0).floor() as i32;

    let mut converted: HashMap<String, (i32, i32)> = HashMap::new();
    for (key, max_val) in id_maxs {
        let min_val = id_mins.get(&key).copied().unwrap_or(0);
        if min_val == 0 && max_val == 0 {
            continue;
        }
        let mapped = map_ingred_stat_key(&key);
        converted
            .entry(mapped.to_string())
            .and_modify(|(mn, mx)| {
                *mn += min_val;
                *mx += max_val;
            })
            .or_insert((min_val, max_val));
    }

    Some(CraftResult {
        item_type: recipe_type_upper.to_ascii_lowercase(),
        item_category: if is_weapon {
            "weapon".to_string()
        } else if is_accessory {
            "accessory".to_string()
        } else {
            "armour".to_string()
        },
        level: level_max,
        powder_slots,
        base_health,
        base_damage,
        attack_speed: if is_weapon {
            Some(CraftAttackSpeed::from_index(source.attack_speed_index).to_attack_speed())
        } else {
            None
        },
        skill_reqs: reqs,
        ids: converted,
    })
}

fn map_ingred_stat_key(key: &str) -> &str {
    match key {
        "damPct" => "mainAttackDamage",
        "eDamPct" => "earthDamage",
        "tDamPct" => "thunderDamage",
        "wDamPct" => "waterDamage",
        "fDamPct" => "fireDamage",
        "aDamPct" => "airDamage",
        "eDefPct" => "earthDefence",
        "tDefPct" => "thunderDefence",
        "wDefPct" => "waterDefence",
        "fDefPct" => "fireDefence",
        "aDefPct" => "airDefence",
        "sdPct" => "spellDamage",
        "sdRaw" => "rawSpellDamage",
        "mdPct" => "mainAttackDamage",
        "mdRaw" => "rawMainAttackDamage",
        "mr" => "rawManaRegen",
        "ms" => "manaSteal",
        "ls" => "lifeSteal",
        "hprPct" => "healthRegen",
        "hprRaw" => "rawHealthRegen",
        "spd" => "walkSpeed",
        "xpb" => "xpBonus",
        "lb" => "lootBonus",
        "lq" => "lootQuality",
        "spRegen" => "soulPointRegen",
        "eSteal" => "stealing",
        "expd" => "exploding",
        "poison" => "poison",
        "thorns" => "thorns",
        "ref" => "reflection",
        "healPct" => "healingBonus",
        "hpBonus" => "rawHealth",
        "str" => "rawStrength",
        "dex" => "rawDexterity",
        "int" => "rawIntelligence",
        "def" => "rawDefence",
        "agi" => "rawAgility",
        _ => key,
    }
}

fn calc_effectiveness(slots: &[Option<&WynnCraftingIngredient>; 6]) -> [i32; 6] {
    let mut eff = [[100i32; 2]; 3];

    for n in 0..6 {
        let Some(ing) = slots[n] else {
            continue;
        };

        let i = n / 2;
        let j = n % 2;

        let m = &ing.pos_mods;

        if m.above != 0 {
            for row in eff.iter_mut().take(i).rev() {
                row[j] += m.above;
            }
        }
        if m.under != 0 {
            for row in eff.iter_mut().skip(i + 1) {
                row[j] += m.under;
            }
        }
        if m.left != 0 && j == 1 {
            eff[i][0] += m.left;
        }
        if m.right != 0 && j == 0 {
            eff[i][1] += m.right;
        }
        if m.touching != 0 {
            for (k, row) in eff.iter_mut().enumerate() {
                for (l, cell) in row.iter_mut().enumerate() {
                    if (k as i32 - i as i32).abs() + (l as i32 - j as i32).abs() == 1 {
                        *cell += m.touching;
                    }
                }
            }
        }
        if m.not_touching != 0 {
            for (k, row) in eff.iter_mut().enumerate() {
                for (l, cell) in row.iter_mut().enumerate() {
                    let di = (k as i32 - i as i32).abs();
                    let dj = (l as i32 - j as i32).abs();
                    if di > 1 || (di == 1 && dj == 1) {
                        *cell += m.not_touching;
                    }
                }
            }
        }
    }

    [
        eff[0][0], eff[0][1], eff[1][0], eff[1][1], eff[2][0], eff[2][1],
    ]
}

#[derive(Default)]
struct BitWriter {
    bits: Vec<u8>,
}

impl BitWriter {
    fn new() -> Self {
        Self { bits: Vec::new() }
    }

    fn write(&mut self, value: u32, num_bits: usize) {
        for i in 0..num_bits {
            self.bits.push(((value >> i) & 1) as u8);
        }
    }

    fn to_base64(&self) -> String {
        let mut bits = self.bits.clone();
        while bits.len() % 6 != 0 {
            bits.push(0);
        }

        let mut out = String::new();
        for chunk in bits.chunks(6) {
            let mut v = 0usize;
            for (i, b) in chunk.iter().enumerate() {
                v |= (*b as usize) << i;
            }
            out.push(WB_B64[v] as char);
        }
        out
    }
}

struct BitCursor {
    bits: Vec<u8>,
    pos: usize,
}

impl BitCursor {
    fn from_b64(s: &str) -> Option<Self> {
        let mut bits = Vec::with_capacity(s.len() * 6);
        for ch in s.bytes() {
            let idx = WB_B64.iter().position(|&c| c == ch)? as u8;
            for bit in 0..6 {
                bits.push((idx >> bit) & 1);
            }
        }
        Some(Self { bits, pos: 0 })
    }

    fn read(&mut self, n: usize) -> Option<u32> {
        if self.pos + n > self.bits.len() {
            return None;
        }
        let mut out = 0u32;
        for i in 0..n {
            out |= (self.bits[self.pos + i] as u32) << i;
        }
        self.pos += n;
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::{
        CraftMaterial, CraftRange, WynnCraftingIngredient, WynnCraftingIngredientConsumableIds,
        WynnCraftingIngredientItemIds, WynnCraftingIngredientMods, WynnCraftingRecipe,
    };
    use std::collections::HashMap;

    #[test]
    fn crafted_hash_roundtrip() {
        let src = CraftedSourceData {
            ingredient_ids: [1, 2, 3, 4, 5, 4000],
            recipe_id: 77,
            material_tiers: [2, 3],
            attack_speed_index: 1,
        };

        let hash = encode_crafted_hash(&src);
        assert!(hash.starts_with("CR-"));
        let decoded = decode_crafted_hash(&hash).unwrap();
        assert_eq!(decoded, src);
    }

    #[test]
    fn crafted_hash_accepts_raw_b64_without_prefix() {
        let src = CraftedSourceData {
            ingredient_ids: [4000, 4000, 4000, 4000, 4000, 4000],
            recipe_id: 51,
            material_tiers: [1, 1],
            attack_speed_index: 0,
        };
        let hash = encode_crafted_hash(&src);
        let decoded = decode_crafted_hash(hash.trim_start_matches("CR-")).unwrap();
        assert_eq!(decoded.recipe_id, 51);
    }

    #[test]
    fn attack_speed_index_mapping_is_stable() {
        assert_eq!(CraftAttackSpeed::from_index(0), CraftAttackSpeed::Slow);
        assert_eq!(CraftAttackSpeed::from_index(1), CraftAttackSpeed::Normal);
        assert_eq!(CraftAttackSpeed::from_index(2), CraftAttackSpeed::Fast);
        assert_eq!(CraftAttackSpeed::from_index(9), CraftAttackSpeed::Normal);
    }

    #[test]
    fn reconstruct_known_wynnbuilder_crafted_chestplate_vector() {
        // Derived from reported WB hash:
        // CN0Q07z8GqGqGqGqGDntuCH2sL7h9NdGDZwpu3gmG15kmWkcHkyluz3pZQR0
        let source = CraftedSourceData {
            ingredient_ids: [418, 418, 418, 418, 618, 446],
            recipe_id: 615,
            material_tiers: [3, 3],
            attack_speed_index: 0,
        };

        let recipe = WynnCraftingRecipe {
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
        };

        let mut recipes = HashMap::new();
        recipes.insert(recipe.id, recipe);

        let make_ing = |id: u16, name: &str| WynnCraftingIngredient {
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
        };

        let mut ingredients = HashMap::new();
        ingredients.insert(418, make_ing(418, "Enhanced Behaviour Microchip"));
        ingredients.insert(618, make_ing(618, "Mega Fern"));
        ingredients.insert(446, make_ing(446, "Hellish Cinders"));

        let rebuilt = reconstruct_crafted_item(&source, &recipes, &ingredients, None);
        assert!(
            rebuilt.is_some(),
            "crafted reconstruction unexpectedly failed"
        );
        let item = rebuilt.unwrap();
        assert_eq!(item.item_type, "armour");
        assert_eq!(item.sub_type.as_deref(), Some("chestplate"));
        assert_eq!(item.level, 105);
    }
}
