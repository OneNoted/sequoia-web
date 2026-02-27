use leptos::prelude::*;

use super::ui::intersection::use_intersection_observer;

#[component]
pub fn Recruitment() -> impl IntoView {
    let (observer_ref, visible) = use_intersection_observer(0.2);

    view! {
        <section id="join" class="section-padding">
            <div node_ref=observer_ref class="max-w-3xl mx-auto">
                <div class=move || {
                    if visible.get() { "animate-fade-in-up" } else { "opacity-0" }
                }>
                    <div class="relative bg-surface rounded-xl border border-border-subtle p-8 sm:p-12 overflow-hidden">
                        <div class="absolute top-0 left-0 right-0 h-px bg-gradient-to-r from-transparent via-gold/40 to-transparent" />
                        <div class="absolute -top-20 -left-20 w-40 h-40 rounded-full bg-gold/5 blur-3xl" />
                        <div class="absolute -bottom-20 -right-20 w-40 h-40 rounded-full bg-enchant/5 blur-3xl" />

                        <div class="relative text-center">
                            <h2 class="font-display text-2xl sm:text-3xl text-gold-gradient tracking-wide mb-4">
                                "Join Sequoia"
                            </h2>
                            <p class="text-text-secondary max-w-lg mx-auto mb-8 leading-relaxed">
                                "We're a guild of explorers, strategists, and friends. If you're looking for a
                                community that values both competitive play and good vibes, Sequoia is
                                the place."
                            </p>

                            <div class="inline-flex flex-col gap-2 text-left mb-8">
                                <div class="flex items-center gap-2.5 text-sm text-text-secondary">
                                    <svg class="w-4 h-4 text-emerald flex-shrink-0" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                                        <path stroke-linecap="round" stroke-linejoin="round" d="M5 13l4 4L19 7" />
                                    </svg>
                                    "Active in wars or guild raids"
                                </div>
                                <div class="flex items-center gap-2.5 text-sm text-text-secondary">
                                    <svg class="w-4 h-4 text-emerald flex-shrink-0" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                                        <path stroke-linecap="round" stroke-linejoin="round" d="M5 13l4 4L19 7" />
                                    </svg>
                                    "Respectful and collaborative"
                                </div>
                                <div class="flex items-center gap-2.5 text-sm text-text-secondary">
                                    <svg class="w-4 h-4 text-emerald flex-shrink-0" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                                        <path stroke-linecap="round" stroke-linejoin="round" d="M5 13l4 4L19 7" />
                                    </svg>
                                    "Combat level 80+ preferred"
                                </div>
                            </div>

                            <div class="flex flex-col sm:flex-row gap-3 justify-center">
                                <a
                                    href="https://discord.gg/sequoia"
                                    target="_blank"
                                    rel="noopener"
                                    class="inline-flex items-center justify-center gap-2 px-6 py-3 rounded-lg bg-gold/10 border border-gold/30 font-display text-sm text-gold tracking-wide uppercase hover:bg-gold/20 hover:border-gold/50 transition-all duration-200 focus-ring"
                                >
                                    <svg class="w-4 h-4" fill="currentColor" viewBox="0 0 24 24">
                                        <path d="M20.317 4.37a19.791 19.791 0 00-4.885-1.515.074.074 0 00-.079.037c-.21.375-.444.864-.608 1.25a18.27 18.27 0 00-5.487 0 12.64 12.64 0 00-.617-1.25.077.077 0 00-.079-.037A19.736 19.736 0 003.677 4.37a.07.07 0 00-.032.027C.533 9.046-.32 13.58.099 18.057a.082.082 0 00.031.057 19.9 19.9 0 005.993 3.03.078.078 0 00.084-.028c.462-.63.874-1.295 1.226-1.994a.076.076 0 00-.041-.106 13.107 13.107 0 01-1.872-.892.077.077 0 01-.008-.128 10.2 10.2 0 00.372-.292.074.074 0 01.077-.01c3.928 1.793 8.18 1.793 12.062 0a.074.074 0 01.078.01c.12.098.246.198.373.292a.077.077 0 01-.006.127 12.299 12.299 0 01-1.873.892.077.077 0 00-.041.107c.36.698.772 1.362 1.225 1.993a.076.076 0 00.084.028 19.839 19.839 0 006.002-3.03.077.077 0 00.032-.054c.5-5.177-.838-9.674-3.549-13.66a.061.061 0 00-.031-.03z" />
                                    </svg>
                                    "Join Our Discord"
                                </a>
                                <a
                                    href="#members"
                                    class="inline-flex items-center justify-center gap-2 px-6 py-3 rounded-lg bg-surface-hover border border-border-subtle font-display text-sm text-text-secondary tracking-wide uppercase hover:text-text-primary hover:border-border-accent transition-all duration-200 focus-ring"
                                >
                                    "Meet the Team"
                                </a>
                            </div>
                        </div>

                        <div class="absolute bottom-0 left-0 right-0 h-px bg-gradient-to-r from-transparent via-gold/20 to-transparent" />
                    </div>
                </div>
            </div>
        </section>
    }
}
