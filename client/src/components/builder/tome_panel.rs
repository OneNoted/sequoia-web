use leptos::prelude::*;

use sequoia_home_shared::builder::types::{BUILDER_TOME_SLOT_COUNT, Element};

use super::BuildState;

#[component]
pub fn TomePanel() -> impl IntoView {
    let state = expect_context::<BuildState>();

    let tome_suggestions = move || {
        let mut names: Vec<String> = state
            .builder_tomes
            .get()
            .into_iter()
            .map(|tome| tome.name)
            .collect();
        names.sort();
        names.dedup();
        names
    };

    view! {
        <div>
            <div class="flex items-center gap-2 mb-3">
                <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Tomes"</span>
                <div class="h-px flex-1 bg-border-subtle/50"></div>
            </div>

            <datalist id="builder-tome-suggestions">
                {move || tome_suggestions().into_iter().map(|name| view! {
                    <option value=name />
                }).collect::<Vec<_>>()}
            </datalist>

            <div class="grid md:grid-cols-2 gap-2">
                {(0..BUILDER_TOME_SLOT_COUNT).map(|i| {
                    let sig = state.tomes[i];
                    let label = format!("T{}", i + 1);
                    view! {
                        <div class="flex items-center gap-2">
                            <span class="w-8 text-[0.55rem] font-display text-text-dim tracking-wider">{label}</span>
                            <input
                                type="text"
                                list="builder-tome-suggestions"
                                placeholder="No Tome"
                                class="flex-1 bg-surface border border-border-subtle rounded px-2 py-1.5 text-[0.65rem] text-text-primary placeholder:text-text-dim focus-ring"
                                prop:value=move || sig.get().unwrap_or_default()
                                on:input=move |ev| {
                                    let val = event_target_value(&ev);
                                    let trimmed = val.trim();
                                    if trimmed.is_empty() {
                                        sig.set(None);
                                    } else {
                                        sig.set(Some(trimmed.to_string()));
                                    }
                                }
                            />
                        </div>
                    }
                }).collect::<Vec<_>>()}
            </div>

            <div class="mt-3 pt-3 border-t border-border-subtle/40 space-y-2">
                <div class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Guild Tome SP"</div>
                <div class="grid grid-cols-5 gap-2">
                    {Element::ALL.iter().enumerate().map(|(i, element)| {
                        let sig = state.guild_tome_skill_points[i];
                        let label = element.short_name().to_string();
                        view! {
                            <label class="text-[0.55rem] text-text-dim">
                                {label.clone()}
                                <input
                                    type="number"
                                    min="0"
                                    max="200"
                                    class="w-full mt-1 bg-surface border border-border-subtle rounded px-1.5 py-1 text-[0.65rem] text-text-primary font-mono text-center focus-ring"
                                    prop:value=move || sig.get().to_string()
                                    on:change=move |ev| {
                                        let value = event_target_value(&ev);
                                        if let Ok(parsed) = value.parse::<i32>() {
                                            sig.set(parsed.clamp(0, 200));
                                        }
                                    }
                                />
                            </label>
                        }
                    }).collect::<Vec<_>>()}
                </div>
            </div>
        </div>
    }
}
