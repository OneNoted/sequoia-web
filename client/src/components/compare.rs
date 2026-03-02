use std::collections::HashMap;

use leptos::prelude::*;

use sequoia_home_shared::builder::build::BuildDefinition;
use sequoia_home_shared::builder::calc::calculate_build;
use sequoia_home_shared::builder::crafting::reconstruct_crafted_item;
use sequoia_home_shared::builder::encode::decode_build;
use sequoia_home_shared::builder::item::{BuilderItem, parse_builder_item};
use sequoia_home_shared::builder::stats::BuildStats;
use sequoia_home_shared::builder::types::{BuffToggles, EquipmentEntry};
use sequoia_home_shared::items::{WynnCraftingIngredient, WynnCraftingRecipe};

use crate::api::builder::{
    fetch_all_items, fetch_crafting_ingredients, fetch_crafting_recipes, fetch_wynnbuilder_ids,
};

#[component]
pub fn ComparePage() -> impl IntoView {
    let loading = RwSignal::new(true);
    let error = RwSignal::new(None::<String>);

    let hash_a = RwSignal::new(query_param("a").unwrap_or_default());
    let hash_b = RwSignal::new(query_param("b").unwrap_or_default());

    let base_items = RwSignal::new(HashMap::<String, BuilderItem>::new());
    let recipes = RwSignal::new(HashMap::<u16, WynnCraftingRecipe>::new());
    let ingredients = RwSignal::new(HashMap::<u16, WynnCraftingIngredient>::new());
    let wb_id_to_name = RwSignal::new(HashMap::<u16, String>::new());

    let radiance = RwSignal::new(false);
    let divine_honor = RwSignal::new(false);
    let war_scream = RwSignal::new(false);
    let emboldening_cry = RwSignal::new(false);
    let vengeful_spirit = RwSignal::new(false);
    let fortitude = RwSignal::new(false);
    let eldritch_call = RwSignal::new(false);

    {
        leptos::task::spawn_local(async move {
            let items_result = fetch_all_items().await;
            let recipes_result = fetch_crafting_recipes().await;
            let ingredients_result = fetch_crafting_ingredients().await;
            let ids_result = fetch_wynnbuilder_ids().await;

            match items_result {
                Ok(items) => {
                    let mut map = HashMap::with_capacity(items.len());
                    for item in items {
                        let parsed = parse_builder_item(&item);
                        map.insert(parsed.internal_name.clone(), parsed);
                    }
                    base_items.set(map);
                }
                Err(e) => error.set(Some(format!("Failed to load items: {e}"))),
            }

            match recipes_result {
                Ok(raw) => {
                    let mut map = HashMap::with_capacity(raw.len());
                    for recipe in raw {
                        map.insert(recipe.id, recipe);
                    }
                    recipes.set(map);
                }
                Err(e) => error.set(Some(format!("Failed to load recipes: {e}"))),
            }

            match ingredients_result {
                Ok(raw) => {
                    let mut map = HashMap::with_capacity(raw.len());
                    for ingredient in raw {
                        map.insert(ingredient.id, ingredient);
                    }
                    ingredients.set(map);
                }
                Err(e) => error.set(Some(format!("Failed to load ingredients: {e}"))),
            }

            match ids_result {
                Ok((id_to_name, _)) => wb_id_to_name.set(id_to_name),
                Err(e) => error.set(Some(format!("Failed to load WB map: {e}"))),
            }

            loading.set(false);
        });
    }

    let buffs = move || BuffToggles {
        radiance: radiance.get(),
        divine_honor: divine_honor.get(),
        war_scream: war_scream.get(),
        emboldening_cry: emboldening_cry.get(),
        vengeful_spirit: vengeful_spirit.get(),
        fortitude: fortitude.get(),
        eldritch_call: eldritch_call.get(),
    };

    let def_a = Memo::new(move |_| parse_hash(&hash_a.get(), &wb_id_to_name.get()));
    let def_b = Memo::new(move |_| parse_hash(&hash_b.get(), &wb_id_to_name.get()));

    let stats_a = Memo::new(move |_| {
        let Some(def) = def_a.get() else {
            return None;
        };
        Some(calculate_for_compare(
            &def,
            &base_items.get(),
            &recipes.get(),
            &ingredients.get(),
            buffs(),
        ))
    });

    let stats_b = Memo::new(move |_| {
        let Some(def) = def_b.get() else {
            return None;
        };
        Some(calculate_for_compare(
            &def,
            &base_items.get(),
            &recipes.get(),
            &ingredients.get(),
            buffs(),
        ))
    });

    let sync_query = move |_| {
        if let Some(window) = web_sys::window() {
            let a = js_sys::encode_uri_component(&hash_a.get());
            let b = js_sys::encode_uri_component(&hash_b.get());
            let _ = window.location().set_search(&format!("?a={a}&b={b}"));
        }
    };

    view! {
        <div class="pt-14 min-h-screen">
            <div class="relative z-10 max-w-7xl mx-auto px-4 sm:px-6 py-8 space-y-6">
                <div>
                    <h1 class="font-display text-xl sm:text-2xl text-gold-gradient tracking-widest">"COMPARE"</h1>
                    <p class="text-xs text-text-dim tracking-wide">"Compare two build hashes using the shared calc engine."</p>
                </div>

                <Show when=move || loading.get()>
                    <div class="text-text-dim text-sm">"Loading builder datasets..."</div>
                </Show>

                <Show when=move || error.get().is_some()>
                    <div class="builder-warning">{move || error.get().unwrap_or_default()}</div>
                </Show>

                <Show when=move || !loading.get()>
                    <div class="grid lg:grid-cols-2 gap-4">
                        <HashInput label="Build A" signal=hash_a />
                        <HashInput label="Build B" signal=hash_b />
                    </div>

                    <div class="flex flex-wrap gap-2 items-center">
                        <button
                            class="text-[0.55rem] font-display tracking-widest uppercase px-3 py-1.5 rounded border border-border-subtle text-text-dim hover:text-gold hover:border-gold/30 transition-colors"
                            on:click=sync_query
                        >
                            "Update URL"
                        </button>
                        <a
                            href=move || format!("/builder#{}", hash_a.get())
                            class="text-[0.55rem] font-display tracking-widest uppercase px-3 py-1.5 rounded border border-border-subtle text-text-dim hover:text-gold hover:border-gold/30 transition-colors"
                        >
                            "Load A in Builder"
                        </a>
                        <a
                            href=move || format!("/builder#{}", hash_b.get())
                            class="text-[0.55rem] font-display tracking-widest uppercase px-3 py-1.5 rounded border border-border-subtle text-text-dim hover:text-gold hover:border-gold/30 transition-colors"
                        >
                            "Load B in Builder"
                        </a>
                    </div>

                    <BuffRow
                        radiance=radiance
                        divine_honor=divine_honor
                        war_scream=war_scream
                        emboldening_cry=emboldening_cry
                        vengeful_spirit=vengeful_spirit
                        fortitude=fortitude
                        eldritch_call=eldritch_call
                    />

                    <div class="grid lg:grid-cols-3 gap-4">
                        <StatsCard title="A" stats=stats_a />
                        <StatsCard title="B" stats=stats_b />
                        <DiffCard a=stats_a b=stats_b />
                    </div>
                </Show>
            </div>
        </div>
    }
}

#[component]
fn HashInput(label: &'static str, signal: RwSignal<String>) -> impl IntoView {
    view! {
        <div class="bg-deep rounded-lg border border-border-subtle p-3 space-y-2">
            <div class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">{label}</div>
            <textarea
                rows="3"
                class="w-full bg-surface border border-border-subtle rounded px-2 py-2 text-[0.65rem] text-text-primary placeholder:text-text-dim focus-ring font-mono resize-y"
                placeholder="Paste WynnBuilder URL/hash"
                prop:value=move || signal.get()
                on:input=move |ev| signal.set(event_target_value(&ev))
            ></textarea>
        </div>
    }
}

#[component]
fn BuffRow(
    radiance: RwSignal<bool>,
    divine_honor: RwSignal<bool>,
    war_scream: RwSignal<bool>,
    emboldening_cry: RwSignal<bool>,
    vengeful_spirit: RwSignal<bool>,
    fortitude: RwSignal<bool>,
    eldritch_call: RwSignal<bool>,
) -> impl IntoView {
    view! {
        <div class="bg-deep rounded-lg border border-border-subtle p-3">
            <div class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase mb-2">"Buffs"</div>
            <div class="grid md:grid-cols-4 lg:grid-cols-7 gap-2">
                <Toggle label="Radiance" signal=radiance />
                <Toggle label="Divine Honor" signal=divine_honor />
                <Toggle label="War Scream" signal=war_scream />
                <Toggle label="Emboldening Cry" signal=emboldening_cry />
                <Toggle label="Vengeful Spirit" signal=vengeful_spirit />
                <Toggle label="Fortitude" signal=fortitude />
                <Toggle label="Eldritch Call" signal=eldritch_call />
            </div>
        </div>
    }
}

#[component]
fn Toggle(label: &'static str, signal: RwSignal<bool>) -> impl IntoView {
    view! {
        <button
            class=move || {
                if signal.get() {
                    "text-[0.55rem] font-display tracking-widest uppercase px-2 py-1.5 rounded border transition-colors border-gold/40 text-gold bg-gold/10"
                } else {
                    "text-[0.55rem] font-display tracking-widest uppercase px-2 py-1.5 rounded border transition-colors border-border-subtle text-text-dim"
                }
            }
            on:click=move |_| signal.update(|v| *v = !*v)
        >
            {label}
        </button>
    }
}

#[component]
fn StatsCard(title: &'static str, stats: Memo<Option<BuildStats>>) -> impl IntoView {
    view! {
        <div class="bg-deep rounded-lg border border-border-subtle p-3 space-y-1.5">
            <div class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">{title}</div>
            {move || {
                let Some(stats) = stats.get() else {
                    return view! { <div class="text-xs text-text-dim">"Invalid or missing hash"</div> }.into_any();
                };
                view! {
                    <MetricRow label="HP" value=format_number(stats.hp as f64) />
                    <MetricRow label="EHP" value=format_number(stats.ehp) />
                    <MetricRow label="Melee DPS" value=format_number(stats.melee_dps) />
                    <MetricRow label="Spell 1 DPS" value=format_number(stats.spells[0].dps) />
                    <MetricRow label="Spell 2 DPS" value=format_number(stats.spells[1].dps) />
                    <MetricRow label="Spell 3 DPS" value=format_number(stats.spells[2].dps) />
                    <MetricRow label="Spell 4 DPS" value=format_number(stats.spells[3].dps) />
                    <MetricRow label="Walk Speed" value=format!("{}%", stats.walk_speed) />
                    <MetricRow label="Mana Regen" value=stats.mana_regen.to_string() />
                }
                    .into_any()
            }}
        </div>
    }
}

#[component]
fn DiffCard(a: Memo<Option<BuildStats>>, b: Memo<Option<BuildStats>>) -> impl IntoView {
    view! {
        <div class="bg-deep rounded-lg border border-border-subtle p-3 space-y-1.5">
            <div class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Delta (B - A)"</div>
            {move || {
                let Some(a_stats) = a.get() else {
                    return view! { <div class="text-xs text-text-dim">"Enter Build A"</div> }.into_any();
                };
                let Some(b_stats) = b.get() else {
                    return view! { <div class="text-xs text-text-dim">"Enter Build B"</div> }.into_any();
                };

                view! {
                    <DeltaRow label="HP" delta=(b_stats.hp - a_stats.hp) as f64 />
                    <DeltaRow label="EHP" delta=b_stats.ehp - a_stats.ehp />
                    <DeltaRow label="Melee DPS" delta=b_stats.melee_dps - a_stats.melee_dps />
                    <DeltaRow label="Spell 1 DPS" delta=b_stats.spells[0].dps - a_stats.spells[0].dps />
                    <DeltaRow label="Spell 2 DPS" delta=b_stats.spells[1].dps - a_stats.spells[1].dps />
                    <DeltaRow label="Spell 3 DPS" delta=b_stats.spells[2].dps - a_stats.spells[2].dps />
                    <DeltaRow label="Spell 4 DPS" delta=b_stats.spells[3].dps - a_stats.spells[3].dps />
                    <DeltaRow label="Walk Speed" delta=(b_stats.walk_speed - a_stats.walk_speed) as f64 />
                    <DeltaRow label="Mana Regen" delta=(b_stats.mana_regen - a_stats.mana_regen) as f64 />
                }
                    .into_any()
            }}
        </div>
    }
}

#[component]
fn MetricRow(label: &'static str, value: String) -> impl IntoView {
    view! {
        <div class="stat-row">
            <span class="stat-row-label">{label}</span>
            <span class="stat-row-value">{value}</span>
        </div>
    }
}

#[component]
fn DeltaRow(label: &'static str, delta: f64) -> impl IntoView {
    let text = if delta >= 0.0 {
        format!("+{}", format_number(delta))
    } else {
        format_number(delta)
    };
    let class = if delta > 0.0 {
        "stat-row-value stat-row-positive"
    } else if delta < 0.0 {
        "stat-row-value stat-row-negative"
    } else {
        "stat-row-value"
    };

    view! {
        <div class="stat-row">
            <span class="stat-row-label">{label}</span>
            <span class=class>{text}</span>
        </div>
    }
}

fn parse_hash(raw: &str, wb_id_to_name: &HashMap<u16, String>) -> Option<BuildDefinition> {
    let hash = extract_hash(raw);
    if hash.is_empty() {
        return None;
    }
    decode_build(&hash, wb_id_to_name)
}

fn extract_hash(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    if let Ok(url) = web_sys::Url::new(trimmed) {
        let hash = url.hash();
        if !hash.is_empty() {
            return hash.trim_start_matches('#').to_string();
        }
        let params = url.search_params();
        if let Some(value) = params.get("hash") {
            return value;
        }
        if let Some(value) = params.get("a") {
            return value;
        }
    }

    if let Some(idx) = trimmed.rfind('#') {
        return trimmed[idx + 1..].to_string();
    }

    trimmed.to_string()
}

fn calculate_for_compare(
    def: &BuildDefinition,
    base_items: &HashMap<String, BuilderItem>,
    recipes: &HashMap<u16, WynnCraftingRecipe>,
    ingredients: &HashMap<u16, WynnCraftingIngredient>,
    buffs: BuffToggles,
) -> BuildStats {
    let mut item_db = base_items.clone();

    for entry in &def.equipment {
        if let EquipmentEntry::Crafted {
            source,
            display_name,
        } = entry
        {
            if let Some(item) =
                reconstruct_crafted_item(source, recipes, ingredients, display_name.as_deref())
            {
                item_db.insert(item.internal_name.clone(), item);
            }
        }
    }

    calculate_build(def, &item_db, buffs)
}

fn query_param(name: &str) -> Option<String> {
    let window = web_sys::window()?;
    let search = window.location().search().ok()?;
    let params = web_sys::UrlSearchParams::new_with_str(&search).ok()?;
    params.get(name)
}

fn format_number(value: f64) -> String {
    if value.abs() >= 1_000_000.0 {
        format!("{:.2}M", value / 1_000_000.0)
    } else if value.abs() >= 1_000.0 {
        format!("{:.1}k", value / 1_000.0)
    } else {
        format!("{:.0}", value)
    }
}
