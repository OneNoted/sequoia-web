use leptos::prelude::*;

use sequoia_home_shared::builder::types::EquipmentSlot;

use super::BuildState;

#[component]
pub fn EquipmentPanel() -> impl IntoView {
    let active_picker = RwSignal::new(None::<EquipmentSlot>);

    view! {
        <div>
            <div class="flex items-center gap-2 mb-3">
                <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Equipment"</span>
                <div class="h-px flex-1 bg-border-subtle/50"></div>
                <ResetButton />
            </div>

            <div class="equipment-grid">
                // Left column: armor
                <div class="space-y-2">
                    <SlotButton slot_type=EquipmentSlot::Helmet on_click=move || active_picker.set(Some(EquipmentSlot::Helmet)) />
                    <SlotButton slot_type=EquipmentSlot::Chestplate on_click=move || active_picker.set(Some(EquipmentSlot::Chestplate)) />
                    <SlotButton slot_type=EquipmentSlot::Leggings on_click=move || active_picker.set(Some(EquipmentSlot::Leggings)) />
                    <SlotButton slot_type=EquipmentSlot::Boots on_click=move || active_picker.set(Some(EquipmentSlot::Boots)) />
                </div>

                // Right column: weapon + accessories
                <div class="space-y-2">
                    <SlotButton slot_type=EquipmentSlot::Weapon on_click=move || active_picker.set(Some(EquipmentSlot::Weapon)) />
                    <SlotButton slot_type=EquipmentSlot::Ring1 on_click=move || active_picker.set(Some(EquipmentSlot::Ring1)) />
                    <SlotButton slot_type=EquipmentSlot::Ring2 on_click=move || active_picker.set(Some(EquipmentSlot::Ring2)) />
                    <SlotButton slot_type=EquipmentSlot::Bracelet on_click=move || active_picker.set(Some(EquipmentSlot::Bracelet)) />
                    <SlotButton slot_type=EquipmentSlot::Necklace on_click=move || active_picker.set(Some(EquipmentSlot::Necklace)) />
                </div>
            </div>

            // Item picker modal
            {move || {
                active_picker.get().map(|slot_type| {
                    view! {
                        <super::item_picker::ItemPicker
                            slot_type=slot_type
                            on_close=move || active_picker.set(None)
                        />
                    }
                })
            }}
        </div>
    }
}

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
fn SlotButton(
    slot_type: EquipmentSlot,
    #[prop(into)] on_click: Callback<()>,
) -> impl IntoView {
    let state = expect_context::<BuildState>();
    let slot_idx = slot_type.index();
    let label = slot_type.label();

    let item_data = move || {
        let name = state.equipment[slot_idx].get()?;
        let db = state.item_db.get();
        db.get(&name).cloned()
    };

    view! {
        <div
            class=move || {
                if item_data().is_some() {
                    "equipment-slot"
                } else {
                    "equipment-slot equipment-slot-empty"
                }
            }
            style=move || {
                match item_data() {
                    Some(ref item) => {
                        let color = rarity_color(item.rarity.as_deref().unwrap_or(""));
                        format!("--rarity: {color}; border-left: 3px solid {color}")
                    }
                    None => String::new()
                }
            }
            on:click=move |_| on_click.run(())
        >
            {move || match item_data() {
                Some(item) => {
                    let rarity = item.rarity.clone().unwrap_or_default();
                    let color = rarity_color(&rarity);
                    let name = item.internal_name.clone();
                    let sub_type = item.sub_type.clone().unwrap_or_default();
                    let level = item.level;

                    view! {
                        <div class="equipment-icon" style=format!("border-color: {color}")>
                            <span class="text-[0.55rem] font-display text-text-dim uppercase tracking-wider">
                                {sub_type[..sub_type.len().min(3)].to_string()}
                            </span>
                        </div>
                        <div class="min-w-0 flex-1">
                            <div
                                class="font-display text-xs tracking-wide truncate"
                                style=format!("color: {color}")
                            >
                                {name}
                            </div>
                            <div class="text-[0.6rem] text-text-dim flex items-center gap-2 mt-0.5">
                                <span class="capitalize">{sub_type.clone()}</span>
                                <span class="font-mono">{format!("Lv. {level}")}</span>
                            </div>
                        </div>
                        <span
                            class="text-[0.5rem] font-display tracking-widest uppercase px-1.5 py-0.5 rounded-sm flex-shrink-0"
                            style=format!("color: {color}; background: {color}12; border: 1px solid {color}25")
                        >
                            {rarity}
                        </span>
                    }.into_any()
                }
                None => {
                    view! {
                        <div class="flex flex-col items-center gap-1 py-2 w-full">
                            <span class="text-text-dim/40 text-lg">"+"</span>
                            <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">
                                {label}
                            </span>
                        </div>
                    }.into_any()
                }
            }}
        </div>
    }
}

#[component]
fn ResetButton() -> impl IntoView {
    let state = expect_context::<BuildState>();

    let on_reset = move |_| {
        for sig in &state.equipment {
            sig.set(None);
        }
        for sig in &state.powders {
            sig.set(Vec::new());
        }
        for sig in &state.skill_points {
            sig.set(0);
        }
    };

    view! {
        <button
            class="text-[0.55rem] font-display text-text-dim hover:text-nether tracking-widest uppercase transition-colors"
            on:click=on_reset
        >
            "Reset"
        </button>
    }
}
