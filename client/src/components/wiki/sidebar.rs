use leptos::prelude::*;

/// Category definitions with Wynncraft rarity color mapping.
pub const CATEGORIES: &[(&str, &str, &str)] = &[
    ("class-builds", "Class Builds", "#a855f7"),         // Enchant purple
    ("raid-strategies", "Raid Strategies", "#e05252"),    // Nether red
    ("leveling-paths", "Leveling Paths", "#7dde6f"),     // XP green
    ("gear-progression", "Gear Progression", "#5ce8e4"), // Diamond cyan
    ("wars-territories", "Wars & Territories", "#4a6ce6"), // Lapis blue
    ("guild-events", "Guild Events", "#f5c542"),         // Gold
    ("wynncraft-lore", "Wynncraft Lore", "#50c878"),     // Emerald green
    ("faq", "FAQ", "#9a9590"),                           // Text secondary
];

#[component]
pub fn WikiSidebar(
    active_category: RwSignal<Option<String>>,
    search_query: RwSignal<String>,
) -> impl IntoView {
    view! {
        <aside class="wiki-sidebar w-60 shrink-0 bg-deep border-r border-border-subtle p-4 hidden md:flex flex-col gap-4 overflow-y-auto">
            // Search
            <div>
                <input
                    type="text"
                    placeholder="Search articles..."
                    class="w-full bg-surface border border-border-subtle rounded px-3 py-1.5 text-sm text-text-primary placeholder:text-text-dim focus:border-gold/40 focus:outline-none transition-colors"
                    on:input=move |ev| {
                        search_query.set(event_target_value(&ev));
                    }
                />
            </div>

            // Category list
            <div class="flex flex-col gap-0.5">
                <h3 class="font-display text-xs text-text-dim tracking-wider uppercase mb-2">
                    "Categories"
                </h3>

                // "All" option
                <button
                    class=move || {
                        let base = "flex items-center gap-2 px-2 py-1.5 rounded text-sm transition-colors text-left w-full";
                        if active_category.get().is_none() {
                            format!("{base} bg-surface text-gold")
                        } else {
                            format!("{base} text-text-secondary hover:text-text-primary hover:bg-surface/50")
                        }
                    }
                    on:click=move |_| active_category.set(None)
                >
                    <span class="w-2 h-2 rounded-full bg-text-dim shrink-0" />
                    "All Articles"
                </button>

                {CATEGORIES.iter().map(|(slug, label, color)| {
                    let slug = slug.to_string();
                    let label = *label;
                    let color = *color;
                    let slug_clone = slug.clone();

                    view! {
                        <button
                            class=move || {
                                let base = "flex items-center gap-2 px-2 py-1.5 rounded text-sm transition-colors text-left w-full";
                                if active_category.get().as_deref() == Some(&slug) {
                                    format!("{base} bg-surface text-gold")
                                } else {
                                    format!("{base} text-text-secondary hover:text-text-primary hover:bg-surface/50")
                                }
                            }
                            on:click=move |_| active_category.set(Some(slug_clone.clone()))
                        >
                            <span
                                class="w-2 h-2 rounded-full shrink-0"
                                style=format!("background-color: {color}")
                            />
                            {label}
                        </button>
                    }
                }).collect::<Vec<_>>()}
            </div>
        </aside>
    }
}
