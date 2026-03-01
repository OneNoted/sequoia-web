use serde::{Deserialize, Serialize};

use super::types::{AspectEntry, EquipmentEntry, Powder, SkillPoints, WynnClass};

/// A complete build definition — the user's choices that drive calculation.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BuildDefinition {
    pub level: u8,
    pub class: WynnClass,
    /// 9 equipment slots indexed by EquipmentSlot::index()
    pub equipment: [EquipmentEntry; 9],
    /// Per-slot powder assignments
    pub powders: [Vec<Powder>; 9],
    /// Manually assigned skill points
    pub skill_points: SkillPoints,
    /// Active ability tree node IDs
    pub ability_tree: Vec<u16>,
    /// Tome slots (7 slots)
    pub tomes: [Option<String>; 7],
    /// Aspect slots (5 slots)
    pub aspects: [Option<AspectEntry>; 5],
}

impl Default for BuildDefinition {
    fn default() -> Self {
        Self {
            level: 106,
            class: WynnClass::Warrior,
            equipment: Default::default(),
            powders: Default::default(),
            skill_points: [0; 5],
            ability_tree: Vec::new(),
            tomes: Default::default(),
            aspects: Default::default(),
        }
    }
}
