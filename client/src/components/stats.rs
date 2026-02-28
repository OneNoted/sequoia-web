use leptos::prelude::*;

use super::ui::animated_counter::AnimatedCounter;
use super::ui::intersection::use_intersection_observer;
use crate::app::GuildResource;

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
        icon: "M13 10V3L4 14h7v7l9-11h-7z",
    },
    StatDef {
        label: "Territories",
        icon: "M3 21V3h18v18H3zm2-2h14V5H5v14z",
    },
    StatDef {
        label: "Total Wars",
        icon: "M12 15V3m0 12l-4-4m4 4l4-4M2 17l.621 2.485A2 2 0 004.561 21h14.878a2 2 0 001.94-1.515L22 17",
    },
    StatDef {
        label: "Online Now",
        icon: "M5.636 18.364a9 9 0 010-12.728m12.728 0a9 9 0 010 12.728M12 12a1 1 0 110-2 1 1 0 010 2z",
    },
];

#[component]
pub fn Stats() -> impl IntoView {
    let GuildResource(guild) = expect_context::<GuildResource>();
    let (observer_ref, visible) = use_intersection_observer(0.2);

    view! {
        <section class="section-padding bg-deep">
            <div node_ref=observer_ref class="max-w-6xl mx-auto">
                <div class="divider-gold mb-12" />

                <Suspense fallback=move || view! {
                    <div class="flex justify-center">
                        <div class="animate-shimmer h-24 w-full max-w-3xl rounded-lg" />
                    </div>
                }>
                    {move || {
                        guild.get().map(|result| match &*result {
                            Ok(data) => {
                                let values: Vec<u64> = vec![
                                    data.members.total as u64,
                                    data.level as u64,
                                    data.territories as u64,
                                    data.wars,
                                    data.online as u64,
                                ];
                                view! {
                                    <div class=move || {
                                        if visible.get() {
                                            "grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-5 gap-6 sm:gap-8 animate-fade-in-up"
                                        } else {
                                            "grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-5 gap-6 sm:gap-8 opacity-0"
                                        }
                                    }>
                                        {STAT_DEFS.iter().zip(values.iter()).enumerate().map(|(i, (stat, &val))| {
                                            let delay = format!("animation-delay: {}ms", i * 100);
                                            view! {
                                                <div
                                                    class="text-center"
                                                    style=delay
                                                >
                                                    <div class="w-10 h-10 mx-auto mb-3 rounded-lg bg-surface flex items-center justify-center text-gold/70">
                                                        <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.5">
                                                            <path stroke-linecap="round" stroke-linejoin="round" d=stat.icon />
                                                        </svg>
                                                    </div>
                                                    <div class="font-display text-2xl sm:text-3xl text-text-primary mb-1">
                                                        <AnimatedCounter target=val />
                                                    </div>
                                                    <div class="text-xs text-text-secondary font-display tracking-widest uppercase">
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

                <div class="divider-gold mt-12" />
            </div>
        </section>
    }
}
