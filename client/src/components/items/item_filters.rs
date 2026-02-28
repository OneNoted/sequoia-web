use leptos::prelude::*;

const TYPE_OPTIONS: &[(&str, &str)] = &[
    ("", "All Types"),
    ("weapon", "Weapon"),
    ("armour", "Armour"),
    ("accessory", "Accessory"),
    ("tome", "Tome"),
    ("charm", "Charm"),
];

const WEAPON_SUB_TYPES: &[(&str, &str)] = &[
    ("", "All Weapons"),
    ("bow", "Bow"),
    ("wand", "Wand"),
    ("dagger", "Dagger"),
    ("spear", "Spear"),
    ("relik", "Relik"),
];

const ARMOUR_SUB_TYPES: &[(&str, &str)] = &[
    ("", "All Armour"),
    ("helmet", "Helmet"),
    ("chestplate", "Chestplate"),
    ("leggings", "Leggings"),
    ("boots", "Boots"),
];

const ACCESSORY_SUB_TYPES: &[(&str, &str)] = &[
    ("", "All Accessories"),
    ("ring", "Ring"),
    ("bracelet", "Bracelet"),
    ("necklace", "Necklace"),
];

const RARITY_OPTIONS: &[(&str, &str)] = &[
    ("", "All Rarities"),
    ("common", "Common"),
    ("set", "Set"),
    ("unique", "Unique"),
    ("rare", "Rare"),
    ("legendary", "Legendary"),
    ("fabled", "Fabled"),
    ("mythic", "Mythic"),
];

#[component]
pub fn ItemFilters(
    search_text: RwSignal<String>,
    selected_type: RwSignal<Option<String>>,
    selected_sub_type: RwSignal<Option<String>>,
    selected_rarity: RwSignal<Option<String>>,
    level_min: RwSignal<Option<i32>>,
    level_max: RwSignal<Option<i32>>,
    on_search: impl Fn() + 'static + Copy,
) -> impl IntoView {
    let input_class = "bg-deep border border-border-subtle rounded-lg px-3 py-2 text-sm text-text-primary placeholder:text-text-dim focus:outline-none focus:border-gold/30 search-input-glow transition-all duration-200 w-full";
    let select_class = "bg-deep border border-border-subtle rounded-lg px-3 py-2 text-xs text-text-primary focus:outline-none focus:border-gold/30 transition-colors appearance-none cursor-pointer";
    let number_class = "bg-deep border border-border-subtle rounded-lg px-2 py-2 text-xs text-text-primary focus:outline-none focus:border-gold/30 transition-colors w-20 font-mono";

    // Get available sub-type options based on selected type
    let sub_type_options = move || {
        match selected_type.get().as_deref() {
            Some("weapon") => WEAPON_SUB_TYPES.to_vec(),
            Some("armour") => ARMOUR_SUB_TYPES.to_vec(),
            Some("accessory") => ACCESSORY_SUB_TYPES.to_vec(),
            _ => vec![],
        }
    };

    view! {
        <div class="bg-surface/50 rounded-lg border border-border-subtle p-4 mb-6 space-y-3">
            // Search row
            <div class="flex gap-2">
                <div class="relative flex-1">
                    <input
                        type="text"
                        placeholder="Search items by name..."
                        class=input_class
                        prop:value=move || search_text.get()
                        on:input=move |ev| {
                            search_text.set(event_target_value(&ev));
                        }
                        on:keydown=move |ev| {
                            if ev.key() == "Enter" {
                                on_search();
                            }
                        }
                    />
                </div>
                <button
                    class="px-5 py-2 bg-gold/10 text-gold text-xs font-display tracking-widest rounded-lg border border-gold/25 hover:bg-gold/20 hover:border-gold/40 transition-all duration-200 uppercase flex-shrink-0"
                    on:click=move |_| on_search()
                >
                    "Search"
                </button>
            </div>

            // Filter row
            <div class="flex flex-wrap gap-2 items-center">
                // Type
                <select
                    class=select_class
                    on:change=move |ev| {
                        let val = event_target_value(&ev);
                        if val.is_empty() {
                            selected_type.set(None);
                            selected_sub_type.set(None);
                        } else {
                            selected_type.set(Some(val));
                            selected_sub_type.set(None);
                        }
                    }
                >
                    {TYPE_OPTIONS.iter().map(|(value, label)| {
                        view! { <option value=*value>{*label}</option> }
                    }).collect::<Vec<_>>()}
                </select>

                // Sub-type (conditional)
                {move || {
                    let opts = sub_type_options();
                    if opts.is_empty() {
                        None
                    } else {
                        Some(view! {
                            <select
                                class=select_class
                                on:change=move |ev| {
                                    let val = event_target_value(&ev);
                                    selected_sub_type.set(if val.is_empty() { None } else { Some(val) });
                                }
                            >
                                {opts.into_iter().map(|(value, label)| {
                                    view! { <option value=value>{label}</option> }
                                }).collect::<Vec<_>>()}
                            </select>
                        })
                    }
                }}

                // Rarity
                <select
                    class=select_class
                    on:change=move |ev| {
                        let val = event_target_value(&ev);
                        selected_rarity.set(if val.is_empty() { None } else { Some(val) });
                    }
                >
                    {RARITY_OPTIONS.iter().map(|(value, label)| {
                        view! { <option value=*value>{*label}</option> }
                    }).collect::<Vec<_>>()}
                </select>

                // Separator
                <div class="w-px h-5 bg-border-subtle hidden sm:block"></div>

                // Level range
                <div class="flex items-center gap-1.5 text-xs text-text-dim">
                    <span class="font-display tracking-wide text-[0.6rem] uppercase">"Lv."</span>
                    <input
                        type="number"
                        placeholder="min"
                        min="1"
                        max="110"
                        class=number_class
                        on:input=move |ev| {
                            let val = event_target_value(&ev);
                            level_min.set(val.parse::<i32>().ok());
                        }
                    />
                    <span class="text-border-accent">"–"</span>
                    <input
                        type="number"
                        placeholder="max"
                        min="1"
                        max="110"
                        class=number_class
                        on:input=move |ev| {
                            let val = event_target_value(&ev);
                            level_max.set(val.parse::<i32>().ok());
                        }
                    />
                </div>
            </div>
        </div>
    }
}
