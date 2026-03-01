use super::build::BuildDefinition;
use super::types::{Element, EquipmentSlot, Powder};

/// Custom Base64 alphabet used by WynnBuilder.
const BASE64_CHARS: &[u8] =
    b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz+-";

/// WynnBuilder encoding version.
const ENCODE_VERSION: u32 = 10;
const VECTOR_FLAG: u32 = 0xC;

/// A bit vector for reading/writing individual bits for WynnBuilder encoding.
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

    pub fn from_bits(data: Vec<u32>, bit_length: usize) -> Self {
        Self { data, bit_length }
    }

    pub fn len(&self) -> usize {
        self.bit_length
    }

    pub fn is_empty(&self) -> bool {
        self.bit_length == 0
    }

    /// Append a value using the specified number of bits.
    pub fn append(&mut self, value: u32, bit_count: usize) {
        for i in (0..bit_count).rev() {
            let bit = (value >> i) & 1;
            let word_idx = self.bit_length / 32;
            let bit_idx = self.bit_length % 32;

            if word_idx >= self.data.len() {
                self.data.push(0);
            }

            if bit == 1 {
                self.data[word_idx] |= 1 << (31 - bit_idx);
            }

            self.bit_length += 1;
        }
    }

    /// Read bits at a given offset.
    pub fn read_bits(&self, offset: usize, count: usize) -> u32 {
        let mut value = 0u32;
        for i in 0..count {
            let pos = offset + i;
            let word_idx = pos / 32;
            let bit_idx = pos % 32;

            if word_idx < self.data.len() {
                let bit = (self.data[word_idx] >> (31 - bit_idx)) & 1;
                value = (value << 1) | bit;
            } else {
                value <<= 1;
            }
        }
        value
    }

    /// Convert to WynnBuilder's custom Base64 string.
    pub fn to_base64(&self) -> String {
        let mut result = String::new();
        let mut pos = 0;

        while pos < self.bit_length {
            let remaining = self.bit_length - pos;
            let bits_to_read = remaining.min(6);
            let mut value = self.read_bits(pos, bits_to_read);

            // Pad with zeros if less than 6 bits remaining
            if bits_to_read < 6 {
                value <<= 6 - bits_to_read;
            }

            result.push(BASE64_CHARS[value as usize] as char);
            pos += 6;
        }

        result
    }

    /// Parse from WynnBuilder's custom Base64 string.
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
    name_to_id: &std::collections::HashMap<String, u16>,
) -> String {
    let mut bv = BitVector::new();

    // Header: 6-bit flag + 10-bit version
    bv.append(VECTOR_FLAG, 6);
    bv.append(ENCODE_VERSION, 10);

    // Equipment: 9 slots
    for slot in EquipmentSlot::ALL {
        let item_name = &def.equipment[slot.index()];
        match item_name {
            Some(name) => {
                if let Some(&id) = name_to_id.get(name) {
                    bv.append(1, 1); // has item
                    // Variable-length item ID encoding
                    encode_variable_int(&mut bv, id as u32);
                } else {
                    bv.append(0, 1); // no item
                }
            }
            None => {
                bv.append(0, 1); // no item
            }
        }

        // Powders for this slot
        let powders = &def.powders[slot.index()];
        if slot.has_powder_slots() && !powders.is_empty() {
            bv.append(1, 1); // has powders
            bv.append(powders.len() as u32, 6); // powder count (max 63)
            for powder in powders {
                bv.append(powder.element as u32, 3); // element (0-4)
                bv.append((powder.tier - 1) as u32, 3); // tier (0-5)
            }
        } else if slot.has_powder_slots() {
            bv.append(0, 1); // no powders
        }
    }

    // Skill points: 1-bit flag, then 5 x (1-bit modified + 12-bit value)
    let has_sp = def.skill_points.iter().any(|&sp| sp != 0);
    bv.append(if has_sp { 1 } else { 0 }, 1);
    if has_sp {
        for &sp in &def.skill_points {
            if sp != 0 {
                bv.append(1, 1); // modified
                // Encode as signed 12-bit
                let encoded = if sp < 0 {
                    (((-sp) as u32) | 0x800) & 0xFFF
                } else {
                    sp as u32 & 0xFFF
                };
                bv.append(encoded, 12);
            } else {
                bv.append(0, 1); // not modified
            }
        }
    }

    // Level: 1-bit max flag + optional 7-bit level
    if def.level >= 106 {
        bv.append(1, 1); // max level
    } else {
        bv.append(0, 1);
        bv.append(def.level as u32, 7);
    }

    bv.to_base64()
}

/// Decode a WynnBuilder hash string into a BuildDefinition.
pub fn decode_build(
    hash: &str,
    id_to_name: &[String],
) -> Option<BuildDefinition> {
    let bv = BitVector::from_base64(hash)?;
    let mut pos = 0;

    // Header
    let flag = bv.read_bits(pos, 6);
    pos += 6;
    if flag != VECTOR_FLAG {
        return None;
    }

    let version = bv.read_bits(pos, 10);
    pos += 10;
    if version < 6 {
        return None; // too old
    }

    let mut def = BuildDefinition::default();

    // Equipment: 9 slots
    for slot in EquipmentSlot::ALL {
        let has_item = bv.read_bits(pos, 1);
        pos += 1;

        if has_item == 1 {
            let (id, new_pos) = decode_variable_int(&bv, pos);
            pos = new_pos;

            if (id as usize) < id_to_name.len() {
                def.equipment[slot.index()] = Some(id_to_name[id as usize].clone());
            }
        }

        // Powders
        if slot.has_powder_slots() {
            let has_powders = bv.read_bits(pos, 1);
            pos += 1;

            if has_powders == 1 {
                let count = bv.read_bits(pos, 6) as usize;
                pos += 6;

                for _ in 0..count {
                    let elem_val = bv.read_bits(pos, 3);
                    pos += 3;
                    let tier_val = bv.read_bits(pos, 3);
                    pos += 3;

                    let element = match elem_val {
                        0 => Element::Earth,
                        1 => Element::Thunder,
                        2 => Element::Water,
                        3 => Element::Fire,
                        4 => Element::Air,
                        _ => continue,
                    };

                    def.powders[slot.index()].push(Powder::new(element, tier_val as u8 + 1));
                }
            }
        }
    }

    // Skill points
    let has_sp = bv.read_bits(pos, 1);
    pos += 1;

    if has_sp == 1 {
        for i in 0..5 {
            let modified = bv.read_bits(pos, 1);
            pos += 1;

            if modified == 1 {
                let raw = bv.read_bits(pos, 12);
                pos += 12;

                // Decode signed
                if raw & 0x800 != 0 {
                    def.skill_points[i] = -((raw & 0x7FF) as i32);
                } else {
                    def.skill_points[i] = raw as i32;
                }
            }
        }
    }

    // Level
    if pos < bv.len() {
        let is_max = bv.read_bits(pos, 1);
        pos += 1;

        if is_max == 1 {
            def.level = 106;
        } else if pos + 7 <= bv.len() {
            def.level = bv.read_bits(pos, 7) as u8;
        }
    }

    Some(def)
}

/// Encode a variable-length integer (used for item IDs).
fn encode_variable_int(bv: &mut BitVector, value: u32) {
    if value < 256 {
        bv.append(0, 2); // 2-bit type: small
        bv.append(value, 8);
    } else if value < 65536 {
        bv.append(1, 2); // 2-bit type: medium
        bv.append(value, 16);
    } else {
        bv.append(2, 2); // 2-bit type: large
        bv.append(value, 24);
    }
}

/// Decode a variable-length integer.
fn decode_variable_int(bv: &BitVector, pos: usize) -> (u32, usize) {
    let type_flag = bv.read_bits(pos, 2);
    let mut new_pos = pos + 2;

    match type_flag {
        0 => {
            let val = bv.read_bits(new_pos, 8);
            new_pos += 8;
            (val, new_pos)
        }
        1 => {
            let val = bv.read_bits(new_pos, 16);
            new_pos += 16;
            (val, new_pos)
        }
        _ => {
            let val = bv.read_bits(new_pos, 24);
            new_pos += 24;
            (val, new_pos)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bitvector_roundtrip() {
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
    fn test_variable_int_roundtrip() {
        let mut bv = BitVector::new();
        encode_variable_int(&mut bv, 42);
        encode_variable_int(&mut bv, 500);
        encode_variable_int(&mut bv, 100000);

        let (v1, p1) = decode_variable_int(&bv, 0);
        let (v2, p2) = decode_variable_int(&bv, p1);
        let (v3, _) = decode_variable_int(&bv, p2);

        assert_eq!(v1, 42);
        assert_eq!(v2, 500);
        assert_eq!(v3, 100000);
    }
}
