use std::collections::{BTreeMap, BTreeSet};

use leptos::prelude::*;

use sequoia_home_shared::builder::types::{EquipmentEntry, EquipmentSlot};

use super::BuildState;

const EMPTY_INGREDIENT_ID: u16 = 4000;

#[derive(Default, Clone, PartialEq)]
struct CostData {
    quest_requirements: Vec<String>,
    quest_items: Vec<String>,
    materials: Vec<(String, i32)>,
    ingredients: Vec<(String, i32)>,
}

#[component]
pub fn CostRequirementsPanel() -> impl IntoView {
    let state = expect_context::<BuildState>();

    let cost_data = Memo::new(move |_| {
        let items = state.item_db.get();
        let recipes = state.crafting_recipes.get();
        let ingredients = state.crafting_ingredients.get();

        let mut quest_requirements = BTreeSet::new();
        let mut quest_items = BTreeSet::new();
        let mut material_totals: BTreeMap<String, i32> = BTreeMap::new();
        let mut ingredient_totals: BTreeMap<String, i32> = BTreeMap::new();

        for slot in EquipmentSlot::ALL {
            match state.equipment[slot.index()].get() {
                EquipmentEntry::Normal { name } => {
                    if let Some(item) = items.get(&name) {
                        if let Some(quest) = item.requirements.quest.as_deref() {
                            quest_requirements.insert(quest.to_string());
                        }
                        if item.restrictions.iter().any(|r| r == "quest item") {
                            quest_items.insert(item.internal_name.clone());
                        }
                    }
                }
                EquipmentEntry::Crafted { source, .. } => {
                    if let Some(recipe) = recipes.get(&source.recipe_id) {
                        for mat in &recipe.materials {
                            *material_totals.entry(mat.item.clone()).or_default() += mat.amount;
                        }
                    }

                    for ingredient_id in source.ingredient_ids {
                        if ingredient_id == EMPTY_INGREDIENT_ID {
                            continue;
                        }
                        if let Some(ingredient) = ingredients.get(&ingredient_id) {
                            *ingredient_totals
                                .entry(ingredient.display_name.clone())
                                .or_default() += 1;
                        }
                    }
                }
                EquipmentEntry::Custom { .. } | EquipmentEntry::Empty => {}
            }
        }

        CostData {
            quest_requirements: quest_requirements.into_iter().collect(),
            quest_items: quest_items.into_iter().collect(),
            materials: material_totals.into_iter().collect(),
            ingredients: ingredient_totals.into_iter().collect(),
        }
    });

    view! {
        <div>
            <div class="flex items-center gap-2 mb-3">
                <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Cost & Requirements"</span>
                <div class="h-px flex-1 bg-border-subtle/50"></div>
            </div>

            <div class="bg-deep rounded-lg border border-border-subtle p-3 space-y-3">
                <Show
                    when=move || {
                        let d = cost_data.get();
                        !d.quest_requirements.is_empty()
                            || !d.quest_items.is_empty()
                            || !d.materials.is_empty()
                            || !d.ingredients.is_empty()
                    }
                    fallback=move || {
                        view! {
                            <div class="text-[0.7rem] text-text-dim text-center py-1.5">
                                "No extra requirements for this build"
                            </div>
                        }
                    }
                >
                    <Show when=move || !cost_data.get().quest_requirements.is_empty()>
                        <div>
                            <div class="text-[0.55rem] text-text-dim uppercase tracking-wider mb-1.5">"Quest Requirements"</div>
                            <div class="space-y-0.5">
                                {move || cost_data.get().quest_requirements.into_iter().map(|quest| {
                                    view! {
                                        <div class="flex items-center gap-1.5 text-[0.7rem] text-text-secondary">
                                            <span class="text-gold">"◆"</span>
                                            <span>{quest}</span>
                                        </div>
                                    }
                                }).collect::<Vec<_>>()}
                            </div>
                        </div>
                    </Show>

                    <Show when=move || !cost_data.get().quest_items.is_empty()>
                        <div>
                            <div class="text-[0.55rem] text-text-dim uppercase tracking-wider mb-1.5">"Quest Items"</div>
                            <div class="space-y-0.5">
                                {move || cost_data.get().quest_items.into_iter().map(|item| {
                                    view! {
                                        <div class="text-[0.7rem] text-text-secondary">{item}</div>
                                    }
                                }).collect::<Vec<_>>()}
                            </div>
                        </div>
                    </Show>

                    <Show when=move || !cost_data.get().materials.is_empty()>
                        <div>
                            <div class="text-[0.55rem] text-text-dim uppercase tracking-wider mb-1.5">"Crafting Materials"</div>
                            <div class="space-y-0.5">
                                {move || cost_data.get().materials.into_iter().map(|(name, amount)| {
                                    view! {
                                        <div class="flex items-center justify-between text-[0.7rem]">
                                            <span class="text-text-secondary">{name}</span>
                                            <span class="font-mono text-text-dim">{format!("x{amount}")}</span>
                                        </div>
                                    }
                                }).collect::<Vec<_>>()}
                            </div>
                        </div>
                    </Show>

                    <Show when=move || !cost_data.get().ingredients.is_empty()>
                        <div>
                            <div class="text-[0.55rem] text-text-dim uppercase tracking-wider mb-1.5">"Crafting Ingredients"</div>
                            <div class="space-y-0.5">
                                {move || cost_data.get().ingredients.into_iter().map(|(name, count)| {
                                    view! {
                                        <div class="flex items-center justify-between text-[0.7rem]">
                                            <span class="text-text-secondary">{name}</span>
                                            <span class="font-mono text-text-dim">{if count > 1 { format!("x{count}") } else { String::new() }}</span>
                                        </div>
                                    }
                                }).collect::<Vec<_>>()}
                            </div>
                        </div>
                    </Show>
                </Show>
            </div>
        </div>
    }
}
