use leptos::prelude::*;
use sequoia_home_shared::items::WynnItemSummary;

fn rarity_color(rarity: &str) -> &'static str {
    match rarity {
        "common" => "#e2e8f0",
        "set" => "#55ff55",
        "unique" => "#ffff55",
        "rare" => "#ff55ff",
        "legendary" => "#55ffff",
        "fabled" => "#ff5555",
        "mythic" => "#aa00aa",
        _ => "#9a9590",
    }
}

fn rarity_class(rarity: &str) -> &'static str {
    match rarity {
        "common" => "item-common",
        "set" => "item-set",
        "unique" => "item-unique",
        "rare" => "item-rare",
        "legendary" => "item-legendary",
        "fabled" => "item-fabled",
        "mythic" => "item-mythic",
        _ => "",
    }
}

/// Resolve item icon path from item data using icon.value.name.
fn resolve_icon(data: &serde_json::Value) -> Option<String> {
    let icon = data.get("icon")?;
    let format = icon.get("format").and_then(|v| v.as_str())?;
    // Only "attribute" format items have mappable textures
    if format != "attribute" {
        return None;
    }
    let value = icon.get("value")?;
    let name = value.get("name").and_then(|v| v.as_str())?;

    // name format: "{slot}.{variant}" e.g. "bow.air3", "chestplate.diamond", "ring.multi2"
    let (slot, variant) = name.split_once('.')?;
    let item_type = data.get("type").and_then(|v| v.as_str()).unwrap_or("");

    match item_type.to_lowercase().as_str() {
        "weapon" => resolve_weapon_icon(slot, variant),
        "armour" => {
            // e.g. "chestplate.diamond" → "/images/wynn/armor/chestplate/diamond_chestplate.png"
            let slot_lower = slot.to_lowercase();
            Some(format!("/images/wynn/armor/{slot_lower}/{variant}_{slot_lower}.png"))
        }
        "accessory" => resolve_accessory_icon(slot, variant),
        _ => None,
    }
}

fn resolve_weapon_icon(slot: &str, variant: &str) -> Option<String> {
    let class_dir = match slot.to_lowercase().as_str() {
        "bow" => "archer",
        "wand" => "mage",
        "dagger" => "assassin",
        "spear" => "warrior",
        "relik" => "shaman",
        _ => return None,
    };

    let texture = resolve_weapon_texture(class_dir, variant)?;
    Some(format!("/images/wynn/weapon/{class_dir}/{texture}.png"))
}

fn resolve_weapon_texture(class: &str, variant: &str) -> Option<&'static str> {
    // Handle basic variants
    match variant {
        "basicWood" => return Some(match class {
            "warrior" => "basic_wood_gold",
            _ => "basic_wooden",
        }),
        "basicGold" => return Some(match class {
            "warrior" => "basic_wood_gold",
            "shaman" => "basic_gold_0",
            _ => "basic_gold",
        }),
        _ => {}
    }

    // Parse element and tier: "air3" → ("air", 3)
    let (element, tier) = parse_element_tier(variant)?;

    // Per-class texture mapping
    match (class, element, tier) {
        // Archer (bow) — mostly single texture per element
        ("archer", "air", _) => Some("air_tier_all_0"),
        ("archer", "earth", 1) => Some("earth_tier_a"),
        ("archer", "earth", 2) => Some("earth_tier_b"),
        ("archer", "earth", _) => Some("earth_tier_all_0"),
        ("archer", "fire", _) => Some("fire_tier_all"),
        ("archer", "multi", _) => Some("multi_tier_all"),
        ("archer", "thunder", _) => Some("thunder_bow_all"),
        ("archer", "water", _) => Some("water_tier_all"),

        // Assassin (dagger) — mixed
        ("assassin", "air", _) => Some("air_tier_all_0"),
        ("assassin", "earth", 1) => Some("earth_tier_a"),
        ("assassin", "earth", 2) => Some("earth_tier_b"),
        ("assassin", "earth", _) => Some("earth_tier_c"),
        ("assassin", "fire", 2) => Some("fire_tier_a"),
        ("assassin", "fire", _) => Some("fire_tier_b_c"),
        ("assassin", "multi", 1) => Some("multi_tier_all_0"),
        ("assassin", "multi", _) => Some("multi_tier_all_1"),
        ("assassin", "thunder", 1) => Some("thunder_tier_a"),
        ("assassin", "thunder", 2) => Some("thunder_tier_b"),
        ("assassin", "thunder", _) => Some("thunder_tier_c"),
        ("assassin", "water", _) => Some("water_tier_all"),

        // Mage (wand) — a/b/c per element
        ("mage", "air", 1) => Some("air_tier_a"),
        ("mage", "air", 2) => Some("air_tier_b"),
        ("mage", "air", _) => Some("air_tier_c"),
        ("mage", "earth", 1) => Some("earth_tier_a"),
        ("mage", "earth", 2) => Some("earth_tier_b"),
        ("mage", "earth", _) => Some("earth_tier_c_0"),
        ("mage", "fire", 1) => Some("fire_tier_a"),
        ("mage", "fire", 2) => Some("fire_tier_b"),
        ("mage", "fire", _) => Some("fire_tier_c"),
        ("mage", "multi", 1) => Some("multi_tier_a_b"),
        ("mage", "multi", _) => Some("multi_tier_c"),
        ("mage", "thunder", 1 | 2) => Some("thunder_tier_a_b"),
        ("mage", "thunder", _) => Some("thunder_tier_c_0"),
        ("mage", "water", 1 | 2) => Some("water_tier_a_b"),
        ("mage", "water", _) => Some("water_tier_c"),

        // Warrior (spear)
        ("warrior", "air", 1) => Some("air_tier_a"),
        ("warrior", "air", 2) => Some("air_tier_b"),
        ("warrior", "air", _) => Some("air_tier_all_0"),
        ("warrior", "earth", 1) => Some("earth_tier_a_0"),
        ("warrior", "earth", 2) => Some("earth_tier_b_0"),
        ("warrior", "earth", _) => Some("earth_tier_c_0"),
        ("warrior", "fire", 2) => Some("fire_tier_a"),
        ("warrior", "fire", _) => Some("fire_tier_b_c"),
        ("warrior", "multi", _) => Some("multi_tier_all"),
        ("warrior", "thunder", _) => Some("thunder_tier_all"),
        ("warrior", "water", _) => Some("water_tier_all"),

        // Shaman (relik)
        ("shaman", "air", 1) => Some("air_tier_a_0"),
        ("shaman", "air", 2) => Some("air_tier_b_0"),
        ("shaman", "air", _) => Some("air_tier_c"),
        ("shaman", "earth", 1) => Some("earth_tier_a"),
        ("shaman", "earth", 2) => Some("earth_tier_b"),
        ("shaman", "earth", _) => Some("earth_tier_c"),
        ("shaman", "fire", 1) => Some("fire_tier_a"),
        ("shaman", "fire", 2) => Some("fire_tier_b"),
        ("shaman", "fire", _) => Some("fire_tier_c"),
        ("shaman", "multi", 1) => Some("multi_tier_a_0"),
        ("shaman", "multi", 2) => Some("multi_tier_b"),
        ("shaman", "multi", _) => Some("multi_tier_c"),
        ("shaman", "thunder", 1) => Some("thunder_tier_a"),
        ("shaman", "thunder", 2) => Some("thunder_tier_b_0"),
        ("shaman", "thunder", _) => Some("thunder_tier_c"),
        ("shaman", "water", 1) => Some("water_tier_a"),
        ("shaman", "water", 2) => Some("water_tier_b"),
        ("shaman", "water", _) => Some("water_tier_c"),

        _ => None,
    }
}

fn parse_element_tier(variant: &str) -> Option<(&str, u8)> {
    // "air3" → ("air", 3), "thunder1" → ("thunder", 1)
    let elements = ["thunder", "earth", "water", "multi", "fire", "air"];
    for elem in elements {
        if let Some(rest) = variant.strip_prefix(elem) {
            let tier = rest.parse::<u8>().ok()?;
            return Some((elem, tier));
        }
    }
    None
}

fn resolve_accessory_icon(slot: &str, variant: &str) -> Option<String> {
    let slot_lower = slot.to_lowercase();

    // Map "basic*" variants to texture names
    let texture_variant = match variant {
        "basicIron" => "base",
        "basicGold" => match slot_lower.as_str() {
            "bracelet" => "shackle",
            "necklace" => "silver",
            "ring" => "thick",
            _ => "base",
        },
        "basicPearl" => "pearl",
        "basicCross" => "cross",
        "basicWedding" => "wedding",
        "basicGem" => "purity",
        // Element variants (air1, earth2, etc.) map directly
        _ => variant,
    };

    Some(format!("/images/wynn/accessory/{slot_lower}_{texture_variant}.png"))
}

fn format_stat_range(data: &serde_json::Value, key: &str) -> Option<String> {
    let obj = data.get(key)?;
    let min = obj.get("min").and_then(|v| v.as_i64())?;
    let max = obj.get("max").and_then(|v| v.as_i64())?;
    if min == max {
        Some(format!("{min}"))
    } else {
        Some(format!("{min}-{max}"))
    }
}

#[component]
pub fn ItemCard(item: WynnItemSummary) -> impl IntoView {
    let expanded = RwSignal::new(false);
    let rarity_str = item.rarity.clone().unwrap_or_default();
    let color = rarity_color(&rarity_str);
    let cls = rarity_class(&rarity_str);
    let icon_path = resolve_icon(&item.data);
    let display_name = item.internal_name.clone();
    let sub_type_display = item.sub_type.clone().unwrap_or_default();
    let level_display = item.level.unwrap_or(0);
    let has_level = level_display > 0;
    let data = item.data.clone();

    view! {
        <div
            class=format!("bg-surface rounded-lg border-l-4 border border-border-subtle cursor-pointer transition-all duration-200 hover:bg-surface-hover {cls}")
            style=format!("border-left-color: {color}")
            on:click=move |_| expanded.update(|v| *v = !*v)
        >
            <div class="p-3 flex items-center gap-3">
                // Icon
                {icon_path.clone().map(|path| {
                    view! {
                        <img
                            src=path
                            alt=""
                            class="w-8 h-8 flex-shrink-0"
                            style="image-rendering: pixelated"
                            loading="lazy"
                            on:error=|ev| {
                                // Hide broken images gracefully
                                if let Some(target) = ev.target() {
                                    use wasm_bindgen::JsCast;
                                    if let Ok(el) = target.dyn_into::<web_sys::HtmlElement>() {
                                        let _ = el.style().set_property("display", "none");
                                    }
                                }
                            }
                        />
                    }
                })}

                // Name + type
                <div class="min-w-0 flex-1">
                    <div
                        class="font-display text-sm tracking-wide truncate"
                        style=format!("color: {color}")
                    >
                        {display_name}
                    </div>
                    <div class="text-xs text-text-dim flex items-center gap-2">
                        <span class="capitalize">{sub_type_display}</span>
                        <Show when=move || has_level>
                            <span class="text-text-dim">{format!("Lv. {level_display}")}</span>
                        </Show>
                    </div>
                </div>

                // Rarity badge
                <span
                    class="text-[0.6rem] font-display tracking-wider uppercase px-1.5 py-0.5 rounded flex-shrink-0"
                    style=format!("color: {color}; background: {color}15; border: 1px solid {color}30")
                >
                    {rarity_str.clone()}
                </span>
            </div>

            // Expanded details
            <Show when=move || expanded.get()>
                <ItemDetails data=data.clone() color=color.to_string() />
            </Show>
        </div>
    }
}

#[component]
fn ItemDetails(data: serde_json::Value, color: String) -> impl IntoView {
    // Extract damage values
    let base_damage = data.get("base");
    let identifications = data.get("identifications");
    let major_ids = data.get("majorIds");
    let lore = data.get("lore").and_then(|v| v.as_str()).map(String::from);

    // Base stats section
    let damage_entries: Vec<(String, String)> = if let Some(base) = base_damage {
        let mut entries = Vec::new();
        let damage_types = [
            ("damage", "Neutral"),
            ("earthDamage", "Earth"),
            ("thunderDamage", "Thunder"),
            ("waterDamage", "Water"),
            ("fireDamage", "Fire"),
            ("airDamage", "Air"),
        ];
        for (key, label) in damage_types {
            if let Some(range) = format_stat_range(base, key) {
                if range != "0" && range != "0-0" {
                    entries.push((label.to_string(), range));
                }
            }
        }

        // Defence stats
        let defence_types = [
            ("health", "Health"),
            ("earthDefence", "Earth Def"),
            ("thunderDefence", "Thunder Def"),
            ("waterDefence", "Water Def"),
            ("fireDefence", "Fire Def"),
            ("airDefence", "Air Def"),
        ];
        for (key, label) in defence_types {
            if let Some(val) = base.get(key).and_then(|v| v.as_i64()) {
                if val != 0 {
                    entries.push((label.to_string(), format!("{val}")));
                }
            }
        }

        entries
    } else {
        Vec::new()
    };

    // Identifications
    let id_entries: Vec<(String, i64, i64)> = if let Some(ids) = identifications {
        if let Some(obj) = ids.as_object() {
            obj.iter()
                .filter_map(|(key, val)| {
                    let min = val.get("min").and_then(|v| v.as_i64()).unwrap_or(0);
                    let max = val.get("max").and_then(|v| v.as_i64()).unwrap_or(0);
                    if min == 0 && max == 0 {
                        None
                    } else {
                        // Convert camelCase to readable name
                        let name = key
                            .chars()
                            .enumerate()
                            .map(|(i, c)| {
                                if c.is_uppercase() && i > 0 {
                                    format!(" {c}")
                                } else if i == 0 {
                                    c.to_uppercase().to_string()
                                } else {
                                    c.to_string()
                                }
                            })
                            .collect::<String>();
                        Some((name, min, max))
                    }
                })
                .collect()
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    // Major IDs
    let major_id_list: Vec<String> = if let Some(ids) = major_ids {
        if let Some(obj) = ids.as_object() {
            obj.keys().cloned().collect()
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    let has_damage = !damage_entries.is_empty();
    let has_ids = !id_entries.is_empty();
    let has_major_ids = !major_id_list.is_empty();

    let damage_views = damage_entries.iter().map(|(label, value)| {
        let l = label.clone();
        let v = value.clone();
        view! {
            <div class="flex justify-between text-xs">
                <span class="text-text-secondary">{l}</span>
                <span class="text-text-primary font-mono">{v}</span>
            </div>
        }
    }).collect::<Vec<_>>();

    let id_views = id_entries.iter().map(|(name, min, max)| {
        let n = name.clone();
        let is_positive = *max > 0;
        let range = if min == max {
            format!("{min}")
        } else {
            format!("{min} to {max}")
        };
        let text_color = if is_positive { "color: #7dde6f" } else { "color: #e05252" };
        view! {
            <div class="flex justify-between text-xs">
                <span class="text-text-secondary">{n}</span>
                <span class="font-mono" style=text_color>{range}</span>
            </div>
        }
    }).collect::<Vec<_>>();

    let major_id_views = major_id_list.iter().map(|id| {
        let id = id.clone();
        let c = color.clone();
        view! {
            <span
                class="inline-block text-[0.65rem] px-1.5 py-0.5 rounded mr-1 mb-1"
                style=format!("color: {c}; background: {c}15; border: 1px solid {c}30")
            >
                {id}
            </span>
        }
    }).collect::<Vec<_>>();

    view! {
        <div class="px-3 pb-3 border-t border-border-subtle pt-2 space-y-2 animate-fade-in">
            // Base stats
            <Show when=move || has_damage>
                <div>
                    <div class="text-[0.6rem] font-display text-text-dim tracking-wider uppercase mb-1">
                        "Base Stats"
                    </div>
                    {damage_views.clone()}
                </div>
            </Show>

            // Identifications
            <Show when=move || has_ids>
                <div>
                    <div class="text-[0.6rem] font-display text-text-dim tracking-wider uppercase mb-1">
                        "Identifications"
                    </div>
                    {id_views.clone()}
                </div>
            </Show>

            // Major IDs
            <Show when=move || has_major_ids>
                <div>
                    <div class="text-[0.6rem] font-display text-text-dim tracking-wider uppercase mb-1">
                        "Major IDs"
                    </div>
                    {major_id_views.clone()}
                </div>
            </Show>

            // Lore
            {lore.map(|text| {
                view! {
                    <div class="text-xs text-text-dim italic border-l-2 border-border-subtle pl-2 mt-2">
                        {text}
                    </div>
                }
            })}
        </div>
    }
}
