use std::collections::HashMap;

use super::build::BuildDefinition;
use super::types::{AspectEntry, CraftedSourceData, Element, EquipmentEntry, Powder, WynnClass};

/// Custom Base64 alphabet used by WynnBuilder.
const BASE64_CHARS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz+-";

/// Legacy/binary discriminator used by WynnBuilder. Values <= 11 mean legacy.
const VECTOR_FLAG: u32 = 0xC;
/// Legacy compatibility decode path (existing hashes in this app and many WynnBuilder links).
const COMPAT_VERSION_V23: u32 = 23;
/// Sequoia binary build format version.
const ENCODE_VERSION_V24: u32 = 24;

/// WynnBuilder encoding index -> our internal slot index.
/// WB order: [Helmet, Chest, Legs, Boots, Ring1, Ring2, Bracelet, Necklace, Weapon]
/// Our order: [Weapon(0), Helmet(1), Chest(2), Legs(3), Boots(4), Ring1(5), Ring2(6), Bracelet(7), Necklace(8)]
const WB_TO_INTERNAL: [usize; 9] = [1, 2, 3, 4, 5, 6, 7, 8, 0];

/// WynnBuilder encoding indices that are powderable (helmet=0, chest=1, legs=2, boots=3, weapon=8).
const WB_POWDERABLE: [usize; 5] = [0, 1, 2, 3, 8];

/// A bit vector for reading/writing individual bits (LSB-first, matching WynnBuilder).
#[derive(Clone, Debug)]
pub struct BitVector {
    data: Vec<u32>,
    bit_length: usize,
}

impl BitVector {
    pub fn new() -> Self {
        Self {
            data: Vec::new(),
            bit_length: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.bit_length
    }

    /// Append a value using the specified number of bits (LSB-first).
    pub fn append(&mut self, value: u32, bit_count: usize) {
        for i in 0..bit_count {
            let bit = (value >> i) & 1;
            let word_idx = self.bit_length / 32;
            let bit_idx = self.bit_length % 32;

            if word_idx >= self.data.len() {
                self.data.push(0);
            }

            if bit == 1 {
                self.data[word_idx] |= 1 << bit_idx;
            }

            self.bit_length += 1;
        }
    }

    /// Read bits at a given offset (LSB-first).
    pub fn read_bits(&self, offset: usize, count: usize) -> u32 {
        let mut value = 0u32;
        for i in 0..count {
            let pos = offset + i;
            let word_idx = pos / 32;
            let bit_idx = pos % 32;

            if word_idx < self.data.len() {
                let bit = (self.data[word_idx] >> bit_idx) & 1;
                value |= bit << i;
            }
        }
        value
    }

    /// Convert to WynnBuilder's custom Base64 string (LSB-first: first char = bits 0-5).
    pub fn to_base64(&self) -> String {
        let mut result = String::new();
        let mut pos = 0;

        while pos < self.bit_length {
            let remaining = self.bit_length - pos;
            let bits_to_read = remaining.min(6);
            let value = self.read_bits(pos, bits_to_read);
            result.push(BASE64_CHARS[value as usize] as char);
            pos += 6;
        }

        result
    }

    /// Parse from WynnBuilder's custom Base64 string (LSB-first).
    pub fn from_base64(s: &str) -> Option<Self> {
        let mut bv = BitVector::new();

        for ch in s.chars() {
            let idx = BASE64_CHARS.iter().position(|&c| c == ch as u8)?;
            bv.append(idx as u32, 6);
        }

        Some(bv)
    }
}

/// Encode a build definition to Sequoia's binary hash format.
///
/// This remains compatible with v23 imports via `decode_build`, but exports in v24.
pub fn encode_build(def: &BuildDefinition, name_to_wb_id: &HashMap<String, u16>) -> String {
    encode_v24_build(def, name_to_wb_id)
}

/// Decode a build hash string into a BuildDefinition.
/// Supports:
/// - Legacy marker fallback (returns None)
/// - v23 compatibility decode (current legacy path in this repo)
/// - v24 Sequoia binary decode
pub fn decode_build(hash: &str, wb_id_to_name: &HashMap<u16, String>) -> Option<BuildDefinition> {
    let bv = BitVector::from_base64(hash)?;
    let mut pos = 0;

    if pos + 6 > bv.len() {
        return None;
    }
    let flag = bv.read_bits(pos, 6);
    pos += 6;

    // WynnBuilder legacy format marker. We currently do not decode legacy hashes.
    if flag <= 11 {
        return None;
    }

    if flag != VECTOR_FLAG || pos + 10 > bv.len() {
        return None;
    }

    let version = bv.read_bits(pos, 10);
    pos += 10;

    if version <= COMPAT_VERSION_V23 {
        return decode_v23_compat(&bv, pos, wb_id_to_name);
    }

    decode_v24(&bv, pos, wb_id_to_name)
}

fn encode_v24_build(def: &BuildDefinition, name_to_wb_id: &HashMap<String, u16>) -> String {
    let mut bv = BitVector::new();

    // Header: 6-bit flag + 10-bit format version
    bv.append(VECTOR_FLAG, 6);
    bv.append(ENCODE_VERSION_V24, 10);

    // Build class (3 bits)
    bv.append(class_to_bits(def.class), 3);

    // Equipment: 9 slots in WynnBuilder order
    for wb_idx in 0..9usize {
        let internal_idx = WB_TO_INTERNAL[wb_idx];
        let entry = &def.equipment[internal_idx];

        match entry {
            EquipmentEntry::Empty => {
                bv.append(0, 2); // kind = NORMAL
                bv.append(0, 13); // empty
            }
            EquipmentEntry::Normal { name } => {
                bv.append(0, 2); // kind = NORMAL
                if let Some(&wb_id) = name_to_wb_id.get(name) {
                    bv.append((wb_id + 1) as u32, 13);
                } else {
                    bv.append(0, 13);
                }
            }
            EquipmentEntry::Crafted { source, .. } => {
                bv.append(1, 2); // kind = CRAFTED (WB crafted bit payload)
                write_crafted_bits(&mut bv, source);
            }
            EquipmentEntry::Custom { hash } => {
                bv.append(2, 2); // kind = CUSTOM
                append_string(&mut bv, hash);
            }
        }

        // Powders for powderable slots
        if WB_POWDERABLE.contains(&wb_idx) {
            let powders = &def.powders[internal_idx];
            encode_powders(&mut bv, powders);
        }
    }

    // Tomes: 1-bit has_tomes (14 slots).
    let has_tomes = def.tomes.iter().any(|t| t.is_some());
    bv.append(if has_tomes { 1 } else { 0 }, 1);
    if has_tomes {
        for tome in &def.tomes {
            match tome {
                Some(name) => {
                    bv.append(1, 1);
                    append_string(&mut bv, name);
                }
                None => bv.append(0, 1),
            }
        }
    }

    // Skill points: 1-bit flag (0 = assigned, 1 = automatic)
    let has_sp = def.skill_points.iter().any(|&sp| sp != 0);
    if has_sp {
        bv.append(0, 1);
        for &sp in &def.skill_points {
            if sp != 0 {
                bv.append(0, 1); // has value
                // Encode signed 12-bit (compat with current code)
                let encoded = if sp < 0 {
                    (((-sp) as u32) | 0x800) & 0xFFF
                } else {
                    sp as u32 & 0xFFF
                };
                bv.append(encoded, 12);
            } else {
                bv.append(1, 1); // no value
            }
        }
    } else {
        bv.append(1, 1);
    }

    // Level: 1-bit max flag + optional 7-bit level
    if def.level >= 106 {
        bv.append(0, 1);
    } else {
        bv.append(1, 1);
        bv.append(def.level as u32, 7);
    }

    // Aspects: 1-bit has_aspects + slots
    let has_aspects = def.aspects.iter().any(|a| a.is_some());
    bv.append(if has_aspects { 1 } else { 0 }, 1);
    if has_aspects {
        for aspect in &def.aspects {
            match aspect {
                Some(entry) => {
                    bv.append(1, 1);
                    append_string(&mut bv, &entry.name);
                    bv.append(entry.tier.clamp(0, 15) as u32, 4);
                }
                None => bv.append(0, 1),
            }
        }
    }

    // Ability tree: 12-bit length + N * 16-bit node IDs
    let count = def.ability_tree.len().min(0xFFF);
    bv.append(count as u32, 12);
    for node in def.ability_tree.iter().take(count) {
        bv.append(*node as u32, 16);
    }

    bv.to_base64()
}

fn decode_v24(
    bv: &BitVector,
    mut pos: usize,
    wb_id_to_name: &HashMap<u16, String>,
) -> Option<BuildDefinition> {
    let mut def = BuildDefinition::default();

    if pos + 3 > bv.len() {
        return None;
    }
    def.class = bits_to_class(bv.read_bits(pos, 3)).unwrap_or(def.class);
    pos += 3;

    // Equipment block
    for wb_idx in 0..9usize {
        let internal_idx = WB_TO_INTERNAL[wb_idx];

        if pos + 2 > bv.len() {
            break;
        }
        let kind = bv.read_bits(pos, 2);
        pos += 2;

        def.equipment[internal_idx] = match kind {
            0 => {
                if pos + 13 > bv.len() {
                    EquipmentEntry::Empty
                } else {
                    let raw_id = bv.read_bits(pos, 13);
                    pos += 13;
                    if raw_id == 0 {
                        EquipmentEntry::Empty
                    } else {
                        let wb_id = (raw_id - 1) as u16;
                        if let Some(name) = wb_id_to_name.get(&wb_id) {
                            EquipmentEntry::Normal { name: name.clone() }
                        } else {
                            EquipmentEntry::Empty
                        }
                    }
                }
            }
            1 => match read_crafted_bits(bv, &mut pos) {
                Some(source) => EquipmentEntry::Crafted {
                    source,
                    display_name: None,
                },
                None => EquipmentEntry::Empty,
            },
            2 => match read_string(bv, &mut pos) {
                Some(hash) => EquipmentEntry::Custom { hash },
                None => EquipmentEntry::Empty,
            },
            _ => EquipmentEntry::Empty,
        };

        if WB_POWDERABLE.contains(&wb_idx) {
            if pos >= bv.len() {
                continue;
            }
            let has_powders = bv.read_bits(pos, 1);
            pos += 1;
            if has_powders == 1 {
                let (powders, new_pos) = decode_powders(bv, pos);
                pos = new_pos;
                def.powders[internal_idx] = powders;
            }
        }
    }

    // Tomes
    if pos < bv.len() {
        let has_tomes = bv.read_bits(pos, 1);
        pos += 1;
        if has_tomes == 1 {
            for i in 0..def.tomes.len() {
                if pos >= bv.len() {
                    break;
                }
                let used = bv.read_bits(pos, 1);
                pos += 1;
                if used == 1 {
                    if let Some(name) = read_string(bv, &mut pos) {
                        def.tomes[i] = Some(name);
                    }
                }
            }
        }
    }

    // Skill points
    if pos < bv.len() {
        let sp_flag = bv.read_bits(pos, 1);
        pos += 1;

        if sp_flag == 0 {
            for i in 0..5 {
                if pos >= bv.len() {
                    break;
                }
                let elem_flag = bv.read_bits(pos, 1);
                pos += 1;

                if elem_flag == 0 {
                    if pos + 12 > bv.len() {
                        break;
                    }
                    let raw = bv.read_bits(pos, 12);
                    pos += 12;

                    if raw & 0x800 != 0 {
                        def.skill_points[i] = -((raw & 0x7FF) as i32);
                    } else {
                        def.skill_points[i] = raw as i32;
                    }
                }
            }
        }
    }

    // Level
    if pos < bv.len() {
        let level_flag = bv.read_bits(pos, 1);
        pos += 1;

        if level_flag == 0 {
            def.level = 106;
        } else if pos + 7 <= bv.len() {
            def.level = bv.read_bits(pos, 7) as u8;
            pos += 7;
        }
    }

    // Aspects
    if pos < bv.len() {
        let has_aspects = bv.read_bits(pos, 1);
        pos += 1;

        if has_aspects == 1 {
            for i in 0..5 {
                if pos >= bv.len() {
                    break;
                }
                let used = bv.read_bits(pos, 1);
                pos += 1;
                if used == 1 {
                    if let Some(name) = read_string(bv, &mut pos) {
                        if pos + 4 > bv.len() {
                            break;
                        }
                        let tier = bv.read_bits(pos, 4) as u8;
                        pos += 4;
                        def.aspects[i] = Some(AspectEntry { name, tier });
                    }
                }
            }
        }
    }

    // Ability tree
    if pos + 12 <= bv.len() {
        let n = bv.read_bits(pos, 12) as usize;
        pos += 12;
        def.ability_tree.clear();
        for _ in 0..n {
            if pos + 16 > bv.len() {
                break;
            }
            def.ability_tree.push(bv.read_bits(pos, 16) as u16);
            pos += 16;
        }
    }

    Some(def)
}

fn decode_v23_compat(
    bv: &BitVector,
    mut pos: usize,
    wb_id_to_name: &HashMap<u16, String>,
) -> Option<BuildDefinition> {
    let mut def = BuildDefinition::default();

    // Equipment: 9 slots in WynnBuilder order
    for wb_idx in 0..9usize {
        let internal_idx = WB_TO_INTERNAL[wb_idx];

        if pos + 2 > bv.len() {
            break;
        }
        let kind = bv.read_bits(pos, 2);
        pos += 2;

        match kind {
            0 => {
                // NORMAL item
                if pos + 13 > bv.len() {
                    break;
                }
                let raw_id = bv.read_bits(pos, 13);
                pos += 13;

                if raw_id > 0 {
                    let wb_id = (raw_id - 1) as u16;
                    if let Some(name) = wb_id_to_name.get(&wb_id) {
                        def.equipment[internal_idx] = EquipmentEntry::Normal { name: name.clone() };
                    }
                }
            }
            1 => match read_crafted_bits(bv, &mut pos) {
                Some(source) => {
                    def.equipment[internal_idx] = EquipmentEntry::Crafted {
                        source,
                        display_name: None,
                    };
                }
                None => break,
            },
            2 => {
                // CUSTOM item (legacy format stores length + 6-bit chars)
                if pos + 12 > bv.len() {
                    break;
                }
                let length = bv.read_bits(pos, 12) as usize;
                pos += 12;
                if let Some(hash) = read_b64_string(bv, &mut pos, length) {
                    def.equipment[internal_idx] = EquipmentEntry::Custom { hash };
                } else {
                    pos += length.saturating_mul(6);
                }
            }
            _ => {}
        }

        // Decode powders for powderable slots
        if WB_POWDERABLE.contains(&wb_idx) {
            if pos >= bv.len() {
                continue;
            }
            let has_powders = bv.read_bits(pos, 1);
            pos += 1;
            if has_powders == 1 {
                let (powders, new_pos) = decode_powders(bv, pos);
                pos = new_pos;
                def.powders[internal_idx] = powders;
            }
        }
    }

    // Tomes: 1-bit flag
    if pos < bv.len() {
        let no_tomes = bv.read_bits(pos, 1);
        pos += 1;

        if no_tomes == 0 {
            // Has tomes in old format — skip past tome data (7 tome slots, 2 groups of 7)
            for _ in 0..14 {
                if pos >= bv.len() {
                    break;
                }
                let has_tome = bv.read_bits(pos, 1);
                pos += 1;
                if has_tome == 0 {
                    // Tome present: skip 8-bit tome ID
                    pos += 8;
                }
            }
        }
    }

    // Skill points: 1-bit flag (0 = assigned)
    if pos < bv.len() {
        let sp_flag = bv.read_bits(pos, 1);
        pos += 1;

        if sp_flag == 0 {
            for i in 0..5 {
                if pos >= bv.len() {
                    break;
                }
                let elem_flag = bv.read_bits(pos, 1);
                pos += 1;

                if elem_flag == 0 {
                    if pos + 12 > bv.len() {
                        break;
                    }
                    let raw = bv.read_bits(pos, 12);
                    pos += 12;

                    if raw & 0x800 != 0 {
                        def.skill_points[i] = -((raw & 0x7FF) as i32);
                    } else {
                        def.skill_points[i] = raw as i32;
                    }
                }
            }
        }
    }

    // Level: 1-bit flag (0 = max level)
    if pos < bv.len() {
        let level_flag = bv.read_bits(pos, 1);
        pos += 1;

        if level_flag == 0 {
            def.level = 106;
        } else if pos + 7 <= bv.len() {
            def.level = bv.read_bits(pos, 7) as u8;
            pos += 7;
        }
    }

    // Aspects: 1-bit flag — old format skip only
    if pos < bv.len() {
        let no_aspects = bv.read_bits(pos, 1);
        pos += 1;

        if no_aspects == 0 {
            for _ in 0..5 {
                if pos >= bv.len() {
                    break;
                }
                let has_aspect = bv.read_bits(pos, 1);
                pos += 1;
                if has_aspect == 0 {
                    pos += 7; // 5-bit ID + 2-bit tier
                }
            }
        }
    }

    Some(def)
}

fn class_to_bits(class: WynnClass) -> u32 {
    match class {
        WynnClass::Warrior => 0,
        WynnClass::Assassin => 1,
        WynnClass::Mage => 2,
        WynnClass::Archer => 3,
        WynnClass::Shaman => 4,
    }
}

fn bits_to_class(bits: u32) -> Option<WynnClass> {
    match bits {
        0 => Some(WynnClass::Warrior),
        1 => Some(WynnClass::Assassin),
        2 => Some(WynnClass::Mage),
        3 => Some(WynnClass::Archer),
        4 => Some(WynnClass::Shaman),
        _ => None,
    }
}

fn append_string(bv: &mut BitVector, value: &str) {
    let bytes = value.as_bytes();
    let n = bytes.len().min(0xFFF);
    bv.append(n as u32, 12);
    for b in bytes.iter().take(n) {
        bv.append(*b as u32, 8);
    }
}

fn read_string(bv: &BitVector, pos: &mut usize) -> Option<String> {
    if *pos + 12 > bv.len() {
        return None;
    }
    let n = bv.read_bits(*pos, 12) as usize;
    *pos += 12;
    if *pos + n * 8 > bv.len() {
        return None;
    }

    let mut bytes = Vec::with_capacity(n);
    for _ in 0..n {
        bytes.push(bv.read_bits(*pos, 8) as u8);
        *pos += 8;
    }
    String::from_utf8(bytes).ok()
}

/// Write WB crafted blob bits (102 bits + 6-bit alignment padding).
fn write_crafted_bits(bv: &mut BitVector, source: &CraftedSourceData) {
    let start = bv.len();

    bv.append(0, 1); // legacy flag = binary
    bv.append(2, 7); // crafted encoding version
    for id in source.ingredient_ids {
        bv.append(id as u32, 12);
    }
    bv.append(source.recipe_id as u32, 12);
    bv.append(
        source.material_tiers[0].saturating_sub(1).clamp(0, 7) as u32,
        3,
    );
    bv.append(
        source.material_tiers[1].saturating_sub(1).clamp(0, 7) as u32,
        3,
    );
    bv.append(source.attack_speed_index.clamp(0, 15) as u32, 4);

    // Pad each crafted blob to 6-bit boundary (WB behavior).
    let used = bv.len() - start;
    let pad = (6 - (used % 6)) % 6;
    if pad > 0 {
        bv.append(0, pad);
    }
}

/// Read WB crafted blob bits (102 bits + optional 6-bit alignment padding).
fn read_crafted_bits(bv: &BitVector, pos: &mut usize) -> Option<CraftedSourceData> {
    let start = *pos;

    if *pos + 8 > bv.len() {
        return None;
    }
    let _legacy = bv.read_bits(*pos, 1);
    *pos += 1;
    let _version = bv.read_bits(*pos, 7);
    *pos += 7;

    let mut ingredient_ids = [4000u16; 6];
    for id in &mut ingredient_ids {
        if *pos + 12 > bv.len() {
            return None;
        }
        *id = bv.read_bits(*pos, 12) as u16;
        *pos += 12;
    }

    if *pos + 12 + 3 + 3 + 4 > bv.len() {
        return None;
    }
    let recipe_id = bv.read_bits(*pos, 12) as u16;
    *pos += 12;

    let tier0 = (bv.read_bits(*pos, 3) as u8).saturating_add(1).clamp(1, 3);
    *pos += 3;
    let tier1 = (bv.read_bits(*pos, 3) as u8).saturating_add(1).clamp(1, 3);
    *pos += 3;

    let attack_speed_index = bv.read_bits(*pos, 4) as u8;
    *pos += 4;

    // Consume WB crafted blob alignment padding.
    let used = *pos - start;
    let pad = (6 - (used % 6)) % 6;
    if *pos + pad <= bv.len() {
        *pos += pad;
    }

    Some(CraftedSourceData {
        ingredient_ids,
        recipe_id,
        material_tiers: [tier0, tier1],
        attack_speed_index,
    })
}

fn read_b64_string(bv: &BitVector, pos: &mut usize, len: usize) -> Option<String> {
    if *pos + len * 6 > bv.len() {
        return None;
    }
    let mut out = String::with_capacity(len);
    for _ in 0..len {
        let idx = bv.read_bits(*pos, 6) as usize;
        *pos += 6;
        let ch = *BASE64_CHARS.get(idx)? as char;
        out.push(ch);
    }
    Some(out)
}

/// Encode powders using WynnBuilder's state machine format.
fn encode_powders(bv: &mut BitVector, powders: &[Powder]) {
    if powders.is_empty() {
        bv.append(0, 1); // NO_POWDERS flag
        return;
    }

    bv.append(1, 1); // HAS_POWDERS flag

    // First powder: 5-bit ID
    let first_pid = powder_id(&powders[0]);
    bv.append(first_pid as u32, 5);

    if powders.len() == 1 {
        bv.append(1, 1);
        bv.append(1, 1);
        bv.append(1, 1);
        return;
    }

    let mut prev = &powders[0];
    for i in 1..powders.len() {
        let cur = &powders[i];

        if cur.element == prev.element && cur.tier == prev.tier {
            // Same powder — use repeat
            bv.append(0, 1);
        } else {
            bv.append(1, 1);

            let prev_pid = powder_id(prev);
            let cur_pid = powder_id(cur);

            if cur.tier == prev.tier {
                // Same tier, different element — use wrap encoding
                bv.append(0, 1);
                let prev_elem = prev_pid / 6;
                let cur_elem = cur_pid / 6;
                let wrap = ((cur_elem as i32 - prev_elem as i32 - 1).rem_euclid(5)) as u32;
                bv.append(wrap, 2);
            } else {
                // Different powder entirely
                bv.append(1, 1);
                bv.append(0, 1);
                bv.append(cur_pid as u32, 5);
            }
        }

        prev = cur;

        if i == powders.len() - 1 {
            bv.append(1, 1);
            bv.append(1, 1);
            bv.append(1, 1);
        }
    }
}

/// Decode powders using WynnBuilder's state machine format.
fn decode_powders(bv: &BitVector, mut pos: usize) -> (Vec<Powder>, usize) {
    let mut powders = Vec::new();

    if pos + 5 > bv.len() {
        return (powders, pos);
    }

    // First powder: 5-bit ID
    let mut prev_pid = bv.read_bits(pos, 5) as u8;
    pos += 5;

    if let Some(p) = powder_from_id(prev_pid) {
        powders.push(p);
    }

    loop {
        if pos >= bv.len() {
            break;
        }

        let repeat_op = bv.read_bits(pos, 1);
        pos += 1;

        if repeat_op == 0 {
            if let Some(p) = powder_from_id(prev_pid) {
                powders.push(p);
            }
        } else {
            if pos >= bv.len() {
                break;
            }
            let tier_op = bv.read_bits(pos, 1);
            pos += 1;

            if tier_op == 0 {
                if pos + 2 > bv.len() {
                    break;
                }
                let wrap = bv.read_bits(pos, 2) as u8;
                pos += 2;

                let prev_elem = prev_pid / 6;
                let prev_tier_offset = prev_pid % 6;
                let new_elem = (prev_elem + wrap + 1) % 5;
                prev_pid = new_elem * 6 + prev_tier_offset;

                if let Some(p) = powder_from_id(prev_pid) {
                    powders.push(p);
                }
            } else {
                if pos >= bv.len() {
                    break;
                }
                let change_op = bv.read_bits(pos, 1);
                pos += 1;

                if change_op == 1 {
                    break;
                }

                if pos + 5 > bv.len() {
                    break;
                }
                prev_pid = bv.read_bits(pos, 5) as u8;
                pos += 5;

                if let Some(p) = powder_from_id(prev_pid) {
                    powders.push(p);
                }
            }
        }
    }

    (powders, pos)
}

/// Compute WynnBuilder powder ID: element_index * 6 + (tier - 1)
fn powder_id(p: &Powder) -> u8 {
    p.element.index() as u8 * 6 + (p.tier - 1)
}

/// Convert WynnBuilder powder ID back to a Powder.
fn powder_from_id(pid: u8) -> Option<Powder> {
    let elem_idx = (pid / 6) as usize;
    let tier = (pid % 6) + 1;
    if elem_idx >= 5 || tier > 6 {
        return None;
    }
    Some(Powder::new(Element::ALL[elem_idx], tier))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bitvector_lsb_first_roundtrip() {
        let mut bv = BitVector::new();
        bv.append(0b101, 3);
        bv.append(0b11001, 5);
        bv.append(0xFF, 8);

        assert_eq!(bv.read_bits(0, 3), 0b101);
        assert_eq!(bv.read_bits(3, 5), 0b11001);
        assert_eq!(bv.read_bits(8, 8), 0xFF);
    }

    #[test]
    fn test_base64_roundtrip() {
        let mut bv = BitVector::new();
        bv.append(42, 8);
        bv.append(123, 8);
        bv.append(255, 8);

        let encoded = bv.to_base64();
        let decoded = BitVector::from_base64(&encoded).unwrap();

        assert_eq!(decoded.read_bits(0, 8), 42);
        assert_eq!(decoded.read_bits(8, 8), 123);
        assert_eq!(decoded.read_bits(16, 8), 255);
    }

    #[test]
    fn test_base64_lsb_ordering() {
        let mut bv = BitVector::new();
        bv.append(0xC, 6);
        let s = bv.to_base64();
        assert_eq!(s, "C");
    }

    #[test]
    fn test_powder_id_roundtrip() {
        for elem in Element::ALL {
            for tier in 1..=6u8 {
                let p = Powder::new(elem, tier);
                let pid = powder_id(&p);
                let recovered = powder_from_id(pid).unwrap();
                assert_eq!(recovered.element, elem);
                assert_eq!(recovered.tier, tier);
            }
        }
    }

    #[test]
    fn test_decode_known_hash_header() {
        // A known WynnBuilder binary hash in v23 format.
        let hash = "CN0G7WM3HWHoJ263H2e1H2RY482CIUImO8I0D8I8Ja0HGKYRIKYRIK2d2SY441H9k9H9k9H9SAm9IG44buc4buc4bmfOc81HGKYRIKYRIK2dISY4W9l5kyUbxt5NmD";
        let bv = BitVector::from_base64(hash).unwrap();

        let flag = bv.read_bits(0, 6);
        assert_eq!(flag, 0xC);

        let version = bv.read_bits(6, 10);
        assert_eq!(version, 23);

        let kind = bv.read_bits(16, 2);
        assert_eq!(kind, 0);

        let raw_id = bv.read_bits(18, 13);
        assert_eq!(raw_id, 464);
    }

    #[test]
    fn test_v24_encode_decode_roundtrip() {
        let mut name_to_id = HashMap::new();
        let mut id_to_name = HashMap::new();

        name_to_id.insert("TestHelmet".to_string(), 100u16);
        id_to_name.insert(100u16, "TestHelmet".to_string());

        name_to_id.insert("TestWeapon".to_string(), 200u16);
        id_to_name.insert(200u16, "TestWeapon".to_string());

        let mut def = BuildDefinition::default();
        def.class = WynnClass::Archer;
        def.equipment[1] = EquipmentEntry::Normal {
            name: "TestHelmet".to_string(),
        };
        def.equipment[0] = EquipmentEntry::Normal {
            name: "TestWeapon".to_string(),
        };
        def.equipment[7] = EquipmentEntry::Custom {
            hash: "CiHash".to_string(),
        };
        def.equipment[8] = EquipmentEntry::Crafted {
            source: CraftedSourceData {
                ingredient_ids: [1, 2, 3, 4, 5, 4000],
                recipe_id: 88,
                material_tiers: [2, 3],
                attack_speed_index: 1,
            },
            display_name: Some("Crafted Spear".to_string()),
        };
        def.level = 103;
        def.skill_points = [100, 50, 0, 0, 25];
        def.tomes[0] = Some("Tome of Testing".to_string());
        def.aspects[0] = Some(AspectEntry {
            name: "Static".to_string(),
            tier: 3,
        });
        def.ability_tree = vec![12, 44, 1024];

        let hash = encode_build(&def, &name_to_id);
        let decoded = decode_build(&hash, &id_to_name).unwrap();

        assert_eq!(decoded.class, WynnClass::Archer);
        assert_eq!(decoded.equipment[1], def.equipment[1]);
        assert_eq!(decoded.equipment[0], def.equipment[0]);
        assert_eq!(decoded.equipment[7], def.equipment[7]);
        assert_eq!(
            decoded.equipment[8],
            EquipmentEntry::Crafted {
                source: CraftedSourceData {
                    ingredient_ids: [1, 2, 3, 4, 5, 4000],
                    recipe_id: 88,
                    material_tiers: [2, 3],
                    attack_speed_index: 1,
                },
                display_name: None,
            }
        );
        assert_eq!(decoded.level, 103);
        assert_eq!(decoded.skill_points, [100, 50, 0, 0, 25]);
        assert_eq!(decoded.tomes[0].as_deref(), Some("Tome of Testing"));
        assert_eq!(
            decoded.aspects[0].as_ref().map(|a| a.name.as_str()),
            Some("Static")
        );
        assert_eq!(decoded.aspects[0].as_ref().map(|a| a.tier), Some(3));
        assert_eq!(decoded.ability_tree, vec![12, 44, 1024]);
    }

    #[test]
    fn test_v23_compat_decode_still_works() {
        let hash = "CN0G7WM3HWHoJ263H2e1H2RY482CIUImO8I0D8I8Ja0HGKYRIKYRIK2d2SY441H9k9H9k9H9SAm9IG44buc4buc4bmfOc81HGKYRIKYRIK2dISY4W9l5kyUbxt5NmD";

        let mut id_to_name = HashMap::new();
        id_to_name.insert(463u16, "Caesura".to_string());

        let def = decode_build(hash, &id_to_name).unwrap();
        assert!(matches!(def.equipment[1], EquipmentEntry::Normal { .. }));
    }

    #[test]
    fn test_v23_decode_crafted_slot_from_wynnbuilder_hash() {
        // Regression vector reported by users: crafted chestplate in v23 hash.
        let hash = "CN0Q07z8GqGqGqGqGDntuCH2sL7h9NdGDZwpu3gmG15kmWkcHkyluz3pZQR0";

        // Minimal id map; crafted decoding is independent from item name resolution.
        let id_to_name = HashMap::new();
        let def = decode_build(hash, &id_to_name).unwrap();

        match &def.equipment[2] {
            EquipmentEntry::Crafted {
                source,
                display_name,
            } => {
                assert_eq!(source.ingredient_ids, [418, 418, 418, 418, 618, 446]);
                assert_eq!(source.recipe_id, 615);
                assert_eq!(source.material_tiers, [3, 3]);
                assert_eq!(source.attack_speed_index, 0);
                assert!(display_name.is_none());
            }
            other => panic!("expected crafted chestplate slot, got {other:?}"),
        }
    }
}
