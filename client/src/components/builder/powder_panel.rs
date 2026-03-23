use leptos::prelude::*;

use sequoia_home_shared::builder::types::{Element, EquipmentSlot, Powder};

use super::BuildState;

#[component]
pub fn PowderPanel() -> impl IntoView {
    let state = expect_context::<BuildState>();

    let powder_slots: Vec<(EquipmentSlot, &'static str)> = vec![
        (EquipmentSlot::Weapon, "Weapon"),
        (EquipmentSlot::Helmet, "Helmet"),
        (EquipmentSlot::Chestplate, "Chestplate"),
        (EquipmentSlot::Leggings, "Leggings"),
        (EquipmentSlot::Boots, "Boots"),
    ];

    view! {
        <div>
            <div class="flex items-center gap-2 mb-3">
                <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Powders"</span>
                <div class="h-px flex-1 bg-border-subtle/50"></div>
            </div>

            <div class="space-y-2">
                {powder_slots.into_iter().map(|(slot, label)| {
                    let slot_idx = slot.index();
                    let has_item = move || !state.equipment[slot_idx].get().is_empty();
                    let max_powders = move || {
                        match state.equipment[slot_idx].get() {
                            sequoia_home_shared::builder::types::EquipmentEntry::Normal { name } => state
                                .item_db
                                .get()
                                .get(&name)
                                .map(|i| i.powder_slots)
                                .unwrap_or(0),
                            _ => 0,
                        }
                    };

                    view! {
                        <Show when=move || { has_item() && max_powders() > 0 }>
                            <PowderSlotRow
                                label=label
                                slot_idx=slot_idx
                                max_slots=Signal::derive(max_powders)
                            />
                        </Show>
                    }
                }).collect::<Vec<_>>()}
            </div>
        </div>
    }
}

#[component]
fn PowderSlotRow(label: &'static str, slot_idx: usize, max_slots: Signal<u8>) -> impl IntoView {
    let state = expect_context::<BuildState>();

    let add_powder = move |element: Element, tier: u8| {
        let max = max_slots.get() as usize;
        state.powders[slot_idx].update(|powders| {
            if powders.len() < max {
                powders.push(Powder::new(element, tier));
            }
        });
    };

    let remove_last = move |_| {
        state.powders[slot_idx].update(|powders| {
            powders.pop();
        });
    };

    view! {
        <div class="flex items-center gap-3">
            <span class="text-[0.55rem] font-display text-text-dim tracking-wider w-20 truncate">
                {label}
            </span>

            // Current powders
            <div class="flex items-center gap-1 flex-1">
                {move || {
                    let powders = state.powders[slot_idx].get();
                    let max = max_slots.get() as usize;

                    let mut dots: Vec<leptos::prelude::AnyView> = powders.iter().map(|p| {
                        let class = match p.element {
                            Element::Earth => "powder-dot powder-dot-earth",
                            Element::Thunder => "powder-dot powder-dot-thunder",
                            Element::Water => "powder-dot powder-dot-water",
                            Element::Fire => "powder-dot powder-dot-fire",
                            Element::Air => "powder-dot powder-dot-air",
                        };
                        let tier = p.tier;
                        view! {
                            <span class=class title=format!("{} T{}", p.element.name(), tier)>
                                {format!("{tier}")}
                            </span>
                        }.into_any()
                    }).collect();

                    // Empty slots
                    let remaining = max.saturating_sub(powders.len());
                    for _ in 0..remaining {
                        dots.push(view! {
                            <span class="powder-dot powder-dot-empty">""</span>
                        }.into_any());
                    }

                    dots
                }}
            </div>

            // Quick add buttons
            <div class="flex items-center gap-0.5">
                {Element::ALL.iter().map(|&elem| {
                    let color = elem.color();
                    view! {
                        <button
                            class="w-5 h-5 rounded text-[0.45rem] font-mono transition-colors border border-transparent hover:border-current"
                            style=format!("color: {color}")
                            title=format!("Add {} T6", elem.name())
                            on:click=move |_| add_powder(elem, 6)
                        >
                            {&elem.short_name()[..1]}
                        </button>
                    }
                }).collect::<Vec<_>>()}
                <button
                    class="w-5 h-5 rounded text-[0.55rem] text-text-dim hover:text-nether transition-colors"
                    title="Remove last powder"
                    on:click=remove_last
                >
                    "\u{00d7}"
                </button>
            </div>
        </div>
    }
}
