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
                let (slot, material) = name.split_once('.')?;
                let slot_lower = slot.to_lowercase();
                Some(format!(
                    "/images/wynn/armor/{slot_lower}/{material}_{slot_lower}.png"
                ))
            } else {
                Some(format!(
                    "https://cdn.wynncraft.com/nextgen/itemguide/3.3/{name}.webp"
                ))
            }
        }
        "legacy" => {
            let value = icon.get("value").and_then(|v| v.as_str())?;
            let cdn_name = value.replace(':', "_");
            Some(format!(
                "https://cdn.wynncraft.com/nextgen/itemguide/3.3/{cdn_name}.webp"
            ))
        }
        "skin" => {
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
        // Wrapper with relative positioning so the popover anchors here
        <div
            class=move || {
                let base = format!("item-card-wrapper relative {cls}");
                if expanded.get() { format!("{base} z-30") } else { base }
            }
        >
            // The card itself — always stays collapsed height
            <div
                class=format!("item-card bg-deep rounded-lg border border-border-subtle cursor-pointer {cls}")
                style=format!("border-left: 3px solid {color}")
                on:click=move |_| expanded.update(|v| *v = !*v)
            >
                <div class="p-3 flex items-center gap-3">
                    // Icon in recessed slot
                    {icon_path.clone().map(|path| {
                        let is_local = path.starts_with('/');
                        let img_style = if is_local { "image-rendering: pixelated" } else { "" };
                        view! {
                            <div class="item-icon-slot">
                                <img
                                    src=path
                                    alt=""
                                    class="w-7 h-7 object-contain"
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
                            </div>
                        }
                    })}

                    // Name + sub info
                    <div class="min-w-0 flex-1">
                        <div
                            class="font-display text-sm tracking-wide truncate"
                            style=format!("color: {color}")
                        >
                            {display_name}
                        </div>
                        <div class="text-[0.65rem] text-text-dim flex items-center gap-2 mt-0.5">
                            <span class="capitalize">{sub_type_display}</span>
                            <Show when=move || has_level>
                                <span class="font-mono text-text-dim">{format!("Lv. {level_display}")}</span>
                            </Show>
                        </div>
                    </div>

                    // Rarity badge + expand indicator
                    <div class="flex items-center gap-2 flex-shrink-0">
                        <span
                            class="text-[0.55rem] font-display tracking-widest uppercase px-2 py-0.5 rounded-sm"
                            style=format!("color: {color}; background: {color}12; border: 1px solid {color}25")
                        >
                            {rarity_str.clone()}
                        </span>
                        <span
                            class="text-[0.6rem] text-text-dim transition-transform duration-200"
                            style=move || if expanded.get() { "transform: rotate(180deg)" } else { "" }
                        >
                            "▾"
                        </span>
                    </div>
                </div>
            </div>

            // Popover details — floats below card, doesn't affect grid row height
            <Show when=move || expanded.get()>
                // Click-away backdrop
                <div
                    class="fixed inset-0 z-10"
                    on:click=move |_| expanded.set(false)
                ></div>
                // Details panel
                <div
                    class="item-popover absolute left-0 right-0 top-full z-20 mt-1 bg-deep border border-border-subtle rounded-lg shadow-2xl animate-fade-in"
                    style=format!("border-left: 3px solid {color}")
                >
                    <ItemDetails data=data.clone() color=color.to_string() />
                </div>
            </Show>
        </div>
    }
}

/// Convert camelCase key to readable label, e.g. "rawMainAttackDamage" -> "Raw Main Attack Damage"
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
    let attack_speed = data
        .get("attackSpeed")
        .and_then(|v| v.as_str())
        .map(format_attack_speed)
        .map(String::from);
    let powder_slots = data
        .get("powderSlots")
        .and_then(|v| v.as_i64())
        .filter(|&v| v > 0);

    // Requirements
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
    let base_entries: Vec<(String, String, &str)> = if let Some(base) = base {
        let mut entries = Vec::new();
        let damage_types = [
            ("baseDamage", "Neutral Damage", "#9a9590"),
            ("baseEarthDamage", "Earth Damage", "#55ff55"),
            ("baseThunderDamage", "Thunder Damage", "#ffff55"),
            ("baseWaterDamage", "Water Damage", "#55ffff"),
            ("baseFireDamage", "Fire Damage", "#ff5555"),
            ("baseAirDamage", "Air Damage", "#e2e8f0"),
        ];
        for (key, label, elem_color) in damage_types {
            if let Some(range) = format_stat_range(base, key) {
                if range != "0" && range != "0-0" {
                    entries.push((label.to_string(), range, elem_color));
                }
            }
        }

        let defence_types = [
            ("baseHealth", "Health", "#ff5555"),
            ("baseEarthDefence", "Earth Def", "#55ff55"),
            ("baseThunderDefence", "Thunder Def", "#ffff55"),
            ("baseWaterDefence", "Water Def", "#55ffff"),
            ("baseFireDefence", "Fire Def", "#ff5555"),
            ("baseAirDefence", "Air Def", "#e2e8f0"),
        ];
        for (key, label, elem_color) in defence_types {
            if let Some(val) = base.get(key).and_then(|v| v.as_i64()) {
                if val != 0 {
                    entries.push((label.to_string(), format!("{val}"), elem_color));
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

    let req_views = req_entries
        .iter()
        .map(|(label, value)| {
            let l = label.clone();
            let v = value.clone();
            view! {
                <div class="flex justify-between text-xs py-0.5">
                    <span class="text-text-dim">{l}</span>
                    <span class="text-text-primary font-mono text-[0.7rem]">{v}</span>
                </div>
            }
        })
        .collect::<Vec<_>>();

    let base_views = base_entries
        .iter()
        .map(|(label, value, elem_color)| {
            let l = label.clone();
            let v = value.clone();
            let ec = *elem_color;
            view! {
                <div class="flex justify-between text-xs py-0.5 items-center">
                    <span class="flex items-center gap-1.5">
                        <span
                            class="w-1.5 h-1.5 rounded-full flex-shrink-0"
                            style=format!("background: {ec}")
                        ></span>
                        <span class="text-text-secondary">{l}</span>
                    </span>
                    <span class="font-mono text-[0.7rem] text-text-primary">{v}</span>
                </div>
            }
        })
        .collect::<Vec<_>>();

    let id_views = id_entries
        .iter()
        .map(|(name, min, max)| {
            let n = name.clone();
            let is_positive = *max > 0;
            let range = if min == max {
                if is_positive {
                    format!("+{min}")
                } else {
                    format!("{min}")
                }
            } else {
                format!("{min} to {max}")
            };
            let text_color = if is_positive { "#7dde6f" } else { "#e05252" };
            let prefix = if is_positive { "+" } else { "" };
            view! {
                <div class="flex justify-between text-xs py-0.5">
                    <span class="text-text-dim">{n}</span>
                    <span class="font-mono text-[0.7rem]" style=format!("color: {text_color}")>
                        {if min == max { range } else { format!("{prefix}{range}") }}
                    </span>
                </div>
            }
        })
        .collect::<Vec<_>>();

    let major_id_views = major_id_list.iter().map(|id| {
        let id = id.clone();
        let c = color.clone();
        view! {
            <span
                class="inline-block text-[0.6rem] px-2 py-0.5 rounded-sm mr-1 mb-1 font-display tracking-wide"
                style=format!("color: {c}; background: {c}10; border: 1px solid {c}20")
            >
                {id}
            </span>
        }
    }).collect::<Vec<_>>();

    view! {
        <div class="px-3 pb-3 border-t border-border-subtle/50 pt-2 space-y-2.5 animate-fade-in">
            // Attack speed + powder slots
            <Show when=move || has_attack_speed || has_powder>
                <div class="flex items-center gap-3 text-xs">
                    {attack_speed.clone().map(|spd| view! {
                        <span class="font-mono text-text-secondary text-[0.7rem]">{spd}</span>
                    })}
                    {powder_slots.map(|n| view! {
                        <span class="text-text-dim text-[0.65rem]">{format!("[{n} Powder Slots]")}</span>
                    })}
                </div>
            </Show>

            // Requirements
            <Show when=move || has_reqs>
                <div>
                    <div class="flex items-center gap-2 mb-1">
                        <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Requirements"</span>
                        <div class="h-px flex-1 bg-border-subtle/50"></div>
                    </div>
                    {req_views.clone()}
                </div>
            </Show>

            // Base stats
            <Show when=move || has_base>
                <div>
                    <div class="flex items-center gap-2 mb-1">
                        <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Base Stats"</span>
                        <div class="h-px flex-1 bg-border-subtle/50"></div>
                    </div>
                    {base_views.clone()}
                </div>
            </Show>

            // Identifications
            <Show when=move || has_ids>
                <div>
                    <div class="flex items-center gap-2 mb-1">
                        <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Identifications"</span>
                        <div class="h-px flex-1 bg-border-subtle/50"></div>
                    </div>
                    {id_views.clone()}
                </div>
            </Show>

            // Major IDs
            <Show when=move || has_major_ids>
                <div>
                    <div class="flex items-center gap-2 mb-1">
                        <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Major IDs"</span>
                        <div class="h-px flex-1 bg-border-subtle/50"></div>
                    </div>
                    <div class="mt-1">
                        {major_id_views.clone()}
                    </div>
                </div>
            </Show>

            // Lore
            {lore.map(|text| {
                view! {
                    <div class="text-[0.7rem] text-text-dim italic border-l-2 border-gold/15 pl-2.5 mt-2 leading-relaxed">
                        {text}
                    </div>
                }
            })}
        </div>
    }
}
