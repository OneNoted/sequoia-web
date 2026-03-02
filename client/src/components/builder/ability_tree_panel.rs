use std::collections::BTreeSet;

use leptos::prelude::*;

use super::BuildState;

#[component]
pub fn AbilityTreePanel() -> impl IntoView {
    let state = expect_context::<BuildState>();
    let search = RwSignal::new(String::new());

    let class_nodes = Memo::new(move |_| {
        let class_name = state.class.get().label().to_string();
        let mut nodes: Vec<_> = state
            .atree_nodes
            .get()
            .into_iter()
            .filter(|node| node.class_name.eq_ignore_ascii_case(&class_name))
            .collect();
        nodes.sort_by_key(|n| n.id);
        nodes
    });

    let selected_ids = Memo::new(move |_| {
        parse_ids(&state.ability_tree_text.get())
            .into_iter()
            .collect::<BTreeSet<_>>()
    });

    let ap_spent = Memo::new(move |_| {
        let selected = selected_ids.get();
        class_nodes
            .get()
            .iter()
            .filter(|node| selected.contains(&(node.id as u16)))
            .map(|node| node.data.get("cost").and_then(|v| v.as_i64()).unwrap_or(1) as i32)
            .sum::<i32>()
    });

    view! {
        <div>
            <div class="flex items-center gap-2 mb-3">
                <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Ability Tree"</span>
                <div class="h-px flex-1 bg-border-subtle/50"></div>
                <span class="text-[0.55rem] font-mono text-text-dim">{move || format!("AP: {}", ap_spent.get())}</span>
            </div>

            <div class="space-y-2">
                <input
                    type="text"
                    placeholder="Filter ability nodes..."
                    class="w-full bg-surface border border-border-subtle rounded px-2 py-1.5 text-[0.65rem] text-text-primary placeholder:text-text-dim focus-ring"
                    prop:value=move || search.get()
                    on:input=move |ev| search.set(event_target_value(&ev))
                />

                <div class="max-h-48 overflow-auto border border-border-subtle rounded bg-deep divide-y divide-border-subtle/20">
                    {move || {
                        let needle = search.get().to_ascii_lowercase();
                        let selected = selected_ids.get();
                        class_nodes.get().into_iter().filter(|node| {
                            needle.is_empty()
                                || node.name.to_ascii_lowercase().contains(&needle)
                                || node.id.to_string().contains(&needle)
                        }).map(|node| {
                            let node_id = node.id as u16;
                            let is_checked = selected.contains(&node_id);
                            let name = node.name.clone();
                            let cost = node
                                .data
                                .get("cost")
                                .and_then(|v| v.as_i64())
                                .unwrap_or(1);
                            view! {
                                <label class="flex items-center gap-2 px-2 py-1.5 cursor-pointer hover:bg-surface/40">
                                    <input
                                        type="checkbox"
                                        checked=is_checked
                                        on:change=move |_| {
                                            let mut ids = parse_ids(&state.ability_tree_text.get())
                                                .into_iter()
                                                .collect::<BTreeSet<_>>();
                                            if ids.contains(&node_id) {
                                                ids.remove(&node_id);
                                            } else {
                                                ids.insert(node_id);
                                            }
                                            let encoded = ids
                                                .into_iter()
                                                .map(|id| id.to_string())
                                                .collect::<Vec<_>>()
                                                .join(",");
                                            state.ability_tree_text.set(encoded);
                                        }
                                    />
                                    <span class="text-[0.65rem] text-text-secondary font-mono w-12">{format!("#{}", node_id)}</span>
                                    <span class="text-[0.65rem] text-text-primary flex-1 truncate">{name}</span>
                                    <span class="text-[0.55rem] text-text-dim font-mono">{format!("{} AP", cost)}</span>
                                </label>
                            }
                        }).collect::<Vec<_>>()
                    }}
                </div>

                <textarea
                    rows="2"
                    placeholder="Comma-separated node IDs"
                    class="w-full bg-surface border border-border-subtle rounded px-2 py-2 text-[0.65rem] text-text-primary placeholder:text-text-dim focus-ring font-mono resize-y"
                    prop:value=move || state.ability_tree_text.get()
                    on:input=move |ev| state.ability_tree_text.set(event_target_value(&ev))
                ></textarea>
            </div>
        </div>
    }
}

fn parse_ids(text: &str) -> Vec<u16> {
    text.split(',')
        .filter_map(|p| p.trim().parse::<u16>().ok())
        .collect()
}
