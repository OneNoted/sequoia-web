use leptos::prelude::*;

use super::ui::animated_counter::AnimatedCounter;
use super::ui::intersection::use_intersection_observer;
use crate::app::{GuildResource, RaidCompletionsResource};

struct StatDef {
    label: &'static str,
    icon: &'static str,
}

const STAT_DEFS: &[StatDef] = &[
    StatDef {
        label: "Members",
        icon: "M17 20h5v-2a3 3 0 00-5.356-1.857M17 20H7m10 0v-2c0-.656-.126-1.283-.356-1.857M7 20H2v-2a3 3 0 015.356-1.857M7 20v-2c0-.656.126-1.283.356-1.857m0 0a5.002 5.002 0 019.288 0M15 7a3 3 0 11-6 0 3 3 0 016 0z",
    },
    StatDef {
        label: "Guild Level",
        icon: "M9 3h6M10 3v3M14 3v3M10 6c-3.5 0-4 4-4 6.5v1c0 3.5 2.5 5.5 6 5.5s6-2 6-5.5v-1c0-2.5-.5-6.5-4-6.5",
    },
    StatDef {
        label: "Territories",
        icon: "M3 21V3h18v18H3zm2-2h14V5H5v14z",
    },
    StatDef {
        label: "Total Wars",
        icon: "M5 4l14 16M19 4L5 20M6 16.5h4M14 16.5h4",
    },
    StatDef {
        label: "Raids",
        icon: "M12 2L4 7v6c0 5.25 3.4 10.1 8 11.2 4.6-1.1 8-5.95 8-11.2V7l-8-5zM12 8v5M12 16h.01",
    },
    StatDef {
        label: "Online Now",
        icon: "M5.636 18.364a9 9 0 010-12.728m12.728 0a9 9 0 010 12.728M12 12a1 1 0 110-2 1 1 0 010 2z",
    },
];

#[component]
pub fn Stats() -> impl IntoView {
    let GuildResource(guild) = expect_context::<GuildResource>();
    let RaidCompletionsResource(raids) = expect_context::<RaidCompletionsResource>();
    let (observer_ref, visible) = use_intersection_observer(0.2);

    view! {
        <section class="section-padding bg-deep">
            <div node_ref=observer_ref class="max-w-6xl mx-auto">
                <div class="divider-gold mb-6 sm:mb-12" />

                <Suspense fallback=move || view! {
                    <div class="flex justify-center">
                        <div class="animate-shimmer h-24 w-full max-w-3xl rounded-lg" />
                    </div>
                }>
                    {move || {
                        guild.get().map(|result| match &*result {
                            Ok(data) => {
                                let total_raids = raids.get()
                                    .and_then(|r| r.as_ref().ok().copied())
                                    .unwrap_or(0);
                                let values: Vec<u64> = vec![
                                    data.members.total as u64,
                                    data.level as u64,
                                    data.territories as u64,
                                    data.wars,
                                    total_raids,
                                    data.online as u64,
                                ];
                                view! {
                                    <div class=move || {
                                        if visible.get() {
                                            "grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-6 gap-4 sm:gap-6 lg:gap-8 animate-fade-in-up"
                                        } else {
                                            "grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-6 gap-4 sm:gap-6 lg:gap-8 opacity-0"
                                        }
                                    }>
                                        {STAT_DEFS.iter().zip(values.iter()).enumerate().map(|(i, (stat, &val))| {
                                            let delay = format!("animation-delay: {}ms", i * 100);
                                            view! {
                                                <div
                                                    class="stat-item-ambient text-center"
                                                    style=delay
                                                >
                                                    <div class="stat-icon-ambient w-8 h-8 sm:w-10 sm:h-10 mx-auto mb-2 sm:mb-3 rounded-lg bg-surface flex items-center justify-center text-gold/70">
                                                        <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.5">
                                                            <path stroke-linecap="round" stroke-linejoin="round" d=stat.icon />
                                                        </svg>
                                                    </div>
                                                    <div class="stat-value-ambient font-display text-2xl sm:text-3xl lg:text-4xl text-text-primary mb-1">
                                                        <AnimatedCounter target=val />
                                                    </div>
                                                    <div class="stat-label-ambient text-sm text-text-secondary font-display tracking-widest uppercase">
                                                        {stat.label}
                                                    </div>
                                                </div>
                                            }
                                        }).collect::<Vec<_>>()}
                                    </div>
                                }.into_any()
                            }
                            Err(e) => view! {
                                <p class="text-center text-nether/80 text-sm">{format!("Failed to load guild data: {e}")}</p>
                            }.into_any(),
                        })
                    }}
                </Suspense>

                <div class="divider-gold mt-6 sm:mt-12" />
            </div>
        </section>
    }
}
