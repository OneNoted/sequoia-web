use leptos::prelude::*;

use super::ui::intersection::use_intersection_observer;

#[component]
pub fn Recruitment() -> impl IntoView {
    let (observer_ref, visible) = use_intersection_observer(0.15);

    view! {
        <section id="join" class="section-padding relative overflow-hidden">
            <div class="recruit-glow" />

            <div node_ref=observer_ref class="relative max-w-5xl mx-auto">
                <div class=move || {
                    if visible.get() { "animate-fade-in-up" } else { "opacity-0" }
                }>
                    <div class="text-center mb-12">
                        <h2 class="font-display text-3xl sm:text-4xl md:text-6xl text-gold-gradient tracking-wide">
                            "ANSWER THE CALL"
                        </h2>
                    </div>

                    // Requirement pillars
                    <div class="grid grid-cols-1 sm:grid-cols-3 gap-6 mb-12">
                        <div class="recruit-pillar text-center">
                            <div class="mb-4">
                                <svg class="w-8 h-8 mx-auto text-gold/80" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.5">
                                    <path stroke-linecap="round" stroke-linejoin="round" d="M3.75 13.5l10.5-11.25L12 10.5h8.25L9.75 21.75 12 13.5H3.75z" />
                                </svg>
                            </div>
                            <h3 class="font-display text-sm text-text-primary tracking-wide uppercase mb-2">"Combat Ready"</h3>
                            <p class="text-xs text-text-secondary leading-relaxed">
                                "Combat level 80+ preferred. We value adventurers who can hold their own."
                            </p>
                        </div>

                        <div class="recruit-pillar text-center">
                            <div class="mb-4">
                                <svg class="w-8 h-8 mx-auto text-gold/80" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.5">
                                    <path stroke-linecap="round" stroke-linejoin="round" d="M18 18.72a9.094 9.094 0 003.741-.479 3 3 0 00-4.682-2.72m.94 3.198l.001.031c0 .225-.012.447-.037.666A11.944 11.944 0 0112 21c-2.17 0-4.207-.576-5.963-1.584A6.062 6.062 0 016 18.719m12 0a5.971 5.971 0 00-.941-3.197m0 0A5.995 5.995 0 0012 12.75a5.995 5.995 0 00-5.058 2.772m0 0a3 3 0 00-4.681 2.72 8.986 8.986 0 003.74.477m.94-3.197a5.971 5.971 0 00-.94 3.197M15 6.75a3 3 0 11-6 0 3 3 0 016 0zm6 3a2.25 2.25 0 11-4.5 0 2.25 2.25 0 014.5 0zm-13.5 0a2.25 2.25 0 11-4.5 0 2.25 2.25 0 014.5 0z" />
                                </svg>
                            </div>
                            <h3 class="font-display text-sm text-text-primary tracking-wide uppercase mb-2">"Team Player"</h3>
                            <p class="text-xs text-text-secondary leading-relaxed">
                                "Respectful, collaborative, and ready to raid with the guild."
                            </p>
                        </div>

                        <div class="recruit-pillar text-center">
                            <div class="mb-4">
                                <svg class="w-8 h-8 mx-auto text-gold/80" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.5">
                                    <path stroke-linecap="round" stroke-linejoin="round" d="M12 6v6h4.5m4.5 0a9 9 0 11-18 0 9 9 0 0118 0z" />
                                </svg>
                            </div>
                            <h3 class="font-display text-sm text-text-primary tracking-wide uppercase mb-2">"Active Adventurer"</h3>
                            <p class="text-xs text-text-secondary leading-relaxed">
                                "Regular participation in wars, raids, and community events."
                            </p>
                        </div>
                    </div>

                    <div class="divider-gold mb-10" />

                    // CTA buttons
                    <div class="flex flex-col sm:flex-row gap-4 justify-center">
                        <a
                            href="https://discord.gg/seq"
                            target="_blank"
                            rel="noopener"
                            class="inline-flex items-center justify-center gap-2 px-8 py-4 rounded-lg bg-gold/10 border border-gold/30 font-display text-sm text-gold tracking-wide uppercase hover:bg-gold/20 hover:border-gold/50 transition-all duration-200 focus-ring animate-gold-glow"
                        >
                            <svg class="w-5 h-5" fill="currentColor" viewBox="0 0 24 24">
                                <path d="M20.317 4.37a19.791 19.791 0 00-4.885-1.515.074.074 0 00-.079.037c-.21.375-.444.864-.608 1.25a18.27 18.27 0 00-5.487 0 12.64 12.64 0 00-.617-1.25.077.077 0 00-.079-.037A19.736 19.736 0 003.677 4.37a.07.07 0 00-.032.027C.533 9.046-.32 13.58.099 18.057a.082.082 0 00.031.057 19.9 19.9 0 005.993 3.03.078.078 0 00.084-.028c.462-.63.874-1.295 1.226-1.994a.076.076 0 00-.041-.106 13.107 13.107 0 01-1.872-.892.077.077 0 01-.008-.128 10.2 10.2 0 00.372-.292.074.074 0 01.077-.01c3.928 1.793 8.18 1.793 12.062 0a.074.074 0 01.078.01c.12.098.246.198.373.292a.077.077 0 01-.006.127 12.299 12.299 0 01-1.873.892.077.077 0 00-.041.107c.36.698.772 1.362 1.225 1.993a.076.076 0 00.084.028 19.839 19.839 0 006.002-3.03.077.077 0 00.032-.054c.5-5.177-.838-9.674-3.549-13.66a.061.061 0 00-.031-.03z" />
                            </svg>
                            "Join Our Discord"
                        </a>
                        <a
                            href="#members"
                            class="inline-flex items-center justify-center gap-2 px-8 py-4 rounded-lg bg-transparent border border-border-subtle font-display text-sm text-text-secondary tracking-wide uppercase hover:text-text-primary hover:border-border-accent transition-all duration-200 focus-ring"
                        >
                            "Meet the Officers"
                        </a>
                    </div>
                </div>
            </div>
        </section>
    }
}
