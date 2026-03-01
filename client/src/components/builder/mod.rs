pub mod ability_tree_panel;
pub mod aspect_panel;
pub mod build_sharing;
pub mod damage_display;
pub mod equipment_panel;
pub mod item_picker;
pub mod powder_panel;
pub mod skill_panel;
pub mod slot;
pub mod stats_display;
pub mod tome_panel;

use std::collections::HashMap;

use leptos::prelude::*;

use sequoia_home_shared::builder::build::BuildDefinition;
use sequoia_home_shared::builder::calc::calculate_build;
use sequoia_home_shared::builder::item::{BuilderItem, parse_builder_item};
use sequoia_home_shared::builder::stats::BuildStats;
use sequoia_home_shared::builder::types::{AspectEntry, EquipmentEntry, Powder, WynnClass};

use crate::api::builder::{fetch_all_items, fetch_wynnbuilder_ids};

use self::build_sharing::BuildSharing;
use self::damage_display::DamageDisplay;
use self::equipment_panel::EquipmentPanel;
use self::powder_panel::PowderPanel;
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
    pub tomes: [RwSignal<Option<String>>; 7],
    pub aspects: [RwSignal<Option<AspectEntry>>; 5],
    pub ability_tree_text: RwSignal<String>,
    pub item_db: RwSignal<HashMap<String, BuilderItem>>,
    pub item_list: RwSignal<Vec<BuilderItem>>,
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
        tomes: std::array::from_fn(|_| RwSignal::new(None)),
        aspects: std::array::from_fn(|_| RwSignal::new(None)),
        ability_tree_text: RwSignal::new(String::new()),
        item_db: RwSignal::new(HashMap::new()),
        item_list: RwSignal::new(Vec::new()),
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

    // Derived build stats (recalculates when any input changes)
    let build_stats: Memo<BuildStats> = Memo::new(move |_| {
        let def = collect_build_definition(&state);
        let db = state.item_db.get();
        calculate_build(&def, &db)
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
                            <AbilityTreePanel />
                        </div>

                        // Right column: stats, damage
                        <div class="space-y-6">
                            <StatsDisplay stats=build_stats />
                            <DamageDisplay stats=build_stats />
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
        ability_tree: parse_ability_tree(&state.ability_tree_text.get()),
        tomes: std::array::from_fn(|i| state.tomes[i].get()),
        aspects: std::array::from_fn(|i| state.aspects[i].get()),
    }
}

fn parse_ability_tree(text: &str) -> Vec<u16> {
    text.split(',')
        .filter_map(|p| p.trim().parse::<u16>().ok())
        .collect()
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
