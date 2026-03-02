use serde::{Deserialize, Serialize};

/// The five Wynncraft elements, mapping to skill points.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Element {
    Earth,   // STR
    Thunder, // DEX
    Water,   // INT
    Fire,    // DEF
    Air,     // AGI
}

impl Element {
    pub const ALL: [Element; 5] = [
        Element::Earth,
        Element::Thunder,
        Element::Water,
        Element::Fire,
        Element::Air,
    ];

    pub fn index(self) -> usize {
        match self {
            Element::Earth => 0,
            Element::Thunder => 1,
            Element::Water => 2,
            Element::Fire => 3,
            Element::Air => 4,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Element::Earth => "Earth",
            Element::Thunder => "Thunder",
            Element::Water => "Water",
            Element::Fire => "Fire",
            Element::Air => "Air",
        }
    }

    pub fn skill_name(self) -> &'static str {
        match self {
            Element::Earth => "Strength",
            Element::Thunder => "Dexterity",
            Element::Water => "Intelligence",
            Element::Fire => "Defence",
            Element::Air => "Agility",
        }
    }

    pub fn short_name(self) -> &'static str {
        match self {
            Element::Earth => "STR",
            Element::Thunder => "DEX",
            Element::Water => "INT",
            Element::Fire => "DEF",
            Element::Air => "AGI",
        }
    }

    pub fn color(self) -> &'static str {
        match self {
            Element::Earth => "#55ff55",
            Element::Thunder => "#ffff55",
            Element::Water => "#55ffff",
            Element::Fire => "#ff5555",
            Element::Air => "#e2e8f0",
        }
    }

    /// Returns the opposing element for powder defense calculations.
    pub fn opposing(self) -> Element {
        match self {
            Element::Earth => Element::Air,
            Element::Thunder => Element::Earth,
            Element::Water => Element::Thunder,
            Element::Fire => Element::Water,
            Element::Air => Element::Fire,
        }
    }
}

/// Weapon attack speed tiers with their DPS multipliers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AttackSpeed {
    SuperSlow,
    VerySlow,
    Slow,
    Normal,
    Fast,
    VeryFast,
    SuperFast,
}

impl AttackSpeed {
    pub fn multiplier(self) -> f64 {
        match self {
            AttackSpeed::SuperSlow => 0.51,
            AttackSpeed::VerySlow => 0.83,
            AttackSpeed::Slow => 1.5,
            AttackSpeed::Normal => 2.05,
            AttackSpeed::Fast => 2.5,
            AttackSpeed::VeryFast => 3.1,
            AttackSpeed::SuperFast => 4.3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AttackSpeed::SuperSlow => "Super Slow",
            AttackSpeed::VerySlow => "Very Slow",
            AttackSpeed::Slow => "Slow",
            AttackSpeed::Normal => "Normal",
            AttackSpeed::Fast => "Fast",
            AttackSpeed::VeryFast => "Very Fast",
            AttackSpeed::SuperFast => "Super Fast",
        }
    }

    pub fn from_api_str(s: &str) -> Option<AttackSpeed> {
        match s {
            "SUPER_SLOW" | "superSlow" => Some(AttackSpeed::SuperSlow),
            "VERY_SLOW" | "verySlow" => Some(AttackSpeed::VerySlow),
            "SLOW" | "slow" => Some(AttackSpeed::Slow),
            "NORMAL" | "normal" => Some(AttackSpeed::Normal),
            "FAST" | "fast" => Some(AttackSpeed::Fast),
            "VERY_FAST" | "veryFast" => Some(AttackSpeed::VeryFast),
            "SUPER_FAST" | "superFast" => Some(AttackSpeed::SuperFast),
            _ => None,
        }
    }
}

/// Equipment slot positions in a build.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EquipmentSlot {
    Weapon,
    Helmet,
    Chestplate,
    Leggings,
    Boots,
    Ring1,
    Ring2,
    Bracelet,
    Necklace,
}

impl EquipmentSlot {
    pub const ALL: [EquipmentSlot; 9] = [
        EquipmentSlot::Weapon,
        EquipmentSlot::Helmet,
        EquipmentSlot::Chestplate,
        EquipmentSlot::Leggings,
        EquipmentSlot::Boots,
        EquipmentSlot::Ring1,
        EquipmentSlot::Ring2,
        EquipmentSlot::Bracelet,
        EquipmentSlot::Necklace,
    ];

    pub fn index(self) -> usize {
        match self {
            EquipmentSlot::Weapon => 0,
            EquipmentSlot::Helmet => 1,
            EquipmentSlot::Chestplate => 2,
            EquipmentSlot::Leggings => 3,
            EquipmentSlot::Boots => 4,
            EquipmentSlot::Ring1 => 5,
            EquipmentSlot::Ring2 => 6,
            EquipmentSlot::Bracelet => 7,
            EquipmentSlot::Necklace => 8,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            EquipmentSlot::Weapon => "Weapon",
            EquipmentSlot::Helmet => "Helmet",
            EquipmentSlot::Chestplate => "Chestplate",
            EquipmentSlot::Leggings => "Leggings",
            EquipmentSlot::Boots => "Boots",
            EquipmentSlot::Ring1 => "Ring 1",
            EquipmentSlot::Ring2 => "Ring 2",
            EquipmentSlot::Bracelet => "Bracelet",
            EquipmentSlot::Necklace => "Necklace",
        }
    }

    /// Returns the item sub_type values that can go in this slot.
    pub fn valid_sub_types(self) -> &'static [&'static str] {
        match self {
            EquipmentSlot::Weapon => &["bow", "wand", "dagger", "spear", "relik"],
            EquipmentSlot::Helmet => &["helmet"],
            EquipmentSlot::Chestplate => &["chestplate"],
            EquipmentSlot::Leggings => &["leggings"],
            EquipmentSlot::Boots => &["boots"],
            EquipmentSlot::Ring1 | EquipmentSlot::Ring2 => &["ring"],
            EquipmentSlot::Bracelet => &["bracelet"],
            EquipmentSlot::Necklace => &["necklace"],
        }
    }

    /// Returns the item_type that fits in this slot.
    pub fn item_type(self) -> &'static str {
        match self {
            EquipmentSlot::Weapon => "weapon",
            EquipmentSlot::Helmet
            | EquipmentSlot::Chestplate
            | EquipmentSlot::Leggings
            | EquipmentSlot::Boots => "armour",
            EquipmentSlot::Ring1
            | EquipmentSlot::Ring2
            | EquipmentSlot::Bracelet
            | EquipmentSlot::Necklace => "accessory",
        }
    }

    pub fn has_powder_slots(self) -> bool {
        matches!(
            self,
            EquipmentSlot::Weapon
                | EquipmentSlot::Helmet
                | EquipmentSlot::Chestplate
                | EquipmentSlot::Leggings
                | EquipmentSlot::Boots
        )
    }
}

/// Full tome slot surface used by WynnBuilder-compatible builds.
pub const BUILDER_TOME_SLOT_COUNT: usize = 14;
/// Fixed aspect slot count.
pub const BUILDER_ASPECT_SLOT_COUNT: usize = 5;

/// The five Wynncraft character classes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WynnClass {
    Warrior,
    Assassin,
    Mage,
    Archer,
    Shaman,
}

impl WynnClass {
    pub const ALL: [WynnClass; 5] = [
        WynnClass::Warrior,
        WynnClass::Assassin,
        WynnClass::Mage,
        WynnClass::Archer,
        WynnClass::Shaman,
    ];

    pub fn label(self) -> &'static str {
        match self {
            WynnClass::Warrior => "Warrior",
            WynnClass::Assassin => "Assassin",
            WynnClass::Mage => "Mage",
            WynnClass::Archer => "Archer",
            WynnClass::Shaman => "Shaman",
        }
    }

    /// Match the API's class requirement strings.
    pub fn from_api_str(s: &str) -> Option<WynnClass> {
        match s.to_lowercase().as_str() {
            "warrior" | "knight" => Some(WynnClass::Warrior),
            "assassin" | "ninja" => Some(WynnClass::Assassin),
            "mage" | "darkwizard" | "dark_wizard" => Some(WynnClass::Mage),
            "archer" | "hunter" => Some(WynnClass::Archer),
            "shaman" | "skyseer" => Some(WynnClass::Shaman),
            _ => None,
        }
    }

    /// The weapon sub_type associated with this class.
    pub fn weapon_type(self) -> &'static str {
        match self {
            WynnClass::Warrior => "spear",
            WynnClass::Assassin => "dagger",
            WynnClass::Mage => "wand",
            WynnClass::Archer => "bow",
            WynnClass::Shaman => "relik",
        }
    }
}

/// A powder applied to equipment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Powder {
    pub element: Element,
    pub tier: u8, // 1-6
}

impl Powder {
    pub fn new(element: Element, tier: u8) -> Self {
        Self {
            element,
            tier: tier.clamp(1, 6),
        }
    }
}

/// Five skill point values indexed by element order (Earth, Thunder, Water, Fire, Air).
pub type SkillPoints = [i32; 5];

/// A damage range (min, max).
pub type DamageRange = (i32, i32);

/// Six damage ranges: [neutral, earth, thunder, water, fire, air].
pub type DamageArray = [DamageRange; 6];

/// Identification value with min/raw/max range.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IdRange {
    pub min: i32,
    pub raw: i32,
    pub max: i32,
}

/// Requirements for equipping an item.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ItemRequirements {
    pub level: i32,
    pub class: Option<WynnClass>,
    pub skills: SkillPoints,
    pub quest: Option<String>,
}

/// Encoded build hash format variants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BuildHashFormat {
    Legacy,
    V23Compat,
    V24Binary,
}

/// WynnBuilder-compatible crafted source payload.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CraftedSourceData {
    /// 6 ingredient IDs (4000 means empty slot).
    pub ingredient_ids: [u16; 6],
    pub recipe_id: u16,
    /// Material tiers in range 1..=3.
    pub material_tiers: [u8; 2],
    /// 0=SLOW, 1=NORMAL, 2=FAST
    pub attack_speed_index: u8,
}

/// One equipment slot entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EquipmentEntry {
    Empty,
    Normal {
        name: String,
    },
    Crafted {
        source: CraftedSourceData,
        display_name: Option<String>,
    },
    Custom {
        hash: String,
    },
}

impl Default for EquipmentEntry {
    fn default() -> Self {
        Self::Empty
    }
}

impl EquipmentEntry {
    pub fn normal_name(&self) -> Option<&str> {
        match self {
            EquipmentEntry::Normal { name } => Some(name.as_str()),
            _ => None,
        }
    }

    pub fn is_empty(&self) -> bool {
        matches!(self, EquipmentEntry::Empty)
    }
}

/// Aspect assignment for one slot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AspectEntry {
    pub name: String,
    pub tier: u8,
}

/// Runtime ability-tree toggle/slider state attached to active nodes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ATreeToggleState {
    pub node_id: u16,
    pub enabled: bool,
    pub slider_value: Option<f64>,
}

/// Build-time toggleable external buffs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BuffToggles {
    pub radiance: bool,
    pub divine_honor: bool,
    pub war_scream: bool,
    pub emboldening_cry: bool,
    pub vengeful_spirit: bool,
    pub fortitude: bool,
    pub eldritch_call: bool,
}

impl BuffToggles {
    pub fn stat_boost_multiplier(self) -> f64 {
        let mut mult = 1.0;
        if self.radiance {
            mult += 0.20;
        }
        if self.divine_honor {
            mult += 0.10;
        }
        mult
    }

    pub fn outgoing_damage_bonus_pct(self) -> i32 {
        let mut bonus = 0;
        if self.emboldening_cry {
            bonus += 8;
        }
        if self.vengeful_spirit {
            bonus += 20;
        }
        if self.fortitude {
            bonus += 40;
        }
        // Enemy resistance reduction acts as effective outgoing damage increase.
        if self.eldritch_call {
            bonus += 15;
        }
        bonus
    }

    pub fn resistance_bonus_pct(self) -> i32 {
        let mut bonus = 0;
        if self.war_scream {
            bonus += 20;
        }
        if self.emboldening_cry {
            bonus += 5;
        }
        bonus
    }
}
