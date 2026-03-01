use leptos::prelude::*;

use sequoia_home_shared::builder::stats::{BuildStats, DamageBreakdown, SpellDamage};

#[component]
pub fn DamageDisplay(stats: Memo<BuildStats>) -> impl IntoView {
    view! {
        <div class="space-y-4">
            // Melee damage
            <div>
                <div class="flex items-center gap-2 mb-2">
                    <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Melee Damage"</span>
                    <div class="h-px flex-1 bg-border-subtle/50"></div>
                    <span class="text-[0.55rem] font-mono text-text-dim">
                        {move || {
                            let dps = stats.get().melee_dps;
                            if dps > 0.0 {
                                format!("{} DPS", format_damage(dps))
                            } else {
                                String::new()
                            }
                        }}
                    </span>
                </div>

                <div class="bg-deep rounded-lg border border-border-subtle p-3">
                    {move || {
                        let s = stats.get();
                        let bd = &s.melee_damage;
                        if bd.total_max > 0.0 {
                            view! {
                                <DamageBreakdownView breakdown=bd.clone() />
                            }.into_any()
                        } else {
                            view! {
                                <div class="text-text-dim text-xs text-center py-2">
                                    "No weapon equipped"
                                </div>
                            }.into_any()
                        }
                    }}
                </div>
            </div>

            // Spell damage
            <div>
                <div class="flex items-center gap-2 mb-2">
                    <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Spell Damage"</span>
                    <div class="h-px flex-1 bg-border-subtle/50"></div>
                </div>

                <div class="space-y-2">
                    {move || {
                        let s = stats.get();
                        s.spells.iter().filter(|spell| !spell.name.is_empty()).map(|spell| {
                            let spell = spell.clone();
                            view! { <SpellCard spell=spell /> }
                        }).collect::<Vec<_>>()
                    }}
                </div>
            </div>

            // Powder specials
            <Show when=move || !stats.get().powder_specials.is_empty()>
                <div>
                    <div class="flex items-center gap-2 mb-2">
                        <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Powder Specials"</span>
                        <div class="h-px flex-1 bg-border-subtle/50"></div>
                    </div>

                    <div class="bg-deep rounded-lg border border-border-subtle p-3 space-y-1">
                        {move || stats.get().powder_specials.iter().map(|ps| {
                            let name = ps.name.clone();
                            let element = ps.element.clone();
                            let damage = ps.damage;
                            let duration = ps.duration;
                            view! {
                                <div class="flex items-center justify-between text-xs">
                                    <span class="text-text-secondary">{name} " (" {element} ")"</span>
                                    <span class="font-mono text-[0.7rem] text-text-primary">
                                        {if damage > 0.0 { format_damage(damage) } else { String::new() }}
                                        {if duration > 0.0 { format!(" {duration:.0}s") } else { String::new() }}
                                    </span>
                                </div>
                            }
                        }).collect::<Vec<_>>()}
                    </div>
                </div>
            </Show>
        </div>
    }
}

#[component]
fn SpellCard(spell: SpellDamage) -> impl IntoView {
    let has_damage = spell.total_damage_max > 0.0;

    view! {
        <div class="spell-card">
            <div class="flex items-center justify-between mb-1.5">
                <span class="font-display text-xs text-gold tracking-wider">{spell.name.clone()}</span>
                <div class="flex items-center gap-2">
                    <span class="text-[0.6rem] font-mono text-diamond">
                        {format!("{} mana", spell.cost)}
                    </span>
                    <Show when={let h = spell.hits; move || h > 1}>
                        <span class="text-[0.6rem] font-mono text-text-dim">
                            {format!("{}x", spell.hits)}
                        </span>
                    </Show>
                </div>
            </div>

            <Show when=move || has_damage>
                <DamageBreakdownView breakdown=spell.damage.clone() />
                <div class="flex items-center justify-between mt-1.5 pt-1.5 border-t border-border-subtle/30">
                    <span class="text-[0.55rem] text-text-dim">"Total"</span>
                    <span class="text-xs font-mono text-text-primary">
                        {format!("{} - {}", format_damage(spell.total_damage_min), format_damage(spell.total_damage_max))}
                    </span>
                </div>
            </Show>
        </div>
    }
}

#[component]
fn DamageBreakdownView(breakdown: DamageBreakdown) -> impl IntoView {
    let total_max = breakdown.total_max.max(1.0);

    let element_labels = ["Neutral", "Earth", "Thunder", "Water", "Fire", "Air"];
    let element_colors = [
        "#9a9590", "#55ff55", "#ffff55", "#55ffff", "#ff5555", "#e2e8f0",
    ];
    let bar_classes = [
        "damage-bar-neutral",
        "damage-bar-earth",
        "damage-bar-thunder",
        "damage-bar-water",
        "damage-bar-fire",
        "damage-bar-air",
    ];

    // Damage bar segments
    let segments: Vec<(String, f64)> = breakdown
        .damage
        .iter()
        .enumerate()
        .filter(|(_, (min, max))| *min != 0 || *max != 0)
        .map(|(i, (_, max))| {
            let pct = (*max as f64 / total_max * 100.0).max(2.0);
            (bar_classes[i].to_string(), pct)
        })
        .collect();

    // Per-element breakdown rows
    let rows: Vec<(String, String, String)> = breakdown
        .damage
        .iter()
        .enumerate()
        .filter(|(_, (min, max))| *min != 0 || *max != 0)
        .map(|(i, (min, max))| {
            (
                element_labels[i].to_string(),
                element_colors[i].to_string(),
                format!(
                    "{} - {}",
                    format_damage(*min as f64),
                    format_damage(*max as f64)
                ),
            )
        })
        .collect();

    view! {
        <div>
            // Stacked damage bar
            <div class="damage-bar mb-2">
                {segments.iter().map(|(class, pct)| {
                    let c = class.clone();
                    let p = *pct;
                    view! {
                        <div class=format!("damage-bar-segment {c}") style=format!("width: {p}%")></div>
                    }
                }).collect::<Vec<_>>()}
            </div>

            // Per-element rows
            <div class="space-y-0.5">
                {rows.iter().map(|(label, color, range)| {
                    let l = label.clone();
                    let c = color.clone();
                    let r = range.clone();
                    view! {
                        <div class="flex items-center justify-between text-xs">
                            <span class="flex items-center gap-1.5">
                                <span
                                    class="w-1.5 h-1.5 rounded-full flex-shrink-0"
                                    style=format!("background: {c}")
                                ></span>
                                <span class="text-text-secondary">{l}</span>
                            </span>
                            <span class="font-mono text-[0.7rem] text-text-primary">{r}</span>
                        </div>
                    }
                }).collect::<Vec<_>>()}
            </div>

            // Total range
            <div class="flex items-center justify-between mt-1 pt-1 border-t border-border-subtle/30">
                <span class="text-[0.55rem] text-text-dim">"Per Hit"</span>
                <span class="text-xs font-mono text-text-primary font-bold">
                    {format!("{} - {}", format_damage(breakdown.total_min), format_damage(breakdown.total_max))}
                </span>
            </div>
        </div>
    }
}

fn format_damage(n: f64) -> String {
    let n = n.round() as i64;
    if n.abs() >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n.abs() >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}
