use leptos::prelude::*;

use super::BuildState;

#[component]
pub fn TomePanel() -> impl IntoView {
    let state = expect_context::<BuildState>();

    let tome_suggestions = move || {
        let mut names: Vec<String> = state
            .item_list
            .get()
            .into_iter()
            .filter(|item| {
                item.item_type.eq_ignore_ascii_case("tome")
                    || item
                        .sub_type
                        .as_deref()
                        .is_some_and(|s| s.eq_ignore_ascii_case("tome"))
            })
            .map(|item| item.internal_name)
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

            <div class="space-y-2">
                {(0..7).map(|i| {
                    let sig = state.tomes[i];
                    view! {
                        <div class="flex items-center gap-2">
                            <span class="w-10 text-[0.55rem] font-display text-text-dim tracking-wider">{format!("T{}", i + 1)}</span>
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
        </div>
    }
}
