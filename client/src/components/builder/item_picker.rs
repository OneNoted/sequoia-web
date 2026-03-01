use leptos::prelude::*;

use sequoia_home_shared::builder::crafting::decode_crafted_hash;
use sequoia_home_shared::builder::item::BuilderItem;
use sequoia_home_shared::builder::types::{EquipmentEntry, EquipmentSlot};

use super::BuildState;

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

#[component]
pub fn ItemPicker(slot_type: EquipmentSlot, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let state = expect_context::<BuildState>();
    let search_text = RwSignal::new(String::new());
    let selected_rarity = RwSignal::new(None::<String>);
    let hash_input = RwSignal::new(String::new());

    let valid_sub_types = slot_type.valid_sub_types();
    let item_type = slot_type.item_type();
    let slot_label = slot_type.label();
    let slot_idx = slot_type.index();
    let max_level = move || state.level.get() as i32;

    let filtered_items = move || {
        let query = search_text.get().to_lowercase();
        let rarity = selected_rarity.get();
        let lvl = max_level();
        let items = state.item_list.get();

        items
            .iter()
            .filter(|item| {
                // Filter by item type
                if item.item_type != item_type {
                    return false;
                }

                // Filter by sub type
                if let Some(ref sub) = item.sub_type {
                    if !valid_sub_types.iter().any(|s| s.eq_ignore_ascii_case(sub)) {
                        return false;
                    }
                    // Weapon slot is class-locked
                    if slot_type == EquipmentSlot::Weapon
                        && !sub.eq_ignore_ascii_case(state.class.get().weapon_type())
                    {
                        return false;
                    }
                } else {
                    return false;
                }

                // Filter by level
                if item.level > lvl {
                    return false;
                }

                // Filter by rarity
                if let Some(ref r) = rarity {
                    if item.rarity.as_deref() != Some(r.as_str()) {
                        return false;
                    }
                }

                // Filter by search text
                if !query.is_empty() && !item.internal_name.to_lowercase().contains(&query) {
                    return false;
                }

                true
            })
            .cloned()
            .collect::<Vec<_>>()
    };

    let on_select = move |name: String| {
        state.equipment[slot_idx].set(EquipmentEntry::Normal { name });
        on_close.run(());
    };

    let on_clear = move |_| {
        state.equipment[slot_idx].set(EquipmentEntry::Empty);
        state.powders[slot_idx].set(Vec::new());
        on_close.run(());
    };

    let on_set_hash = move |is_crafted: bool| {
        let raw = hash_input.get().trim().to_string();
        if raw.is_empty() {
            return;
        }
        let cleaned = raw
            .strip_prefix("CR-")
            .or_else(|| raw.strip_prefix("CI-"))
            .unwrap_or(&raw)
            .to_string();
        if is_crafted {
            if let Some(source) = decode_crafted_hash(&cleaned) {
                state.equipment[slot_idx].set(EquipmentEntry::Crafted {
                    source,
                    display_name: None,
                });
            }
        } else {
            state.equipment[slot_idx].set(EquipmentEntry::Custom { hash: cleaned });
        }
        on_close.run(());
    };

    view! {
        // Backdrop
        <div
            class="builder-modal-backdrop"
            on:click=move |_| on_close.run(())
        ></div>

        // Modal
        <div class="builder-modal">
            <div class="builder-modal-header">
                <div class="flex items-center gap-2">
                    <span class="font-display text-sm text-gold tracking-wider">{slot_label}</span>
                    <span class="text-[0.55rem] text-text-dim font-mono">
                        {move || format!("{} items", filtered_items().len())}
                    </span>
                </div>
                <div class="flex items-center gap-2">
                    <button
                        class="text-[0.55rem] font-display text-text-dim hover:text-nether tracking-widest uppercase transition-colors"
                        on:click=on_clear
                    >
                        "Clear"
                    </button>
                    <button
                        class="text-text-dim hover:text-text-primary text-lg leading-none transition-colors"
                        on:click=move |_| on_close.run(())
                    >
                        "\u{00d7}"
                    </button>
                </div>
            </div>

            <div class="px-4 py-3 border-b border-border-subtle space-y-3">
                // Search
                <input
                    type="text"
                    placeholder="Search items..."
                    class="w-full bg-surface border border-border-subtle rounded px-3 py-2 text-xs text-text-primary placeholder:text-text-dim focus-ring search-input-glow"
                    prop:value=move || search_text.get()
                    on:input=move |ev| search_text.set(event_target_value(&ev))
                />

                // Crafted/custom hash input
                <div class="flex items-center gap-2">
                    <input
                        type="text"
                        placeholder="CR-... or CI-... hash"
                        class="w-full bg-surface border border-border-subtle rounded px-3 py-2 text-xs text-text-primary placeholder:text-text-dim focus-ring search-input-glow font-mono"
                        prop:value=move || hash_input.get()
                        on:input=move |ev| hash_input.set(event_target_value(&ev))
                    />
                    <button
                        class="text-[0.55rem] font-display tracking-widest uppercase px-2 py-1 rounded border border-border-subtle text-text-dim hover:text-gold hover:border-gold/30 transition-colors"
                        on:click=move |_| on_set_hash(true)
                    >
                        "CR"
                    </button>
                    <button
                        class="text-[0.55rem] font-display tracking-widest uppercase px-2 py-1 rounded border border-border-subtle text-text-dim hover:text-gold hover:border-gold/30 transition-colors"
                        on:click=move |_| on_set_hash(false)
                    >
                        "CI"
                    </button>
                </div>

                // Rarity filters
                <div class="flex flex-wrap gap-1.5">
                    <RarityFilterButton label="All" value=None selected=selected_rarity />
                    <RarityFilterButton label="Mythic" value=Some("mythic".into()) selected=selected_rarity />
                    <RarityFilterButton label="Fabled" value=Some("fabled".into()) selected=selected_rarity />
                    <RarityFilterButton label="Legendary" value=Some("legendary".into()) selected=selected_rarity />
                    <RarityFilterButton label="Rare" value=Some("rare".into()) selected=selected_rarity />
                    <RarityFilterButton label="Unique" value=Some("unique".into()) selected=selected_rarity />
                    <RarityFilterButton label="Set" value=Some("set".into()) selected=selected_rarity />
                </div>
            </div>

            <div class="builder-modal-body scrollbar-thin">
                <div class="space-y-1">
                    {move || {
                        let mut items = filtered_items();
                        items.sort_by(|a, b| {
                            b.level
                                .cmp(&a.level)
                                .then_with(|| a.internal_name.cmp(&b.internal_name))
                        });
                        if items.is_empty() {
                            view! {
                                <div class="py-8 text-center text-text-dim text-sm">
                                    "No items match your filters"
                                </div>
                            }.into_any()
                        } else {
                            items.into_iter().take(100).map(|item| {
                                let name = item.internal_name.clone();
                                let name_clone = name.clone();
                                view! {
                                    <ItemRow
                                        item=item
                                        on_click=move || on_select(name_clone.clone())
                                    />
                                }
                            }).collect::<Vec<_>>().into_any()
                        }
                    }}
                </div>
            </div>
        </div>
    }
}

#[component]
fn ItemRow(item: BuilderItem, #[prop(into)] on_click: Callback<()>) -> impl IntoView {
    let rarity = item.rarity.clone().unwrap_or_default();
    let color = rarity_color(&rarity);
    let name = item.internal_name.clone();
    let sub_type = item.sub_type.clone().unwrap_or_default();
    let level = item.level;

    view! {
        <div
            class="flex items-center gap-3 px-3 py-2 rounded-md cursor-pointer transition-colors hover:bg-surface"
            style=format!("border-left: 2px solid {color}")
            on:click=move |_| on_click.run(())
        >
            <div class="min-w-0 flex-1">
                <div
                    class="font-display text-xs tracking-wide truncate"
                    style=format!("color: {color}")
                >
                    {name}
                </div>
                <div class="text-[0.6rem] text-text-dim capitalize">{sub_type}</div>
            </div>
            <span class="text-[0.6rem] text-text-dim font-mono flex-shrink-0">
                {format!("Lv. {level}")}
            </span>
            <span
                class="text-[0.45rem] font-display tracking-widest uppercase px-1.5 py-0.5 rounded-sm flex-shrink-0"
                style=format!("color: {color}; background: {color}10; border: 1px solid {color}20")
            >
                {rarity}
            </span>
        </div>
    }
}

#[component]
fn RarityFilterButton(
    label: &'static str,
    value: Option<String>,
    selected: RwSignal<Option<String>>,
) -> impl IntoView {
    let val = value.clone();
    let val2 = value.clone();

    let color = match value.as_deref() {
        Some("mythic") => "#aa00aa",
        Some("fabled") => "#ff5555",
        Some("legendary") => "#55ffff",
        Some("rare") => "#ff55ff",
        Some("unique") => "#ffff55",
        Some("set") => "#55ff55",
        _ => "#9a9590",
    };

    view! {
        <button
            class=move || {
                let is_active = selected.get() == val;
                if is_active {
                    "text-[0.55rem] font-display tracking-widest uppercase px-2 py-1 rounded transition-colors"
                } else {
                    "text-[0.55rem] font-display tracking-widest uppercase px-2 py-1 rounded transition-colors text-text-dim hover:text-text-secondary"
                }
            }
            style=move || {
                let is_active = selected.get() == val2;
                if is_active {
                    format!("color: {color}; background: {color}15; border: 1px solid {color}30")
                } else {
                    "border: 1px solid transparent".to_string()
                }
            }
            on:click={
                let v = value.clone();
                move |_| selected.set(v.clone())
            }
        >
            {label}
        </button>
    }
}
