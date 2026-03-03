use leptos::prelude::*;

use super::ui::intersection::use_intersection_observer;

/// Infinite auto-scrolling chibi parade — a horizontal marquee of the guild
/// member chibis that loops continuously. Edge-faded with gold dividers above
/// and below. Pauses on hover so users can inspect individual characters.
#[component]
pub fn ChibiParade() -> impl IntoView {
    let (observer_ref, visible) = use_intersection_observer(0.05);

    view! {
        <section class="relative py-6 sm:py-10 lg:py-14 overflow-hidden bg-abyss">
            <div node_ref=observer_ref class=move || {
                if visible.get() { "animate-fade-in" } else { "opacity-0" }
            }>
                // Top gold divider
                <div class="divider-gold mb-4 sm:mb-6 lg:mb-8" />

                // Section label
                <p class="section-kicker-ambient text-center font-display text-sm tracking-[0.3em] uppercase text-gold/40 mb-4 sm:mb-6 lg:mb-8">
                    "The Sequoian Tree"
                </p>

                // Marquee container with edge fade masks
                <div class="chibi-parade">
                    <div class="chibi-track">
                        {(0..6).map(|i| view! {
                            <img
                                src="/images/nol_chibi_rush_all.avif"
                                alt=""
                                class="chibi-strip"
                                draggable="false"
                                aria-hidden={if i > 0 { "true" } else { "false" }}
                                loading="lazy"
                                decoding="async"
                                fetchpriority="low"
                            />
                        }).collect::<Vec<_>>()}
                    </div>
                </div>

                // Bottom gold divider
                <div class="divider-gold mt-4 sm:mt-6 lg:mt-8" />
            </div>
        </section>
    }
}
