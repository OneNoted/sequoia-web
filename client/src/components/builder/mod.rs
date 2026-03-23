pub mod ability_tree_panel;
pub mod aspect_panel;
pub mod buffs_panel;
pub mod build_sharing;
pub mod cost_requirements;
pub mod damage_display;
pub mod equipment_panel;
pub mod item_picker;
pub mod powder_panel;
pub mod set_bonuses;
pub mod skill_panel;
pub mod slot;
pub mod stats_display;
pub mod tome_panel;

use std::collections::{HashMap, HashSet};

use gloo_timers::future::TimeoutFuture;
use leptos::prelude::*;

use sequoia_home_shared::builder::build::BuildDefinition;
use sequoia_home_shared::builder::calc::calculate_build;
use sequoia_home_shared::builder::crafting::{decode_crafted_hash, reconstruct_crafted_item};
use sequoia_home_shared::builder::item::{BuilderItem, parse_builder_item};
use sequoia_home_shared::builder::stats::BuildStats;
use sequoia_home_shared::builder::types::{
    AspectEntry, BUILDER_TOME_SLOT_COUNT, BuffToggles, EquipmentEntry, EquipmentSlot, Powder,
    WynnClass,
};
use sequoia_home_shared::items::{
    WynnAbilityTreeNode, WynnBuilderAspect, WynnBuilderTome, WynnCraftingIngredient,
    WynnCraftingRecipe, WynnItemSet, WynnMajorId,
};

use crate::api::builder::{
    fetch_all_items, fetch_builder_aspects, fetch_builder_atree, fetch_builder_majids,
    fetch_builder_sets, fetch_builder_tomes, fetch_crafting_ingredients, fetch_crafting_recipes,
    fetch_wynnbuilder_ids,
};

use self::buffs_panel::BuffsPanel;
use self::build_sharing::BuildSharing;
use self::cost_requirements::CostRequirementsPanel;
use self::damage_display::DamageDisplay;
use self::equipment_panel::EquipmentPanel;
use self::powder_panel::PowderPanel;
use self::set_bonuses::SetBonusesPanel;
use self::skill_panel::SkillPanel;
use self::stats_display::StatsDisplay;
use self::{
    ability_tree_panel::AbilityTreePanel, aspect_panel::AspectPanel, tome_panel::TomePanel,
};

/// Reactive build state provided via context.
#[derive(Clone, Copy)]
pub struct BuildState {
    pub level: RwSignal<u8>,
    pub class: RwSignal<WynnClass>,
    pub equipment: [RwSignal<EquipmentEntry>; 9],
    pub powders: [RwSignal<Vec<Powder>>; 9],
    pub skill_points: [RwSignal<i32>; 5],
    pub guild_tome_skill_points: [RwSignal<i32>; 5],
    pub tomes: [RwSignal<Option<String>>; BUILDER_TOME_SLOT_COUNT],
    pub aspects: [RwSignal<Option<AspectEntry>>; 5],
    pub ability_tree_text: RwSignal<String>,
    pub radiance: RwSignal<bool>,
    pub divine_honor: RwSignal<bool>,
    pub war_scream: RwSignal<bool>,
    pub emboldening_cry: RwSignal<bool>,
    pub vengeful_spirit: RwSignal<bool>,
    pub fortitude: RwSignal<bool>,
    pub eldritch_call: RwSignal<bool>,
    pub item_db: RwSignal<HashMap<String, BuilderItem>>,
    pub item_list: RwSignal<Vec<BuilderItem>>,
    pub crafting_recipes: RwSignal<HashMap<u16, WynnCraftingRecipe>>,
    pub crafting_ingredients: RwSignal<HashMap<u16, WynnCraftingIngredient>>,
    pub builder_tomes: RwSignal<Vec<WynnBuilderTome>>,
    pub builder_aspects: RwSignal<Vec<WynnBuilderAspect>>,
    pub atree_nodes: RwSignal<Vec<WynnAbilityTreeNode>>,
    pub builder_sets: RwSignal<Vec<WynnItemSet>>,
    pub builder_majids: RwSignal<Vec<WynnMajorId>>,
    pub wb_id_to_name: RwSignal<HashMap<u16, String>>,
    pub wb_name_to_id: RwSignal<HashMap<String, u16>>,
    pub loading: RwSignal<bool>,
}

#[component]
pub fn BuilderPage() -> impl IntoView {
    let state = BuildState {
        level: RwSignal::new(106),
        class: RwSignal::new(WynnClass::Archer),
        equipment: std::array::from_fn(|_| RwSignal::new(EquipmentEntry::Empty)),
        powders: std::array::from_fn(|_| RwSignal::new(Vec::new())),
        skill_points: std::array::from_fn(|_| RwSignal::new(0)),
        guild_tome_skill_points: std::array::from_fn(|_| RwSignal::new(0)),
        tomes: std::array::from_fn(|_| RwSignal::new(None)),
        aspects: std::array::from_fn(|_| RwSignal::new(None)),
        ability_tree_text: RwSignal::new(String::new()),
        radiance: RwSignal::new(false),
        divine_honor: RwSignal::new(false),
        war_scream: RwSignal::new(false),
        emboldening_cry: RwSignal::new(false),
        vengeful_spirit: RwSignal::new(false),
        fortitude: RwSignal::new(false),
        eldritch_call: RwSignal::new(false),
        item_db: RwSignal::new(HashMap::new()),
        item_list: RwSignal::new(Vec::new()),
        crafting_recipes: RwSignal::new(HashMap::new()),
        crafting_ingredients: RwSignal::new(HashMap::new()),
        builder_tomes: RwSignal::new(Vec::new()),
        builder_aspects: RwSignal::new(Vec::new()),
        atree_nodes: RwSignal::new(Vec::new()),
        builder_sets: RwSignal::new(Vec::new()),
        builder_majids: RwSignal::new(Vec::new()),
        wb_id_to_name: RwSignal::new(HashMap::new()),
        wb_name_to_id: RwSignal::new(HashMap::new()),
        loading: RwSignal::new(true),
    };

    provide_context(state.clone());

    // Load item database and WynnBuilder ID mappings
    {
        let state = state.clone();
        leptos::task::spawn_local(async move {
            let items_result = fetch_all_items().await;
            let recipes_result = fetch_crafting_recipes().await;
            let ingredients_result = fetch_crafting_ingredients().await;
            let tomes_result = fetch_builder_tomes().await;
            let builder_aspects_result = fetch_builder_aspects().await;
            let atree_result = fetch_builder_atree().await;
            let sets_result = fetch_builder_sets().await;
            let majids_result = fetch_builder_majids().await;
            let wb_result = fetch_wynnbuilder_ids().await;

            match items_result {
                Ok(summaries) => {
                    let items: Vec<BuilderItem> =
                        summaries.iter().map(parse_builder_item).collect();
                    let mut db = HashMap::with_capacity(items.len());
                    for item in &items {
                        db.insert(item.internal_name.clone(), item.clone());
                    }
                    state.item_db.set(db);
                    state.item_list.set(items);
                }
                Err(e) => {
                    web_sys::console::error_1(&format!("Failed to load item database: {e}").into());
                }
            }
            match recipes_result {
                Ok(recipes) => {
                    let mut map = HashMap::with_capacity(recipes.len());
                    for r in recipes {
                        map.insert(r.id, r);
                    }
                    state.crafting_recipes.set(map);
                }
                Err(e) => {
                    web_sys::console::error_1(
                        &format!("Failed to load crafting recipes: {e}").into(),
                    );
                }
            }
            match ingredients_result {
                Ok(ingredients) => {
                    let mut map = HashMap::with_capacity(ingredients.len());
                    for ing in ingredients {
                        map.insert(ing.id, ing);
                    }
                    state.crafting_ingredients.set(map);
                }
                Err(e) => {
                    web_sys::console::error_1(
                        &format!("Failed to load crafting ingredients: {e}").into(),
                    );
                }
            }

            match tomes_result {
                Ok(tomes) => state.builder_tomes.set(tomes),
                Err(e) => {
                    web_sys::console::error_1(&format!("Failed to load builder tomes: {e}").into());
                }
            }
            match builder_aspects_result {
                Ok(aspects) => state.builder_aspects.set(aspects),
                Err(e) => {
                    web_sys::console::error_1(
                        &format!("Failed to load builder aspects: {e}").into(),
                    );
                }
            }
            match atree_result {
                Ok(nodes) => state.atree_nodes.set(nodes),
                Err(e) => {
                    web_sys::console::error_1(
                        &format!("Failed to load ability tree data: {e}").into(),
                    );
                }
            }
            match sets_result {
                Ok(sets) => state.builder_sets.set(sets),
                Err(e) => {
                    web_sys::console::error_1(&format!("Failed to load set data: {e}").into());
                }
            }
            match majids_result {
                Ok(majids) => state.builder_majids.set(majids),
                Err(e) => {
                    web_sys::console::error_1(&format!("Failed to load major-id data: {e}").into());
                }
            }

            match wb_result {
                Ok((id_to_name, name_to_id)) => {
                    state.wb_id_to_name.set(id_to_name);
                    state.wb_name_to_id.set(name_to_id);
                }
                Err(e) => {
                    web_sys::console::error_1(
                        &format!("Failed to load WynnBuilder IDs: {e}").into(),
                    );
                }
            }

            state.loading.set(false);
        });
    }

    // Keep item_db in sync with crafted entries by reconstructing runtime BuilderItems.
    {
        let state = state.clone();
        Effect::new(move |_| {
            let base_items = state.item_list.get();
            let recipes = state.crafting_recipes.get();
            let ingredients = state.crafting_ingredients.get();
            let equip_entries: [EquipmentEntry; 9] =
                std::array::from_fn(|i| state.equipment[i].get());

            let mut db = HashMap::with_capacity(base_items.len() + 16);
            for item in base_items {
                db.insert(item.internal_name.clone(), item);
            }

            for entry in equip_entries {
                if let EquipmentEntry::Crafted {
                    source,
                    display_name,
                } = entry
                {
                    if let Some(item) = reconstruct_crafted_item(
                        &source,
                        &recipes,
                        &ingredients,
                        display_name.as_deref(),
                    ) {
                        db.insert(item.internal_name.clone(), item);
                    }
                }
            }

            state.item_db.set(db);
        });
    }

    // If imported builds include crafted entries but datasets are still missing,
    // retry core dataset fetches a few times to ride out backend sync startup races.
    {
        let state = state.clone();
        let retry_attempts = RwSignal::new(0u8);
        Effect::new(move |_| {
            if state.loading.get() {
                return;
            }

            let has_crafted_entries = state
                .equipment
                .iter()
                .any(|slot| matches!(slot.get(), EquipmentEntry::Crafted { .. }));
            if !has_crafted_entries {
                return;
            }

            let recipes = state.crafting_recipes.get();
            let ingredients = state.crafting_ingredients.get();

            let crafted_sources: Vec<_> = state
                .equipment
                .iter()
                .filter_map(|slot| match slot.get() {
                    EquipmentEntry::Crafted { source, .. } => Some(source),
                    _ => None,
                })
                .collect();

            let missing_recipe_ids: HashSet<u16> = crafted_sources
                .iter()
                .filter_map(|src| (!recipes.contains_key(&src.recipe_id)).then_some(src.recipe_id))
                .collect();
            let missing_ingredient_ids: HashSet<u16> = crafted_sources
                .iter()
                .flat_map(|src| src.ingredient_ids.iter().copied())
                .filter(|id| *id != 4000 && !ingredients.contains_key(id))
                .collect();

            let missing_core_data = recipes.is_empty()
                || ingredients.is_empty()
                || state.wb_id_to_name.get().is_empty()
                || !missing_recipe_ids.is_empty()
                || !missing_ingredient_ids.is_empty();
            if !missing_core_data {
                return;
            }

            let attempts = retry_attempts.get();
            if attempts >= 6 {
                return;
            }
            retry_attempts.set(attempts + 1);

            let state = state.clone();
            let should_refetch_recipes = recipes.is_empty() || !missing_recipe_ids.is_empty();
            let should_refetch_ingredients =
                ingredients.is_empty() || !missing_ingredient_ids.is_empty();
            leptos::task::spawn_local(async move {
                TimeoutFuture::new(1_500).await;

                if should_refetch_recipes {
                    if let Ok(recipes) = fetch_crafting_recipes().await {
                        if !recipes.is_empty() {
                            let mut map = HashMap::with_capacity(recipes.len());
                            for recipe in recipes {
                                map.insert(recipe.id, recipe);
                            }
                            state.crafting_recipes.set(map);
                        }
                    }
                }

                if should_refetch_ingredients {
                    if let Ok(ingredients) = fetch_crafting_ingredients().await {
                        if !ingredients.is_empty() {
                            let mut map = HashMap::with_capacity(ingredients.len());
                            for ingredient in ingredients {
                                map.insert(ingredient.id, ingredient);
                            }
                            state.crafting_ingredients.set(map);
                        }
                    }
                }

                if state.wb_id_to_name.get().is_empty() {
                    if let Ok((id_to_name, name_to_id)) = fetch_wynnbuilder_ids().await {
                        if !id_to_name.is_empty() {
                            state.wb_id_to_name.set(id_to_name);
                            state.wb_name_to_id.set(name_to_id);
                        }
                    }
                }
            });
        });
    }

    // Import crafted-item query params from Crafter links once data is available.
    {
        let state = state.clone();
        let query_applied = RwSignal::new(false);
        Effect::new(move |_| {
            if query_applied.get() || state.loading.get() {
                return;
            }
            query_applied.set(true);

            let Some(window) = web_sys::window() else {
                return;
            };
            let Ok(search) = window.location().search() else {
                return;
            };
            let Ok(params) = web_sys::UrlSearchParams::new_with_str(&search) else {
                return;
            };

            if let Some(class_raw) = params.get("class") {
                if let Some(class) = parse_class_param(&class_raw) {
                    state.class.set(class);
                }
            }

            let Some(crafted_raw) = params.get("crafted") else {
                return;
            };
            let Some(source) = decode_crafted_hash(crafted_raw.trim()) else {
                return;
            };

            let slot_idx = params
                .get("slot")
                .as_deref()
                .and_then(slot_param_to_index)
                .unwrap_or(EquipmentSlot::Weapon.index());

            state.equipment[slot_idx].set(EquipmentEntry::Crafted {
                source,
                display_name: None,
            });
        });
    }

    // Derived build stats (recalculates when any input changes)
    let build_stats: Memo<BuildStats> = Memo::new(move |_| {
        let def = collect_build_definition(&state);
        let buffs = collect_buff_toggles(&state);
        let db = state.item_db.get();
        calculate_build(&def, &db, buffs)
    });

    view! {
        <div class="pt-14 min-h-screen">
            // Atmospheric glow
            <div class="pointer-events-none fixed inset-0 z-0"
                style="background: radial-gradient(ellipse 60% 30% at 50% 0%, rgba(245,197,66,0.025) 0%, transparent 70%)"
            ></div>

            <div class="relative z-10 max-w-7xl mx-auto px-4 sm:px-6 py-8">
                // Header
                <div class="mb-6">
                    <div class="flex items-center gap-4 mb-1">
                        <div class="h-px flex-1 max-w-16 bg-gradient-to-r from-transparent to-gold/20"></div>
                        <h1 class="font-display text-xl sm:text-2xl text-gold-gradient tracking-widest">
                            "BUILD MAKER"
                        </h1>
                        <div class="h-px flex-1 max-w-16 bg-gradient-to-l from-transparent to-gold/20"></div>
                    </div>
                    <p class="text-center text-xs text-text-dim tracking-wide">
                        "Create and share Wynncraft builds"
                    </p>
                </div>

                // Top controls: class, level, share
                <div class="flex flex-wrap items-center gap-3 mb-6">
                    <ClassSelector />
                    <LevelInput />
                    <div class="flex-1"></div>
                    <BuildSharing stats=build_stats />
                </div>

                // Loading state
                <Show when=move || state.loading.get()>
                    <div class="flex items-center justify-center py-16 animate-fade-in">
                        <div class="text-text-dim text-sm flex items-center gap-2">
                            <span class="animate-spin inline-block w-4 h-4 border-2 border-gold/30 border-t-gold rounded-full"></span>
                            "Loading item database..."
                        </div>
                    </div>
                </Show>

                // Main builder UI (shown after items load)
                <Show when=move || !state.loading.get()>
                    // Warnings
                    <Show when=move || !build_stats.get().warnings.is_empty()>
                        <div class="space-y-2 mb-4 animate-fade-in">
                            {move || build_stats.get().warnings.iter().map(|w| {
                                let w = w.clone();
                                view! {
                                    <div class="builder-warning">
                                        <span class="font-mono">"!"</span>
                                        <span>{w}</span>
                                    </div>
                                }
                            }).collect::<Vec<_>>()}
                        </div>
                    </Show>

                    <div class="builder-grid animate-fade-in">
                        // Left column: equipment, skills, powders
                        <div class="space-y-6">
                            <EquipmentPanel />
                            <SkillPanel stats=build_stats />
                            <PowderPanel />
                            <TomePanel />
                            <AspectPanel />
                            <BuffsPanel />
                            <AbilityTreePanel />
                            <CostRequirementsPanel />
                        </div>

                        // Right column: stats, damage
                        <div class="space-y-6">
                            <StatsDisplay stats=build_stats />
                            <DamageDisplay stats=build_stats />
                            <SetBonusesPanel stats=build_stats />
                        </div>
                    </div>
                </Show>
            </div>
        </div>
    }
}

fn collect_build_definition(state: &BuildState) -> BuildDefinition {
    BuildDefinition {
        level: state.level.get(),
        class: state.class.get(),
        equipment: std::array::from_fn(|i| state.equipment[i].get()),
        powders: std::array::from_fn(|i| state.powders[i].get()),
        skill_points: std::array::from_fn(|i| state.skill_points[i].get()),
        guild_tome_skill_points: std::array::from_fn(|i| state.guild_tome_skill_points[i].get()),
        ability_tree: parse_ability_tree(&state.ability_tree_text.get()),
        tomes: std::array::from_fn(|i| state.tomes[i].get()),
        aspects: std::array::from_fn(|i| state.aspects[i].get()),
    }
}

fn collect_buff_toggles(state: &BuildState) -> BuffToggles {
    BuffToggles {
        radiance: state.radiance.get(),
        divine_honor: state.divine_honor.get(),
        war_scream: state.war_scream.get(),
        emboldening_cry: state.emboldening_cry.get(),
        vengeful_spirit: state.vengeful_spirit.get(),
        fortitude: state.fortitude.get(),
        eldritch_call: state.eldritch_call.get(),
    }
}

fn parse_ability_tree(text: &str) -> Vec<u16> {
    text.split(',')
        .filter_map(|p| p.trim().parse::<u16>().ok())
        .collect()
}

fn slot_param_to_index(slot: &str) -> Option<usize> {
    match slot.to_ascii_lowercase().as_str() {
        "weapon" => Some(EquipmentSlot::Weapon.index()),
        "helmet" => Some(EquipmentSlot::Helmet.index()),
        "chestplate" => Some(EquipmentSlot::Chestplate.index()),
        "leggings" => Some(EquipmentSlot::Leggings.index()),
        "boots" => Some(EquipmentSlot::Boots.index()),
        "ring" | "ring1" => Some(EquipmentSlot::Ring1.index()),
        "ring2" => Some(EquipmentSlot::Ring2.index()),
        "bracelet" => Some(EquipmentSlot::Bracelet.index()),
        "necklace" => Some(EquipmentSlot::Necklace.index()),
        _ => None,
    }
}

fn parse_class_param(value: &str) -> Option<WynnClass> {
    match value.to_ascii_lowercase().as_str() {
        "warrior" => Some(WynnClass::Warrior),
        "assassin" => Some(WynnClass::Assassin),
        "mage" => Some(WynnClass::Mage),
        "archer" => Some(WynnClass::Archer),
        "shaman" => Some(WynnClass::Shaman),
        _ => None,
    }
}

#[component]
fn ClassSelector() -> impl IntoView {
    let state = expect_context::<BuildState>();

    view! {
        <div class="flex items-center gap-2">
            <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Class"</span>
            <select
                class="bg-surface border border-border-subtle rounded px-3 py-1.5 text-xs text-text-primary font-mono focus-ring cursor-pointer"
                on:change=move |ev| {
                    let val = event_target_value(&ev);
                    if let Some(class) = match val.as_str() {
                        "Warrior" => Some(WynnClass::Warrior),
                        "Archer" => Some(WynnClass::Archer),
                        "Mage" => Some(WynnClass::Mage),
                        "Assassin" => Some(WynnClass::Assassin),
                        "Shaman" => Some(WynnClass::Shaman),
                        _ => None,
                    } {
                        state.class.set(class);
                    }
                }
            >
                {WynnClass::ALL.iter().map(|c| {
                    let label = c.label();
                    let is_selected = move || state.class.get() == *c;
                    view! {
                        <option value=label selected=is_selected>{label}</option>
                    }
                }).collect::<Vec<_>>()}
            </select>
        </div>
    }
}

#[component]
fn LevelInput() -> impl IntoView {
    let state = expect_context::<BuildState>();

    view! {
        <div class="flex items-center gap-2">
            <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Level"</span>
            <input
                type="number"
                min="1"
                max="106"
                class="bg-surface border border-border-subtle rounded px-2 py-1.5 text-xs text-text-primary font-mono w-16 text-center focus-ring"
                prop:value=move || state.level.get().to_string()
                on:change=move |ev| {
                    let val: String = event_target_value(&ev);
                    if let Ok(n) = val.parse::<u8>() {
                        state.level.set(n.clamp(1, 106));
                    }
                }
            />
        </div>
    }
}
