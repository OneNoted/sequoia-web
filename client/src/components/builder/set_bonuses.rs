use leptos::prelude::*;

use sequoia_home_shared::builder::stats::BuildStats;

#[component]
pub fn SetBonusesPanel(stats: Memo<BuildStats>) -> impl IntoView {
    view! {
        <div>
            <div class="flex items-center gap-2 mb-3">
                <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Active Sets"</span>
                <div class="h-px flex-1 bg-border-subtle/50"></div>
            </div>

            <div class="bg-deep rounded-lg border border-border-subtle p-3">
                <Show
                    when=move || !stats.get().set_bonuses.is_empty()
                    fallback=move || {
                        view! {
                            <div class="text-[0.7rem] text-text-dim text-center py-1.5">
                                "No active set pieces"
                            </div>
                        }
                    }
                >
                    <div class="space-y-2">
                        {move || stats.get().set_bonuses.into_iter().map(|set| {
                            let set_name = set.set_name;
                            let pieces = set.pieces;
                            let bonuses = set.bonuses;
                            view! {
                                <div class="border border-border-subtle/60 rounded-md px-2.5 py-2">
                                    <div class="flex items-center justify-between gap-2">
                                        <span class="text-[0.72rem] text-[#55ff55] font-display tracking-wide">{set_name}</span>
                                        <span class="text-[0.65rem] font-mono text-text-dim">{format!("{pieces} piece(s)")}</span>
                                    </div>
                                    {if bonuses.is_empty() {
                                        view! {
                                            <div class="mt-1 text-[0.6rem] text-text-dim">"No parsed bonus values available"</div>
                                        }.into_any()
                                    } else {
                                        view! {
                                            <div class="mt-1.5 space-y-0.5">
                                                {bonuses.into_iter().map(|(stat, value)| {
                                                    let value_class = if value > 0 {
                                                        "text-[0.65rem] font-mono text-[#7dde6f]"
                                                    } else {
                                                        "text-[0.65rem] font-mono text-[#e05252]"
                                                    };
                                                    view! {
                                                        <div class="flex items-center justify-between text-[0.65rem]">
                                                            <span class="text-text-secondary">{stat}</span>
                                                            <span class=value_class>
                                                                {if value > 0 { format!("+{value}") } else { value.to_string() }}
                                                            </span>
                                                        </div>
                                                    }
                                                }).collect::<Vec<_>>()}
                                            </div>
                                        }.into_any()
                                    }}
                                </div>
                            }
                        }).collect::<Vec<_>>()}
                    </div>
                </Show>
            </div>
        </div>
    }
}
