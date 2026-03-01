use leptos::prelude::*;

use sequoia_home_shared::builder::types::AspectEntry;

use super::BuildState;

#[component]
pub fn AspectPanel() -> impl IntoView {
    let state = expect_context::<BuildState>();

    view! {
        <div>
            <div class="flex items-center gap-2 mb-3">
                <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Aspects"</span>
                <div class="h-px flex-1 bg-border-subtle/50"></div>
                <span class="text-[0.55rem] font-mono text-text-dim">{move || state.class.get().label()}</span>
            </div>

            <div class="space-y-2">
                {(0..5).map(|i| {
                    let sig = state.aspects[i];
                    view! {
                        <div class="flex items-center gap-2">
                            <span class="w-10 text-[0.55rem] font-display text-text-dim tracking-wider">{format!("A{}", i + 1)}</span>

                            <input
                                type="text"
                                placeholder="No Aspect"
                                class="flex-1 bg-surface border border-border-subtle rounded px-2 py-1.5 text-[0.65rem] text-text-primary placeholder:text-text-dim focus-ring"
                                prop:value=move || sig.get().map(|a| a.name).unwrap_or_default()
                                on:input=move |ev| {
                                    let next_name = event_target_value(&ev);
                                    let trimmed = next_name.trim();
                                    if trimmed.is_empty() {
                                        sig.set(None);
                                    } else {
                                        let prev_tier = sig.get().map(|a| a.tier).unwrap_or(1).max(1);
                                        sig.set(Some(AspectEntry {
                                            name: trimmed.to_string(),
                                            tier: prev_tier,
                                        }));
                                    }
                                }
                            />

                            <input
                                type="number"
                                min="1"
                                max="15"
                                class="w-14 bg-surface border border-border-subtle rounded px-2 py-1.5 text-[0.65rem] text-text-primary font-mono text-center focus-ring"
                                prop:value=move || sig.get().map(|a| a.tier).unwrap_or(1).to_string()
                                on:change=move |ev| {
                                    let tier_raw = event_target_value(&ev);
                                    if let Ok(tier) = tier_raw.parse::<u8>() {
                                        if let Some(mut current) = sig.get() {
                                            current.tier = tier.clamp(1, 15);
                                            sig.set(Some(current));
                                        }
                                    }
                                }
                            />
                        </div>
                    }
                }).collect::<Vec<_>>()}
            </div>
        </div>
    }
}
