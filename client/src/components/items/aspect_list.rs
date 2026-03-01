use leptos::prelude::*;
use sequoia_home_shared::items::AspectSearchParams;

use crate::api::items::fetch_aspects;

/// (code, full name, raid icon path)
const DUNGEON_NAMES: &[(&str, &str, &str)] = &[
    ("TNA", "The Nameless Anomaly", "/images/wynn/raids/tna.png"),
    ("TCC", "The Canyon Colossus", "/images/wynn/raids/tcc.png"),
    ("NOL", "Nexus of Light", "/images/wynn/raids/nol.png"),
    (
        "NOTG",
        "Nest of the Grootslang",
        "/images/wynn/raids/notg.png",
    ),
];

const KNOWN_NORI_ASPECT_ICONS: &[&str] = &[
    "aspect_archer.gif",
    "aspect_mage.gif",
    "aspect_shaman.gif",
    "aspect_warrior.gif",
    "static_archer.png",
    "static_assassin.png",
    "static_mage.png",
    "static_shaman.png",
    "static_warrior.png",
];

fn rarity_color(rarity: &str) -> &'static str {
    match rarity {
        "Mythic" => "#aa00aa",
        "Fabled" => "#ff5555",
        "Legendary" => "#55ffff",
        _ => "#9a9590",
    }
}

/// Extract class name from nori.fish icon filename.
/// e.g. "static_warrior.png" -> "warrior", "aspect_mage.gif" -> "mage"
fn icon_to_class(icon: &str) -> Option<&str> {
    let stem = icon.rsplit_once('.').map(|(s, _)| s).unwrap_or(icon);
    stem.split_once('_').map(|(_, class)| class)
}

fn is_simple_icon_filename(icon: &str) -> bool {
    icon.bytes().all(|b| {
        b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'.'
    })
}

/// Resolve local icon path for an aspect based on its nori.fish icon filename.
fn resolve_aspect_icon(icon: &Option<String>) -> Option<String> {
    let icon_str = icon.as_deref()?;
    if !is_simple_icon_filename(icon_str) {
        return None;
    }
    if KNOWN_NORI_ASPECT_ICONS.contains(&icon_str) {
        return Some(format!("/images/wynn/aspects/{icon_str}"));
    }
    let class = icon_to_class(icon_str)?;
    Some(format!("/images/wynn/aspects/{class}.png"))
}

#[component]
pub fn AspectList() -> impl IntoView {
    let rarity_filter = RwSignal::new(None::<String>);

    let aspects = LocalResource::new(move || {
        let rarity = rarity_filter.get();
        async move {
            let params = AspectSearchParams {
                dungeon: None,
                rarity,
            };
            fetch_aspects(&params).await
        }
    });

    view! {
        <div>
            // Rarity filter buttons
            <div class="flex gap-2 mb-6">
                {[("All", None), ("Mythic", Some("Mythic")), ("Fabled", Some("Fabled")), ("Legendary", Some("Legendary"))].into_iter().map(|(label, filter_val)| {
                    let is_active = move || {
                        rarity_filter.get().as_deref() == filter_val
                    };
                    let btn_color = match label {
                        "Mythic" => "#aa00aa",
                        "Fabled" => "#ff5555",
                        "Legendary" => "#55ffff",
                        _ => "#f5c542",
                    };
                    view! {
                        <button
                            class=move || {
                                let base = "px-3.5 py-1.5 text-[0.65rem] font-display tracking-widest uppercase rounded-lg border transition-all duration-200";
                                if is_active() {
                                    format!("{base} border-current/30")
                                } else {
                                    format!("{base} bg-transparent text-text-dim border-border-subtle hover:text-text-secondary hover:border-border-accent")
                                }
                            }
                            style=move || {
                                if is_active() {
                                    format!("color: {btn_color}; background: {btn_color}12; border-color: {btn_color}30")
                                } else {
                                    String::new()
                                }
                            }
                            on:click=move |_| {
                                rarity_filter.set(filter_val.map(|s| s.to_string()));
                            }
                        >
                            {label}
                        </button>
                    }
                }).collect::<Vec<_>>()}
            </div>

            <Suspense fallback=|| view! {
                <div class="space-y-4">
                    {(0..4).map(|_| view! {
                        <div class="item-skeleton h-24"></div>
                    }).collect::<Vec<_>>()}
                </div>
            }>
                {move || Suspend::new(async move {
                    let result = aspects.await;
                    match result {
                        Ok(aspect_list) => {
                            // Group by dungeon, now with raid icon
                            let mut grouped: Vec<(String, String, String, Vec<(String, String, Option<String>)>)> = Vec::new();

                            for (code, full_name, raid_icon) in DUNGEON_NAMES {
                                let dungeon_aspects: Vec<(String, String, Option<String>)> = aspect_list
                                    .iter()
                                    .filter(|a| a.dungeon == *code)
                                    .map(|a| (a.name.clone(), a.rarity.clone(), a.icon.clone()))
                                    .collect();

                                if !dungeon_aspects.is_empty() {
                                    grouped.push((code.to_string(), full_name.to_string(), raid_icon.to_string(), dungeon_aspects));
                                }
                            }

                            if grouped.is_empty() {
                                return view! {
                                    <div class="flex flex-col items-center py-16">
                                        <p class="text-text-secondary text-sm">
                                            "No aspects found for this filter."
                                        </p>
                                    </div>
                                }.into_any();
                            }

                            view! {
                                <div class="space-y-5">
                                    {grouped.into_iter().map(|(code, full_name, raid_icon, dungeon_aspects)| {
                                        let aspect_count = dungeon_aspects.len();
                                        view! {
                                            <div class="bg-surface rounded-lg border border-border-subtle">
                                                // Dungeon header with raid boss icon
                                                <div class="px-4 py-2.5 flex items-center gap-3 border-b border-border-subtle/50">
                                                    <img
                                                        src=raid_icon
                                                        alt=""
                                                        class="w-7 h-7 object-contain flex-shrink-0"
                                                    />
                                                    <span class="font-display text-[0.7rem] text-gold tracking-widest">
                                                        {code.clone()}
                                                    </span>
                                                    <div class="dungeon-header-line"></div>
                                                    <span class="text-[0.65rem] text-text-dim">
                                                        {full_name}
                                                    </span>
                                                    <span class="text-[0.55rem] font-mono text-text-dim ml-auto">
                                                        {format!("{aspect_count}")}
                                                    </span>
                                                </div>
                                                // Aspect icon grid — inventory slot style
                                                <div class="px-4 py-4 flex flex-wrap gap-2">
                                                    {dungeon_aspects.into_iter().map(|(name, rarity, icon)| {
                                                        let color = rarity_color(&rarity);
                                                        let icon_path = resolve_aspect_icon(&icon);
                                                        view! {
                                                            <div
                                                                class="aspect-slot group relative"
                                                                style=format!("--slot-color: {color}")
                                                            >
                                                                // The icon tile
                                                                <div
                                                                    class="aspect-slot-inner"
                                                                >
                                                                    {icon_path.map(|path| view! {
                                                                        <img
                                                                            src=path
                                                                            alt=""
                                                                            class="w-7 h-7 object-contain"
                                                                            style="image-rendering: pixelated"
                                                                        />
                                                                    })}
                                                                </div>
                                                                // Tooltip on hover
                                                                <div class="aspect-tooltip">
                                                                    <span
                                                                        class="font-display text-[0.6rem] tracking-wide whitespace-nowrap"
                                                                        style=format!("color: {color}")
                                                                    >
                                                                        {name}
                                                                    </span>
                                                                </div>
                                                            </div>
                                                        }
                                                    }).collect::<Vec<_>>()}
                                                </div>
                                            </div>
                                        }
                                    }).collect::<Vec<_>>()}
                                </div>
                            }.into_any()
                        }
                        Err(e) => {
                            view! {
                                <div class="flex items-center gap-2 py-4 px-4 bg-nether/5 border border-nether/20 rounded-lg">
                                    <span class="text-nether text-sm font-mono">"!"</span>
                                    <p class="text-nether/80 text-sm">{format!("{e}")}</p>
                                </div>
                            }.into_any()
                        }
                    }
                })}
            </Suspense>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rarity_color_maps_known_values_and_fallback() {
        assert_eq!(rarity_color("Mythic"), "#aa00aa");
        assert_eq!(rarity_color("Fabled"), "#ff5555");
        assert_eq!(rarity_color("Legendary"), "#55ffff");
        assert_eq!(rarity_color("Unknown"), "#9a9590");
    }

    #[test]
    fn icon_to_class_extracts_suffix_after_first_underscore() {
        assert_eq!(icon_to_class("static_warrior.png"), Some("warrior"));
        assert_eq!(icon_to_class("aspect_mage.gif"), Some("mage"));
        assert_eq!(icon_to_class("no-underscore.png"), None);
    }

    #[test]
    fn resolve_aspect_icon_prefers_exact_local_file_for_known_nori_icons() {
        assert_eq!(
            resolve_aspect_icon(&Some("aspect_mage.gif".to_string())),
            Some("/images/wynn/aspects/aspect_mage.gif".to_string())
        );
        assert_eq!(
            resolve_aspect_icon(&Some("static_archer.png".to_string())),
            Some("/images/wynn/aspects/static_archer.png".to_string())
        );
    }

    #[test]
    fn resolve_aspect_icon_falls_back_to_legacy_class_icon_for_unknown_simple_name() {
        assert_eq!(
            resolve_aspect_icon(&Some("legacy_archer.png".to_string())),
            Some("/images/wynn/aspects/archer.png".to_string())
        );
    }

    #[test]
    fn resolve_aspect_icon_rejects_unsafe_names_and_handles_none() {
        assert_eq!(
            resolve_aspect_icon(&Some("../../static_archer.png".to_string())),
            None
        );
        assert_eq!(resolve_aspect_icon(&Some("invalid.png".to_string())), None);
        assert_eq!(resolve_aspect_icon(&None), None);
    }
}
