use leptos::prelude::*;

use super::BuildState;

#[component]
pub fn AbilityTreePanel() -> impl IntoView {
    let state = expect_context::<BuildState>();

    view! {
        <div>
            <div class="flex items-center gap-2 mb-3">
                <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Ability Tree"</span>
                <div class="h-px flex-1 bg-border-subtle/50"></div>
            </div>

            <textarea
                rows="3"
                placeholder="Comma-separated node IDs, e.g. 12,44,1024"
                class="w-full bg-surface border border-border-subtle rounded px-2 py-2 text-[0.65rem] text-text-primary placeholder:text-text-dim focus-ring font-mono resize-y"
                prop:value=move || state.ability_tree_text.get()
                on:input=move |ev| state.ability_tree_text.set(event_target_value(&ev))
            ></textarea>
        </div>
    }
}
