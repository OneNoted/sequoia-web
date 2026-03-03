use leptos::prelude::*;

#[component]
pub fn Footer() -> impl IntoView {
    view! {
        <footer class="bg-deep">
            <div class="max-w-6xl mx-auto px-6 py-8 sm:py-12">
                <div class="grid grid-cols-1 md:grid-cols-[1.2fr_1fr_1fr] gap-6 sm:gap-8">
                    <div class="space-y-3">
                        <div class="flex items-center gap-3">
                            <img
                                src="/images/sequoia-logo.avif"
                                alt="Sequoia"
                                class="footer-logo-ambient w-8 h-8"
                                style="image-rendering: pixelated;"
                                loading="lazy"
                                decoding="async"
                            />
                            <span class="footer-brand-ambient font-display text-base text-text-primary tracking-widest uppercase">
                                "Sequoia"
                            </span>
                        </div>
                        <p class="text-sm text-text-dim italic">"Sequoia, rooted together in purpose"</p>
                        <p class="text-sm text-text-secondary max-w-xs">
                            "Wynncraft guild resources, guides, and member stats in one place."
                        </p>
                    </div>

                    <nav class="space-y-2" aria-label="Footer links">
                        <p class="text-xs font-display tracking-[0.18em] text-text-dim uppercase">"Explore"</p>
                        <a
                            href="https://map.seqwawa.com"
                            target="_blank"
                            rel="noopener"
                            class="footer-link-ambient block text-sm text-text-secondary hover:text-gold transition-colors font-display tracking-wide uppercase"
                        >
                            "Map"
                        </a>
                        <a
                            href="https://wiki.seqwawa.com"
                            target="_blank"
                            rel="noopener"
                            class="footer-link-ambient block text-sm text-text-secondary hover:text-gold transition-colors font-display tracking-wide uppercase"
                        >
                            "Guides"
                        </a>
                        <a
                            href="https://wynncraft.com"
                            target="_blank"
                            rel="noopener"
                            class="footer-link-ambient block text-sm text-text-secondary hover:text-gold transition-colors font-display tracking-wide uppercase"
                        >
                            "Wynncraft"
                        </a>
                    </nav>

                    <div class="space-y-3">
                        <p class="text-xs font-display tracking-[0.18em] text-text-dim uppercase">"Community"</p>
                        <p class="text-sm text-text-secondary">
                            "Need help with builds, raids, or joining events? Reach us in Discord."
                        </p>
                        <a
                            href="https://discord.gg/seq"
                            target="_blank"
                            rel="noopener"
                            class="footer-cta-ambient inline-flex items-center gap-2 px-4 py-2 rounded-md border border-border-subtle text-sm font-display tracking-wide uppercase text-text-secondary hover:text-enchant hover:border-enchant/30 transition-colors"
                        >
                            <svg class="w-3.5 h-3.5" fill="currentColor" viewBox="0 0 24 24">
                                <path d="M20.317 4.37a19.791 19.791 0 00-4.885-1.515.074.074 0 00-.079.037c-.21.375-.444.864-.608 1.25a18.27 18.27 0 00-5.487 0 12.64 12.64 0 00-.617-1.25.077.077 0 00-.079-.037A19.736 19.736 0 003.677 4.37a.07.07 0 00-.032.027C.533 9.046-.32 13.58.099 18.057a.082.082 0 00.031.057 19.9 19.9 0 005.993 3.03.078.078 0 00.084-.028c.462-.63.874-1.295 1.226-1.994a.076.076 0 00-.041-.106 13.107 13.107 0 01-1.872-.892.077.077 0 01-.008-.128 10.2 10.2 0 00.372-.292.074.074 0 01.077-.01c3.928 1.793 8.18 1.793 12.062 0a.074.074 0 01.078.01c.12.098.246.198.373.292a.077.077 0 01-.006.127 12.299 12.299 0 01-1.873.892.077.077 0 00-.041.107c.36.698.772 1.362 1.225 1.993a.076.076 0 00.084.028 19.839 19.839 0 006.002-3.03.077.077 0 00.032-.054c.5-5.177-.838-9.674-3.549-13.66a.061.061 0 00-.031-.03z" />
                            </svg>
                            "Join Discord"
                        </a>
                    </div>
                </div>
            </div>

            <div class="bg-abyss/80 border-t border-border-subtle py-3 px-6">
                <div class="max-w-6xl mx-auto flex flex-col sm:flex-row items-center justify-between gap-2">
                    <p class="text-xs text-text-dim/70">
                        "\u{00A9} 2026 Sequoia Guild"
                    </p>
                    <p class="text-xs text-text-dim/70 text-center sm:text-right">
                        "Not affiliated with Wynncraft or Mojang."
                    </p>
                </div>
            </div>
        </footer>
    }
}
