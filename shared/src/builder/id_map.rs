use std::collections::HashMap;

use super::item::BuilderItem;

/// Build bidirectional item ID mapping matching WynnBuilder's ordering.
///
/// Sort order: level DESC, then name ASC (alphabetical).
/// Returns (name→id, id→name) mapping.
pub fn build_id_map(
    items: &[BuilderItem],
) -> (HashMap<String, u16>, Vec<String>) {
    let mut sorted: Vec<&BuilderItem> = items.iter().collect();

    // Sort: level descending, then name ascending
    sorted.sort_by(|a, b| {
        b.level
            .cmp(&a.level)
            .then_with(|| a.internal_name.cmp(&b.internal_name))
    });

    let mut name_to_id = HashMap::with_capacity(sorted.len());
    let mut id_to_name = Vec::with_capacity(sorted.len());

    for (idx, item) in sorted.iter().enumerate() {
        name_to_id.insert(item.internal_name.clone(), idx as u16);
        id_to_name.push(item.internal_name.clone());
    }

    (name_to_id, id_to_name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_item(name: &str, level: i32) -> BuilderItem {
        BuilderItem {
            internal_name: name.to_string(),
            item_type: "weapon".to_string(),
            sub_type: None,
            rarity: None,
            level,
            attack_speed: None,
            powder_slots: 0,
            base_damages: [(0, 0); 6],
            base_health: 0,
            base_defenses: [0; 5],
            identifications: HashMap::new(),
            skill_bonuses: [0; 5],
            requirements: Default::default(),
            set_name: None,
            major_ids: Vec::new(),
        }
    }

    #[test]
    fn test_id_map_ordering() {
        let items = vec![
            make_item("Alpha", 50),
            make_item("Bravo", 100),
            make_item("Charlie", 100),
            make_item("Delta", 30),
        ];

        let (name_to_id, id_to_name) = build_id_map(&items);

        // Level 100 items first (alphabetical), then 50, then 30
        assert_eq!(id_to_name[0], "Bravo");
        assert_eq!(id_to_name[1], "Charlie");
        assert_eq!(id_to_name[2], "Alpha");
        assert_eq!(id_to_name[3], "Delta");

        assert_eq!(name_to_id["Bravo"], 0);
        assert_eq!(name_to_id["Charlie"], 1);
        assert_eq!(name_to_id["Alpha"], 2);
        assert_eq!(name_to_id["Delta"], 3);
    }
}
