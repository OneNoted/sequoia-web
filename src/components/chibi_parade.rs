use leptos::prelude::*;

use super::ui::intersection::use_intersection_observer;

/// Infinite auto-scrolling chibi parade — a horizontal marquee of the guild
/// member chibis that loops continuously. Edge-faded with gold dividers above
/// and below. Pauses on hover so users can inspect individual characters.
#[component]
pub fn ChibiParade() -> impl IntoView {
    let (observer_ref, visible) = use_intersection_observer(0.05);

    view! {
        <section class="relative py-10 sm:py-14 overflow-hidden bg-abyss">
            <div node_ref=observer_ref class=move || {
                if visible.get() { "animate-fade-in" } else { "opacity-0" }
            }>
                // Top gold divider
                <div class="divider-gold mb-6 sm:mb-8" />

                // Section label
                <p class="text-center font-display text-xs tracking-[0.3em] uppercase text-gold/40 mb-6 sm:mb-8">
                    "The Adventurers of Sequoia"
                </p>

                // Marquee container with edge fade masks
                <div class="chibi-parade">
                    <div class="chibi-track">
                        <img
                            src="/images/nol_chibi_rush_all.png"
                            alt=""
                            class="chibi-strip"
                            draggable="false"
                        />
                        <img
                            src="/images/nol_chibi_rush_all.png"
                            alt=""
                            class="chibi-strip"
                            draggable="false"
                            aria-hidden="true"
                        />
                    </div>
                </div>

                // Bottom gold divider
                <div class="divider-gold mt-6 sm:mt-8" />
            </div>
        </section>
    }
}
