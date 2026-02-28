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

/// Resolve item icon URL from item data.
///
/// Uses Wynncraft's official CDN for weapons/accessories/legacy items,
/// local textures for armor, and mc-heads.net for skin-format items.
fn resolve_icon(data: &serde_json::Value) -> Option<String> {
    let icon = data.get("icon")?;
    if !icon.is_object() {
        return None;
    }
    let format = icon.get("format").and_then(|v| v.as_str())?;

    match format {
        "attribute" => {
            let value = icon.get("value")?;
            let name = value.get("name").and_then(|v| v.as_str())?;
            let item_type = data.get("type").and_then(|v| v.as_str()).unwrap_or("");

            if item_type.eq_ignore_ascii_case("armour") {
                // Armor uses local textures: "chestplate.diamond" → "/images/wynn/armor/chestplate/diamond_chestplate.png"
                let (slot, material) = name.split_once('.')?;
                let slot_lower = slot.to_lowercase();
                Some(format!("/images/wynn/armor/{slot_lower}/{material}_{slot_lower}.png"))
            } else {
                // Weapons, accessories, etc. use Wynncraft CDN pre-rendered model images
                Some(format!("https://cdn.wynncraft.com/nextgen/itemguide/3.3/{name}.webp"))
            }
        }
        "legacy" => {
            // Legacy format: value is a string like "441:0" → CDN path "441_0.webp"
            let value = icon.get("value").and_then(|v| v.as_str())?;
            let cdn_name = value.replace(':', "_");
            Some(format!("https://cdn.wynncraft.com/nextgen/itemguide/3.3/{cdn_name}.webp"))
        }
        "skin" => {
            // Skin format: value is a texture hash → mc-heads.net renders the head
            let hash = icon.get("value").and_then(|v| v.as_str())?;
            Some(format!("https://mc-heads.net/head/{hash}"))
        }
        _ => None,
    }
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
                    // Local textures (armor) are 16x16 pixel art and need pixelated rendering
                    let is_local = path.starts_with('/');
                    let img_style = if is_local { "image-rendering: pixelated" } else { "" };
                    view! {
                        <img
                            src=path
                            alt=""
                            class="w-8 h-8 flex-shrink-0 object-contain"
                            style=img_style
                            loading="lazy"
                            on:error=|ev| {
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

/// Convert camelCase key to readable label, e.g. "rawMainAttackDamage" → "Raw Main Attack Damage"
fn camel_to_label(key: &str) -> String {
    key.chars()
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
        .collect()
}

fn format_attack_speed(speed: &str) -> &str {
    match speed {
        "superSlow" => "Super Slow",
        "verySlow" => "Very Slow",
        "slow" => "Slow",
        "normal" => "Normal",
        "fast" => "Fast",
        "veryFast" => "Very Fast",
        "superFast" => "Super Fast",
        _ => speed,
    }
}

#[component]
fn ItemDetails(data: serde_json::Value, color: String) -> impl IntoView {
    let base = data.get("base");
    let identifications = data.get("identifications");
    let major_ids = data.get("majorIds");
    let requirements = data.get("requirements");
    let lore = data.get("lore").and_then(|v| v.as_str()).map(String::from);
    let attack_speed = data.get("attackSpeed").and_then(|v| v.as_str()).map(format_attack_speed).map(String::from);
    let powder_slots = data.get("powderSlots").and_then(|v| v.as_i64()).filter(|&v| v > 0);

    // Requirements line items
    let req_entries: Vec<(String, String)> = if let Some(reqs) = requirements {
        let mut entries = Vec::new();
        if let Some(cls) = reqs.get("classRequirement").and_then(|v| v.as_str()) {
            entries.push(("Class".into(), cls[..1].to_uppercase() + &cls[1..]));
        }
        let req_skills = [
            ("level", "Combat Lv."),
            ("strength", "Str"),
            ("dexterity", "Dex"),
            ("intelligence", "Int"),
            ("defence", "Def"),
            ("agility", "Agi"),
        ];
        for (key, label) in req_skills {
            if let Some(val) = reqs.get(key).and_then(|v| v.as_i64()) {
                if val > 0 {
                    entries.push((label.into(), format!("{val}")));
                }
            }
        }
        entries
    } else {
        Vec::new()
    };

    // Base stats (damage + defence)
    let base_entries: Vec<(String, String)> = if let Some(base) = base {
        let mut entries = Vec::new();
        let damage_types = [
            ("baseDamage", "Neutral Damage"),
            ("baseEarthDamage", "Earth Damage"),
            ("baseThunderDamage", "Thunder Damage"),
            ("baseWaterDamage", "Water Damage"),
            ("baseFireDamage", "Fire Damage"),
            ("baseAirDamage", "Air Damage"),
        ];
        for (key, label) in damage_types {
            if let Some(range) = format_stat_range(base, key) {
                if range != "0" && range != "0-0" {
                    entries.push((label.to_string(), range));
                }
            }
        }

        let defence_types = [
            ("baseHealth", "Health"),
            ("baseEarthDefence", "Earth Def"),
            ("baseThunderDefence", "Thunder Def"),
            ("baseWaterDefence", "Water Def"),
            ("baseFireDefence", "Fire Def"),
            ("baseAirDefence", "Air Def"),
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
                    // Some IDs are fixed values (just a number), others are min/max objects
                    let (min, max) = if val.is_object() {
                        let min = val.get("min").and_then(|v| v.as_i64()).unwrap_or(0);
                        let max = val.get("max").and_then(|v| v.as_i64()).unwrap_or(0);
                        (min, max)
                    } else if let Some(v) = val.as_i64() {
                        (v, v)
                    } else {
                        (0, 0)
                    };
                    if min == 0 && max == 0 {
                        None
                    } else {
                        Some((camel_to_label(key), min, max))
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

    let has_reqs = !req_entries.is_empty();
    let has_base = !base_entries.is_empty();
    let has_ids = !id_entries.is_empty();
    let has_major_ids = !major_id_list.is_empty();
    let has_attack_speed = attack_speed.is_some();
    let has_powder = powder_slots.is_some();

    let req_views = req_entries.iter().map(|(label, value)| {
        let l = label.clone();
        let v = value.clone();
        view! {
            <div class="flex justify-between text-xs">
                <span class="text-text-secondary">{l}</span>
                <span class="text-text-primary font-mono">{v}</span>
            </div>
        }
    }).collect::<Vec<_>>();

    let base_views = base_entries.iter().map(|(label, value)| {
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
            // Attack speed + powder slots header
            <Show when=move || has_attack_speed || has_powder>
                <div class="flex items-center gap-3 text-xs text-text-secondary">
                    {attack_speed.clone().map(|spd| view! {
                        <span class="font-mono">{spd}</span>
                    })}
                    {powder_slots.map(|n| view! {
                        <span class="text-text-dim">{format!("[{n} Powder Slots]")}</span>
                    })}
                </div>
            </Show>

            // Requirements
            <Show when=move || has_reqs>
                <div>
                    <div class="text-[0.6rem] font-display text-text-dim tracking-wider uppercase mb-1">
                        "Requirements"
                    </div>
                    {req_views.clone()}
                </div>
            </Show>

            // Base stats
            <Show when=move || has_base>
                <div>
                    <div class="text-[0.6rem] font-display text-text-dim tracking-wider uppercase mb-1">
                        "Base Stats"
                    </div>
                    {base_views.clone()}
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
