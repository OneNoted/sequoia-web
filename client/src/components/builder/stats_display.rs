use leptos::prelude::*;

use sequoia_home_shared::builder::stats::BuildStats;
use sequoia_home_shared::builder::types::Element;

fn camel_to_label(key: &str) -> String {
    key.chars()
        .enumerate()
        .map(|(i, c)| {
            if c.is_uppercase() && i > 0 {
                format!(" {c}")
            } else if i == 0 {
                c.to_uppercase().to_string()
            } else {
                c.to_string()
            }
        })
        .collect()
}

#[component]
pub fn StatsDisplay(stats: Memo<BuildStats>) -> impl IntoView {
    view! {
        <div class="space-y-4">
            // Health & Defense section
            <div>
                <div class="flex items-center gap-2 mb-2">
                    <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Health & Defense"</span>
                    <div class="h-px flex-1 bg-border-subtle/50"></div>
                </div>

                <div class="bg-deep rounded-lg border border-border-subtle p-3 space-y-0.5">
                    <StatRow label="HP" value=Signal::derive(move || format_number(stats.get().hp)) />
                    <StatRow label="EHP" value=Signal::derive(move || format_number(stats.get().ehp as i32)) />
                    <StatRow label="Health Regen" value=Signal::derive(move || {
                        let s = stats.get();
                        format_signed(s.effective_health_regen as i32)
                    }) />
                    <StatRow label="Mana Regen" value=Signal::derive(move || format_signed(stats.get().mana_regen)) />
                    <StatRow label="Life Steal" value=Signal::derive(move || format_signed(stats.get().life_steal)) />
                    <StatRow label="Mana Steal" value=Signal::derive(move || format_signed(stats.get().mana_steal)) />

                    // Element defenses
                    <div class="pt-1 mt-1 border-t border-border-subtle/30">
                        {Element::ALL.iter().enumerate().map(|(i, elem)| {
                            let color = elem.color();
                            let name = format!("{} Def", elem.name());
                            view! {
                                <div class="stat-row">
                                    <span class="stat-row-label flex items-center gap-1.5">
                                        <span
                                            class="w-1.5 h-1.5 rounded-full flex-shrink-0"
                                            style=format!("background: {color}")
                                        ></span>
                                        {name}
                                    </span>
                                    <span class=move || {
                                        let raw = stats.get().element_defense_raw[i];
                                        if raw > 0 { "stat-row-value stat-row-positive" }
                                        else if raw < 0 { "stat-row-value stat-row-negative" }
                                        else { "stat-row-value" }
                                    }>
                                        {move || {
                                            let s = stats.get();
                                            let raw = s.element_defense_raw[i];
                                            let pct = s.element_defense_pct[i];
                                            if pct != 0 {
                                                format!("{} ({}%)", format_signed(raw), format_signed(pct))
                                            } else {
                                                format_signed(raw)
                                            }
                                        }}
                                    </span>
                                </div>
                            }
                        }).collect::<Vec<_>>()}
                    </div>
                </div>
            </div>

            // Utility section
            <div>
                <div class="flex items-center gap-2 mb-2">
                    <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Utility"</span>
                    <div class="h-px flex-1 bg-border-subtle/50"></div>
                </div>

                <div class="bg-deep rounded-lg border border-border-subtle p-3 space-y-0.5">
                    <StatRow label="Walk Speed" value=Signal::derive(move || format_pct(stats.get().walk_speed)) />
                    <StatRow label="XP Bonus" value=Signal::derive(move || format_pct(stats.get().xp_bonus)) />
                    <StatRow label="Loot Bonus" value=Signal::derive(move || format_pct(stats.get().loot_bonus)) />
                    <StatRow label="Loot Quality" value=Signal::derive(move || format_pct(stats.get().loot_quality)) />
                    <StatRow label="Stealing" value=Signal::derive(move || format_pct(stats.get().stealing)) />
                    <StatRow label="Thorns" value=Signal::derive(move || format_pct(stats.get().thorns)) />
                    <StatRow label="Reflection" value=Signal::derive(move || format_pct(stats.get().reflection)) />
                    <StatRow label="Exploding" value=Signal::derive(move || format_pct(stats.get().exploding)) />
                    <StatRow label="Poison" value=Signal::derive(move || format_signed(stats.get().poison)) />
                </div>
            </div>

            // Identifications section
            <Show when=move || !stats.get().identifications.is_empty()>
                <div>
                    <div class="flex items-center gap-2 mb-2">
                        <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Identifications"</span>
                        <div class="h-px flex-1 bg-border-subtle/50"></div>
                    </div>

                    <div class="bg-deep rounded-lg border border-border-subtle p-3 space-y-0.5">
                        {move || stats.get().identifications.iter().map(|(key, val)| {
                            let label = camel_to_label(key);
                            let value = *val;
                            let is_positive = value > 0;
                            view! {
                                <div class="stat-row">
                                    <span class="stat-row-label">{label}</span>
                                    <span class=if is_positive { "stat-row-value stat-row-positive" } else { "stat-row-value stat-row-negative" }>
                                        {format_signed(value)}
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
fn StatRow(
    label: &'static str,
    value: Signal<String>,
) -> impl IntoView {
    view! {
        <div class="stat-row">
            <span class="stat-row-label">{label}</span>
            <span class="stat-row-value">{value}</span>
        </div>
    }
}

fn format_number(n: i32) -> String {
    if n.abs() >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n.abs() >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

fn format_signed(n: i32) -> String {
    if n > 0 {
        format!("+{}", format_number(n))
    } else {
        format_number(n)
    }
}

fn format_pct(n: i32) -> String {
    if n > 0 {
        format!("+{n}%")
    } else if n < 0 {
        format!("{n}%")
    } else {
        "0%".to_string()
    }
}
