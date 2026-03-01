use super::item::BuilderItem;
use super::types::EquipmentSlot;

/// Convert assigned skill points to the percentage boost they provide.
/// Uses geometric series with r=0.9908, caps at ~80.8% at 150 SP.
pub fn skill_points_to_percentage(sp: i32) -> f64 {
    if sp <= 0 {
        return 0.0;
    }
    let sp = sp.min(150) as f64;
    // WynnBuilder formula: (1 - 0.9908^sp) / (1 - 0.9908) * 0.9908
    // Simplified: percentage based on geometric series
    let r: f64 = 0.9908;
    let base = (1.0 - r.powf(sp)) / (1.0 - r);
    // The result is in "percentage points" (roughly 0.0 to ~80.8)
    // Normalize to match WynnBuilder output
    base * (1.0 - r)
}

/// Available skill points from character level: (level-1)*2, max 200 at 101+.
pub fn level_to_available_sp(level: u8) -> i32 {
    let level = level as i32;
    ((level - 1) * 2).min(200).max(0)
}

/// Base HP from character level.
pub fn level_to_base_hp(level: u8) -> i32 {
    let level = level as i32;
    5 * level + 5
}

/// Find optimal equipment ordering to minimize total SP needed.
///
/// Tries to equip items in an order that leverages item skill bonuses
/// to meet subsequent item requirements without needing extra manual SP.
/// Uses a greedy approach: at each step, equip the item whose requirements
/// are most easily met given current total SP.
pub fn find_optimal_equip_order(
    items: &[(EquipmentSlot, &BuilderItem)],
    manual_sp: &[i32; 5],
) -> Vec<EquipmentSlot> {
    if items.is_empty() {
        return Vec::new();
    }

    // For small sets (<=9 items), try permutations with greedy pruning
    let mut remaining: Vec<(EquipmentSlot, &BuilderItem)> = items.to_vec();
    let mut order = Vec::with_capacity(remaining.len());
    let mut current_sp = *manual_sp;

    while !remaining.is_empty() {
        // Find the item with lowest additional SP needed
        let mut best_idx = 0;
        let mut best_cost = i32::MAX;

        for (i, (_, item)) in remaining.iter().enumerate() {
            let cost: i32 = item
                .requirements
                .skills
                .iter()
                .zip(current_sp.iter())
                .map(|(&req, &have)| (req - have).max(0))
                .sum();
            if cost < best_cost {
                best_cost = cost;
                best_idx = i;
            }
        }

        let (slot, item) = remaining.remove(best_idx);
        // Add this item's skill bonuses to current totals
        for (i, bonus) in item.skill_bonuses.iter().enumerate() {
            current_sp[i] += bonus;
        }
        order.push(slot);
    }

    order
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sp_to_percentage() {
        let p0 = skill_points_to_percentage(0);
        assert!((p0 - 0.0).abs() < 0.001);

        // At 100 SP, should be roughly 60.1%
        let p100 = skill_points_to_percentage(100);
        assert!(p100 > 0.55 && p100 < 0.65, "Got {p100}");

        // At 150 SP, should cap around 80.8%
        let p150 = skill_points_to_percentage(150);
        assert!(p150 > 0.75 && p150 < 0.85, "Got {p150}");
    }

    #[test]
    fn test_level_to_base_hp() {
        assert_eq!(level_to_base_hp(1), 10);
        assert_eq!(level_to_base_hp(50), 255);
        assert_eq!(level_to_base_hp(106), 535);
    }

    #[test]
    fn test_level_to_available_sp() {
        assert_eq!(level_to_available_sp(1), 0);
        assert_eq!(level_to_available_sp(101), 200);
        assert_eq!(level_to_available_sp(106), 200);
    }
}
