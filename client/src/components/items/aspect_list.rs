use leptos::prelude::*;
use sequoia_home_shared::items::AspectSearchParams;

use crate::api::items::fetch_aspects;

const DUNGEON_NAMES: &[(&str, &str)] = &[
    ("TNA", "The Nameless Anomaly"),
    ("TCC", "The Canyon Colossus"),
    ("NOL", "Nest of the Legends"),
    ("NOTG", "The Eldritch Outlook"),
];

fn rarity_color(rarity: &str) -> &'static str {
    match rarity {
        "Mythic" => "#aa00aa",
        "Fabled" => "#ff5555",
        "Legendary" => "#55ffff",
        _ => "#9a9590",
    }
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
                {["All", "Mythic", "Fabled", "Legendary"].into_iter().map(|label| {
                    let is_active = move || {
                        match rarity_filter.get().as_deref() {
                            None => label == "All",
                            Some(r) => r == label,
                        }
                    };
                    view! {
                        <button
                            class=move || {
                                let base = "px-3 py-1.5 text-xs font-display tracking-wider uppercase rounded border transition-colors";
                                if is_active() {
                                    format!("{base} bg-gold/10 text-gold border-gold/30")
                                } else {
                                    format!("{base} bg-transparent text-text-dim border-border-subtle hover:text-text-secondary hover:border-border-accent")
                                }
                            }
                            on:click=move |_| {
                                if label == "All" {
                                    rarity_filter.set(None);
                                } else {
                                    rarity_filter.set(Some(label.to_string()));
                                }
                            }
                        >
                            {label}
                        </button>
                    }
                }).collect::<Vec<_>>()}
            </div>

            <Suspense fallback=|| view! {
                <div class="text-text-dim text-sm py-8 text-center">"Loading aspects..."</div>
            }>
                {move || Suspend::new(async move {
                    let result = aspects.await;
                    match result {
                        Ok(aspect_list) => {
                            // Group by dungeon
                            let mut grouped: Vec<(String, String, Vec<(String, String)>)> = Vec::new();

                            for (code, full_name) in DUNGEON_NAMES {
                                let dungeon_aspects: Vec<(String, String)> = aspect_list
                                    .iter()
                                    .filter(|a| a.dungeon == *code)
                                    .map(|a| (a.name.clone(), a.rarity.clone()))
                                    .collect();

                                if !dungeon_aspects.is_empty() {
                                    grouped.push((code.to_string(), full_name.to_string(), dungeon_aspects));
                                }
                            }

                            if grouped.is_empty() {
                                return view! {
                                    <p class="text-text-secondary text-sm py-8 text-center">
                                        "No aspects found."
                                    </p>
                                }.into_any();
                            }

                            view! {
                                <div class="space-y-6">
                                    {grouped.into_iter().map(|(code, full_name, dungeon_aspects)| {
                                        view! {
                                            <div class="bg-surface rounded-lg border border-border-subtle p-4">
                                                <div class="flex items-center gap-2 mb-3">
                                                    <span class="font-display text-xs text-gold tracking-wider uppercase">
                                                        {code.clone()}
                                                    </span>
                                                    <span class="text-xs text-text-dim">
                                                        {full_name}
                                                    </span>
                                                </div>
                                                <div class="flex flex-wrap gap-2">
                                                    {dungeon_aspects.into_iter().map(|(name, rarity)| {
                                                        let color = rarity_color(&rarity);
                                                        view! {
                                                            <span
                                                                class="inline-block text-xs px-2 py-1 rounded font-display tracking-wide"
                                                                style=format!("color: {color}; background: {color}12; border: 1px solid {color}30")
                                                            >
                                                                {name}
                                                            </span>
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
                                <p class="text-nether text-sm">{format!("Error: {e}")}</p>
                            }.into_any()
                        }
                    }
                })}
            </Suspense>
        </div>
    }
}
