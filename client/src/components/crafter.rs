use std::collections::HashMap;

use leptos::prelude::*;

use sequoia_home_shared::builder::crafting::{
    decode_crafted_hash, encode_crafted_hash, reconstruct_crafted_item,
};
use sequoia_home_shared::builder::types::CraftedSourceData;
use sequoia_home_shared::items::{WynnCraftingIngredient, WynnCraftingRecipe};

use crate::api::builder::{fetch_crafting_ingredients, fetch_crafting_recipes};

#[component]
pub fn CrafterPage() -> impl IntoView {
    let loading = RwSignal::new(true);
    let error = RwSignal::new(None::<String>);

    let recipes = RwSignal::new(HashMap::<u16, WynnCraftingRecipe>::new());
    let ingredients = RwSignal::new(HashMap::<u16, WynnCraftingIngredient>::new());

    let slot_param = RwSignal::new(query_param("slot").unwrap_or_else(|| "weapon".to_string()));
    let class_param = RwSignal::new(query_param("class").unwrap_or_else(|| "archer".to_string()));

    let selected_recipe_id = RwSignal::new(None::<u16>);
    let ingredient_inputs: [RwSignal<String>; 6] =
        std::array::from_fn(|_| RwSignal::new(String::new()));
    let material_tier_1 = RwSignal::new(1u8);
    let material_tier_2 = RwSignal::new(1u8);
    let attack_speed_index = RwSignal::new(1u8);
    let import_text = RwSignal::new(String::new());

    // Load crafting datasets
    {
        leptos::task::spawn_local(async move {
            let recipes_result = fetch_crafting_recipes().await;
            let ingredients_result = fetch_crafting_ingredients().await;

            match recipes_result {
                Ok(v) => {
                    let mut map = HashMap::with_capacity(v.len());
                    for r in v {
                        map.insert(r.id, r);
                    }
                    recipes.set(map);
                }
                Err(e) => error.set(Some(format!("Failed to load recipes: {e}"))),
            }

            match ingredients_result {
                Ok(v) => {
                    let mut map = HashMap::with_capacity(v.len());
                    for i in v {
                        map.insert(i.id, i);
                    }
                    ingredients.set(map);
                }
                Err(e) => error.set(Some(format!("Failed to load ingredients: {e}"))),
            }

            loading.set(false);
        });
    }

    // Select first available recipe for the current slot/class.
    {
        Effect::new(move |_| {
            if selected_recipe_id.get().is_some() {
                return;
            }
            let filtered =
                filtered_recipe_ids(&recipes.get(), &slot_param.get(), &class_param.get());
            if let Some(first) = filtered.first() {
                selected_recipe_id.set(Some(*first));
            }
        });
    }

    let ingredient_by_name: Memo<HashMap<String, u16>> = Memo::new(move |_| {
        let mut map = HashMap::new();
        for ing in ingredients.get().values() {
            map.insert(ing.name.to_ascii_lowercase(), ing.id);
            map.insert(ing.display_name.to_ascii_lowercase(), ing.id);
        }
        map
    });

    let source_memo: Memo<Option<CraftedSourceData>> = Memo::new(move |_| {
        let recipe_id = selected_recipe_id.get()?;
        let mut ingredient_ids = [4000u16; 6];
        let by_name = ingredient_by_name.get();

        for (idx, sig) in ingredient_inputs.iter().enumerate() {
            let raw = sig.get();
            let val = raw.trim();
            if val.is_empty() {
                ingredient_ids[idx] = 4000;
                continue;
            }
            if let Ok(num) = val.parse::<u16>() {
                ingredient_ids[idx] = num;
            } else if let Some(id) = by_name.get(&val.to_ascii_lowercase()) {
                ingredient_ids[idx] = *id;
            }
        }

        Some(CraftedSourceData {
            ingredient_ids,
            recipe_id,
            material_tiers: [
                material_tier_1.get().clamp(1, 3),
                material_tier_2.get().clamp(1, 3),
            ],
            attack_speed_index: attack_speed_index.get().min(2),
        })
    });

    let preview_item = move || {
        let source = source_memo.get()?;
        reconstruct_crafted_item(&source, &recipes.get(), &ingredients.get(), None)
    };

    let cr_hash = Memo::new(move |_| source_memo.get().map(|src| encode_crafted_hash(&src)));

    let on_import_hash = move |_| {
        let raw = import_text.get();
        let Some(src) = decode_crafted_hash(raw.trim()) else {
            return;
        };

        selected_recipe_id.set(Some(src.recipe_id));
        material_tier_1.set(src.material_tiers[0]);
        material_tier_2.set(src.material_tiers[1]);
        attack_speed_index.set(src.attack_speed_index.min(2));
        for (idx, id) in src.ingredient_ids.iter().enumerate() {
            if *id == 4000 {
                ingredient_inputs[idx].set(String::new());
            } else {
                ingredient_inputs[idx].set(id.to_string());
            }
        }
    };

    view! {
        <div class="pt-14 min-h-screen">
            <div class="relative z-10 max-w-6xl mx-auto px-4 sm:px-6 py-8 space-y-6">
                <div class="mb-2">
                    <h1 class="font-display text-xl sm:text-2xl text-gold-gradient tracking-widest">"CRAFTER"</h1>
                    <p class="text-xs text-text-dim tracking-wide">"Create a crafted item and equip it in the builder."</p>
                </div>

                <Show when=move || loading.get()>
                    <div class="text-text-dim text-sm">"Loading crafting data..."</div>
                </Show>

                <Show when=move || error.get().is_some()>
                    <div class="builder-warning">{move || error.get().unwrap_or_default()}</div>
                </Show>

                <Show when=move || !loading.get()>
                    <div class="grid md:grid-cols-2 gap-6">
                        <div class="space-y-4 bg-deep rounded-lg border border-border-subtle p-4">
                            <div class="flex items-center gap-2">
                                <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Slot"</span>
                                <select
                                    class="bg-surface border border-border-subtle rounded px-2 py-1 text-xs text-text-primary font-mono"
                                    prop:value=move || slot_param.get()
                                    on:change=move |ev| {
                                        slot_param.set(event_target_value(&ev));
                                        selected_recipe_id.set(None);
                                    }
                                >
                                    <option value="weapon">"Weapon"</option>
                                    <option value="helmet">"Helmet"</option>
                                    <option value="chestplate">"Chestplate"</option>
                                    <option value="leggings">"Leggings"</option>
                                    <option value="boots">"Boots"</option>
                                    <option value="ring">"Ring"</option>
                                    <option value="bracelet">"Bracelet"</option>
                                    <option value="necklace">"Necklace"</option>
                                </select>
                            </div>

                            <div class="flex items-center gap-2">
                                <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Class"</span>
                                <select
                                    class="bg-surface border border-border-subtle rounded px-2 py-1 text-xs text-text-primary font-mono"
                                    prop:value=move || class_param.get()
                                    on:change=move |ev| {
                                        class_param.set(event_target_value(&ev));
                                        selected_recipe_id.set(None);
                                    }
                                >
                                    <option value="warrior">"Warrior"</option>
                                    <option value="archer">"Archer"</option>
                                    <option value="mage">"Mage"</option>
                                    <option value="assassin">"Assassin"</option>
                                    <option value="shaman">"Shaman"</option>
                                </select>
                            </div>

                            <div class="flex items-center gap-2">
                                <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Recipe"</span>
                                <select
                                    class="flex-1 bg-surface border border-border-subtle rounded px-2 py-1 text-xs text-text-primary font-mono"
                                    on:change=move |ev| {
                                        if let Ok(id) = event_target_value(&ev).parse::<u16>() {
                                            selected_recipe_id.set(Some(id));
                                        }
                                    }
                                >
                                    {move || {
                                        let ids = filtered_recipe_ids(&recipes.get(), &slot_param.get(), &class_param.get());
                                        ids.into_iter().map(|id| {
                                            let selected = selected_recipe_id.get() == Some(id);
                                            let label = recipes
                                                .get()
                                                .get(&id)
                                                .map(|r| r.name.clone())
                                                .unwrap_or_else(|| id.to_string());
                                            view! { <option value=id.to_string() selected=selected>{label}</option> }
                                        }).collect::<Vec<_>>()
                                    }}
                                </select>
                            </div>

                            <div class="grid grid-cols-2 gap-2">
                                <label class="text-[0.6rem] text-text-dim">"Material Tier A"
                                    <input
                                        type="number"
                                        min="1"
                                        max="3"
                                        class="w-full mt-1 bg-surface border border-border-subtle rounded px-2 py-1 text-xs font-mono"
                                        prop:value=move || material_tier_1.get().to_string()
                                        on:change=move |ev| {
                                            if let Ok(v) = event_target_value(&ev).parse::<u8>() {
                                                material_tier_1.set(v.clamp(1, 3));
                                            }
                                        }
                                    />
                                </label>
                                <label class="text-[0.6rem] text-text-dim">"Material Tier B"
                                    <input
                                        type="number"
                                        min="1"
                                        max="3"
                                        class="w-full mt-1 bg-surface border border-border-subtle rounded px-2 py-1 text-xs font-mono"
                                        prop:value=move || material_tier_2.get().to_string()
                                        on:change=move |ev| {
                                            if let Ok(v) = event_target_value(&ev).parse::<u8>() {
                                                material_tier_2.set(v.clamp(1, 3));
                                            }
                                        }
                                    />
                                </label>
                            </div>

                            <div class="flex items-center gap-2">
                                <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Atk Speed"</span>
                                <select
                                    class="bg-surface border border-border-subtle rounded px-2 py-1 text-xs text-text-primary font-mono"
                                    prop:value=move || attack_speed_index.get().to_string()
                                    on:change=move |ev| {
                                        if let Ok(v) = event_target_value(&ev).parse::<u8>() {
                                            attack_speed_index.set(v.min(2));
                                        }
                                    }
                                >
                                    <option value="0">"Slow"</option>
                                    <option value="1">"Normal"</option>
                                    <option value="2">"Fast"</option>
                                </select>
                            </div>

                            <datalist id="crafter-ing-suggestions">
                                {move || ingredients.get().values().map(|ing| {
                                    let name = ing.display_name.clone();
                                    view! { <option value=name /> }
                                }).collect::<Vec<_>>()}
                            </datalist>

                            <div class="grid grid-cols-2 gap-2">
                                {(0..6).map(|i| {
                                    let sig = ingredient_inputs[i];
                                    view! {
                                        <input
                                            type="text"
                                            list="crafter-ing-suggestions"
                                            placeholder=format!("Ingredient {}", i + 1)
                                            class="bg-surface border border-border-subtle rounded px-2 py-1 text-xs text-text-primary placeholder:text-text-dim focus-ring"
                                            prop:value=move || sig.get()
                                            on:input=move |ev| sig.set(event_target_value(&ev))
                                        />
                                    }
                                }).collect::<Vec<_>>()}
                            </div>

                            <div class="pt-2 border-t border-border-subtle/40 space-y-2">
                                <div class="flex items-center gap-2">
                                    <input
                                        type="text"
                                        placeholder="Import CR- hash"
                                        class="flex-1 bg-surface border border-border-subtle rounded px-2 py-1 text-xs text-text-primary placeholder:text-text-dim focus-ring font-mono"
                                        prop:value=move || import_text.get()
                                        on:input=move |ev| import_text.set(event_target_value(&ev))
                                    />
                                    <button
                                        class="text-[0.55rem] font-display tracking-widest uppercase px-2 py-1 rounded border border-border-subtle text-text-dim hover:text-gold hover:border-gold/30 transition-colors"
                                        on:click=on_import_hash
                                    >
                                        "Import"
                                    </button>
                                </div>
                            </div>
                        </div>

                        <div class="space-y-4 bg-deep rounded-lg border border-border-subtle p-4">
                            <div class="flex items-center justify-between">
                                <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Preview"</span>
                                <a
                                    href=move || {
                                        let slot = slot_param.get();
                                        let class_name = class_param.get();
                                        let hash = cr_hash.get().unwrap_or_default();
                                        format!(
                                            "/builder?slot={slot}&class={class_name}&crafted={}",
                                            js_sys::encode_uri_component(&hash)
                                        )
                                    }
                                    class="text-[0.55rem] font-display tracking-widest uppercase px-3 py-1.5 rounded border border-gold/30 text-gold hover:text-gold-light hover:border-gold/60 transition-colors"
                                >
                                    "Equip In Builder"
                                </a>
                            </div>

                            <div class="bg-surface rounded border border-border-subtle p-3 space-y-2">
                                <div class="text-[0.65rem] text-text-dim">"CR Hash"</div>
                                <div class="text-[0.7rem] font-mono text-text-primary break-all">{move || cr_hash.get().unwrap_or_default()}</div>
                            </div>

                            <div class="bg-surface rounded border border-border-subtle p-3 space-y-1">
                                {move || match preview_item() {
                                    Some(item) => view! {
                                        <div class="font-display text-sm text-gold tracking-wide">{item.internal_name.clone()}</div>
                                        <div class="text-xs text-text-dim capitalize">{item.sub_type.clone().unwrap_or_default()}</div>
                                        <div class="text-xs text-text-secondary font-mono">{format!("Lv. {}", item.level)}</div>
                                        <div class="text-xs text-text-secondary font-mono">{format!("Powder Slots: {}", item.powder_slots)}</div>
                                        <div class="text-xs text-text-secondary font-mono">{format!("HP: {}", item.base_health)}</div>
                                        <div class="text-xs text-text-secondary font-mono">{format!("Neutral: {}-{}", item.base_damages[0].0, item.base_damages[0].1)}</div>
                                    }.into_any(),
                                    None => view! {
                                        <div class="text-xs text-text-dim">"No preview available for the current configuration."</div>
                                    }.into_any(),
                                }}
                            </div>
                        </div>
                    </div>
                </Show>
            </div>
        </div>
    }
}

fn query_param(name: &str) -> Option<String> {
    let window = web_sys::window()?;
    let search = window.location().search().ok()?;
    let params = web_sys::UrlSearchParams::new_with_str(&search).ok()?;
    params.get(name)
}

fn filtered_recipe_ids(
    recipes: &HashMap<u16, WynnCraftingRecipe>,
    slot: &str,
    class_name: &str,
) -> Vec<u16> {
    let allowed: Vec<&str> = match slot {
        "helmet" => vec!["HELMET"],
        "chestplate" => vec!["CHESTPLATE"],
        "leggings" => vec!["LEGGINGS"],
        "boots" => vec!["BOOTS"],
        "ring" => vec!["RING"],
        "bracelet" => vec!["BRACELET"],
        "necklace" => vec!["NECKLACE"],
        _ => match class_name.to_ascii_lowercase().as_str() {
            "warrior" => vec!["SPEAR"],
            "mage" => vec!["WAND"],
            "assassin" => vec!["DAGGER"],
            "shaman" => vec!["RELIK"],
            _ => vec!["BOW"],
        },
    };

    let mut ids = recipes
        .values()
        .filter(|r| allowed.contains(&r.recipe_type.as_str()))
        .map(|r| r.id)
        .collect::<Vec<_>>();

    ids.sort_unstable();
    ids
}
