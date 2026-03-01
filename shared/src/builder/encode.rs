use std::collections::HashMap;

use super::build::BuildDefinition;
use super::types::{Element, Powder};

/// Custom Base64 alphabet used by WynnBuilder.
const BASE64_CHARS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz+-";

/// WynnBuilder encoding version (v23 = 2.1.6.0).
const ENCODE_VERSION: u32 = 23;
const VECTOR_FLAG: u32 = 0xC;

/// WynnBuilder encoding index -> our internal slot index.
/// WB order: [Helmet, Chest, Legs, Boots, Ring1, Ring2, Bracelet, Necklace, Weapon]
/// Our order: [Weapon(0), Helmet(1), Chest(2), Legs(3), Boots(4), Ring1(5), Ring2(6), Bracelet(7), Necklace(8)]
const WB_TO_INTERNAL: [usize; 9] = [1, 2, 3, 4, 5, 6, 7, 8, 0];

/// Our internal slot index -> WynnBuilder encoding index.
#[allow(dead_code)]
const INTERNAL_TO_WB: [usize; 9] = [8, 0, 1, 2, 3, 4, 5, 6, 7];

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

    pub fn is_empty(&self) -> bool {
        self.bit_length == 0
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
            // No padding needed for LSB-first: short final chunk is just the low bits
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

/// Encode a build definition to a WynnBuilder-compatible hash string.
pub fn encode_build(
    def: &BuildDefinition,
    name_to_wb_id: &HashMap<String, u16>,
) -> String {
    let mut bv = BitVector::new();

    // Header: 6-bit flag + 10-bit version
    bv.append(VECTOR_FLAG, 6);
    bv.append(ENCODE_VERSION, 10);

    // Equipment: 9 slots in WynnBuilder order
    for wb_idx in 0..9usize {
        let internal_idx = WB_TO_INTERNAL[wb_idx];
        let item_name = &def.equipment[internal_idx];

        match item_name {
            Some(name) => {
                if let Some(&wb_id) = name_to_wb_id.get(name) {
                    bv.append(0, 2); // kind = NORMAL
                    bv.append((wb_id + 1) as u32, 13); // ID (0 = empty, so actual = wb_id + 1)
                } else {
                    bv.append(0, 2); // kind = NORMAL
                    bv.append(0, 13); // empty
                }
            }
            None => {
                bv.append(0, 2); // kind = NORMAL
                bv.append(0, 13); // empty
            }
        }

        // Powders for powderable slots
        if WB_POWDERABLE.contains(&wb_idx) {
            let powders = &def.powders[internal_idx];
            encode_powders(&mut bv, powders);
        }
    }

    // Tomes: 1-bit flag (1 = no tomes)
    bv.append(1, 1);

    // Skill points: 1-bit flag (0 = assigned, 1 = not assigned)
    let has_sp = def.skill_points.iter().any(|&sp| sp != 0);
    if has_sp {
        bv.append(0, 1); // 0 = assigned
        for &sp in &def.skill_points {
            if sp != 0 {
                bv.append(0, 1); // 0 = has value for this element
                // Encode as signed 12-bit
                let encoded = if sp < 0 {
                    (((-sp) as u32) | 0x800) & 0xFFF
                } else {
                    sp as u32 & 0xFFF
                };
                bv.append(encoded, 12);
            } else {
                bv.append(1, 1); // 1 = no value for this element
            }
        }
    } else {
        bv.append(1, 1); // 1 = not assigned
    }

    // Level: 1-bit flag (0 = max level, 1 = custom level)
    if def.level >= 106 {
        bv.append(0, 1); // 0 = max level
    } else {
        bv.append(1, 1); // 1 = custom level
        bv.append(def.level as u32, 7);
    }

    // Aspects: 1-bit flag (1 = no aspects)
    bv.append(1, 1);

    bv.to_base64()
}

/// Decode a WynnBuilder hash string into a BuildDefinition.
pub fn decode_build(
    hash: &str,
    wb_id_to_name: &HashMap<u16, String>,
) -> Option<BuildDefinition> {
    let bv = BitVector::from_base64(hash)?;
    let mut pos = 0;

    // Header
    let flag = bv.read_bits(pos, 6);
    pos += 6;
    if flag != VECTOR_FLAG {
        return None;
    }

    let _version = bv.read_bits(pos, 10);
    pos += 10;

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
                        def.equipment[internal_idx] = Some(name.clone());
                    }
                }
            }
            1 => {
                // CRAFTED item — skip past crafted sub-encoding
                pos = skip_crafted_item(&bv, pos);
            }
            2 => {
                // CUSTOM item — read 12-bit length, skip length*6 bits
                if pos + 12 > bv.len() {
                    break;
                }
                let length = bv.read_bits(pos, 12) as usize;
                pos += 12;
                pos += length * 6;
            }
            _ => {
                // kind=3: reserved, skip
            }
        }

        // Decode powders for powderable slots
        if WB_POWDERABLE.contains(&wb_idx) {
            if pos >= bv.len() {
                continue;
            }
            let has_powders = bv.read_bits(pos, 1);
            pos += 1;
            if has_powders == 1 {
                let (powders, new_pos) = decode_powders(&bv, pos);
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
            // Has tomes — skip past tome data (7 tome slots, 2 groups of 7)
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
            // Has skill points
            for i in 0..5 {
                if pos >= bv.len() {
                    break;
                }
                let elem_flag = bv.read_bits(pos, 1);
                pos += 1;

                if elem_flag == 0 {
                    // Has value for this element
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

    // Aspects: 1-bit flag — just skip
    if pos < bv.len() {
        let no_aspects = bv.read_bits(pos, 1);
        pos += 1;

        if no_aspects == 0 {
            // Has aspects — skip 5 aspect slots
            for _ in 0..5 {
                if pos >= bv.len() {
                    break;
                }
                let has_aspect = bv.read_bits(pos, 1);
                pos += 1;
                if has_aspect == 0 {
                    // Skip 5-bit ID + 2-bit tier
                    pos += 7;
                }
            }
        }
    }

    // Remaining bits are ability tree (not decoded)
    let _ = pos;

    Some(def)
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
        // End after first powder
        bv.append(1, 1); // no repeat
        bv.append(1, 1); // change
        bv.append(1, 1); // end
        return;
    }

    let mut prev = &powders[0];
    for i in 1..powders.len() {
        let cur = &powders[i];

        if cur.element == prev.element && cur.tier == prev.tier {
            // Same powder — use repeat
            bv.append(0, 1); // REPEAT_OP = 0 (repeat)
        } else {
            bv.append(1, 1); // REPEAT_OP = 1 (no repeat)

            let prev_pid = powder_id(prev);
            let cur_pid = powder_id(cur);

            if cur.tier == prev.tier {
                // Same tier, different element — use wrap encoding
                bv.append(0, 1); // REPEAT_TIER_OP = 0 (same tier)
                let prev_elem = prev_pid / 6;
                let cur_elem = cur_pid / 6;
                let wrap = ((cur_elem as i32 - prev_elem as i32 - 1).rem_euclid(5)) as u32;
                bv.append(wrap, 2);
            } else {
                // Different powder entirely
                bv.append(1, 1); // REPEAT_TIER_OP = 1 (change)
                bv.append(0, 1); // CHANGE_OP = 0 (new powder)
                bv.append(cur_pid as u32, 5);
            }
        }

        prev = cur;

        // Check if this is the last powder
        if i == powders.len() - 1 {
            // End
            bv.append(1, 1); // no repeat
            bv.append(1, 1); // change
            bv.append(1, 1); // end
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
            // Repeat last powder
            if let Some(p) = powder_from_id(prev_pid) {
                powders.push(p);
            }
        } else {
            // No repeat
            if pos >= bv.len() {
                break;
            }
            let tier_op = bv.read_bits(pos, 1);
            pos += 1;

            if tier_op == 0 {
                // Same tier, different element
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
                // Change powder
                if pos >= bv.len() {
                    break;
                }
                let change_op = bv.read_bits(pos, 1);
                pos += 1;

                if change_op == 1 {
                    // End of powders
                    break;
                }

                // New powder: read 5-bit ID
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

/// Skip past a crafted item's sub-encoding in the bit stream.
/// Returns the new position after the crafted data.
fn skip_crafted_item(bv: &BitVector, mut pos: usize) -> usize {
    // Crafted items have a complex sub-encoding. For now, we use heuristics
    // to skip past them. The crafted format includes:
    // - 13-bit recipe ID
    // - variable ingredient data
    // This is a best-effort skip; crafted items won't be populated.

    // Read 13-bit recipe ID
    if pos + 13 <= bv.len() {
        pos += 13;
    }

    // Skip ingredient data (4 ingredients, each with durability/requirements)
    // Each ingredient: 2-bit type + variable data
    for _ in 0..4 {
        if pos + 2 > bv.len() {
            break;
        }
        let ing_type = bv.read_bits(pos, 2);
        pos += 2;

        match ing_type {
            0 => {} // empty ingredient
            1 => {
                // Normal ingredient: 13-bit ID
                pos += 13;
            }
            _ => {
                // Custom/other: skip 12-bit length then length*6 bits
                if pos + 12 <= bv.len() {
                    let len = bv.read_bits(pos, 12) as usize;
                    pos += 12;
                    pos += len * 6;
                }
            }
        }
    }

    // Skip crafted stat data (durability, requirements, IDs)
    // 2 durability values (each 12-bit)
    pos += 24;
    // 5 requirement values (each 7-bit)
    pos += 35;
    // Number of IDs (6-bit count) + each ID (7-bit key + 32-bit value)
    if pos + 6 <= bv.len() {
        let id_count = bv.read_bits(pos, 6) as usize;
        pos += 6;
        pos += id_count * 39; // 7-bit key + 32-bit value
    }

    pos
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bitvector_lsb_first_roundtrip() {
        let mut bv = BitVector::new();
        bv.append(0b101, 3); // LSB-first: stores bit0=1, bit1=0, bit2=1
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
        // Value 0xC (12) in 6 bits LSB-first should map to BASE64_CHARS[12] = 'C'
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
        // Test that the known WynnBuilder hash starts with the right header
        let hash = "CN0G7WM3HWHoJ263H2e1H2RY482CIUImO8I0D8I8Ja0HGKYRIKYRIK2d2SY441H9k9H9k9H9SAm9IG44buc4buc4bmfOc81HGKYRIKYRIK2dISY4W9l5kyUbxt5NmD";
        let bv = BitVector::from_base64(hash).unwrap();

        let flag = bv.read_bits(0, 6);
        assert_eq!(flag, 0xC, "Header flag should be 0xC");

        let version = bv.read_bits(6, 10);
        assert_eq!(version, 23, "Version should be 23");

        // First item slot (Helmet in WB order): kind=0 (NORMAL)
        let kind = bv.read_bits(16, 2);
        assert_eq!(kind, 0, "First slot kind should be NORMAL");

        // First item ID (raw): should be 464 (Caesura = wb_id 463, stored as 463+1=464)
        let raw_id = bv.read_bits(18, 13);
        assert_eq!(raw_id, 464, "First slot raw ID should be 464 (Caesura)");
    }

    #[test]
    fn test_encode_decode_roundtrip() {
        let mut name_to_id = HashMap::new();
        let mut id_to_name = HashMap::new();

        name_to_id.insert("TestHelmet".to_string(), 100u16);
        id_to_name.insert(100u16, "TestHelmet".to_string());

        name_to_id.insert("TestWeapon".to_string(), 200u16);
        id_to_name.insert(200u16, "TestWeapon".to_string());

        let mut def = BuildDefinition::default();
        def.equipment[1] = Some("TestHelmet".to_string()); // Helmet = internal index 1
        def.equipment[0] = Some("TestWeapon".to_string()); // Weapon = internal index 0
        def.level = 106;
        def.skill_points = [100, 50, 0, 0, 25];

        let hash = encode_build(&def, &name_to_id);
        let decoded = decode_build(&hash, &id_to_name).unwrap();

        assert_eq!(decoded.equipment[1], Some("TestHelmet".to_string()));
        assert_eq!(decoded.equipment[0], Some("TestWeapon".to_string()));
        assert_eq!(decoded.level, 106);
        assert_eq!(decoded.skill_points, [100, 50, 0, 0, 25]);
    }
}
