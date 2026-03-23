use leptos::prelude::*;

#[component]
pub fn Footer() -> impl IntoView {
    view! {
        <footer>
            // Top divider
            <div class="divider-gold" />

            // Middle content
            <div class="bg-deep">
                <div class="max-w-6xl mx-auto px-6 py-10">
                    <div class="flex flex-col sm:flex-row items-center justify-between gap-8">
                        // Logo + name + tagline
                        <div class="flex flex-col items-center sm:items-start gap-1.5">
                            <div class="flex items-center gap-3">
                                <img
                                    src="/images/sequoia-logo.png"
                                    alt="Sequoia"
                                    class="w-8 h-8"
                                    style="image-rendering: pixelated;"
                                />
                                <span class="font-display text-sm text-text-primary tracking-widest uppercase">
                                    "Sequoia"
                                </span>
                            </div>
                            <p class="text-xs text-text-dim italic">"Community above all."</p>
                        </div>

                        // Nav links
                        <nav class="flex items-center gap-6" aria-label="Footer links">
                            <a
                                href="https://map.seqwawa.com"
                                target="_blank"
                                rel="noopener"
                                class="text-xs text-text-dim hover:text-gold transition-colors font-display tracking-wide uppercase"
                            >
                                "Map"
                            </a>
                            <a
                                href="https://discord.gg/seq"
                                target="_blank"
                                rel="noopener"
                                class="text-xs text-text-dim hover:text-gold transition-colors font-display tracking-wide uppercase"
                            >
                                "Discord"
                            </a>
                            <a
                                href="https://wynncraft.com"
                                target="_blank"
                                rel="noopener"
                                class="text-xs text-text-dim hover:text-gold transition-colors font-display tracking-wide uppercase"
                            >
                                "Wynncraft"
                            </a>
                        </nav>

                        // Built-with badge + disclaimer
                        <div class="flex flex-col items-center sm:items-end gap-1.5">
                            <span class="inline-flex items-center gap-1.5 text-[10px] text-text-dim font-mono px-2 py-1 rounded bg-surface border border-border-subtle">
                                <svg class="w-3 h-3 text-nether" viewBox="0 0 24 24" fill="currentColor">
                                    <path d="M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm-2 15l-5-5 1.41-1.41L10 14.17l7.59-7.59L19 8l-9 9z" />
                                </svg>
                                "Built with Rust & WASM"
                            </span>
                            <p class="text-[10px] text-text-dim text-center sm:text-right">
                                "Not affiliated with Wynncraft or Mojang."
                            </p>
                        </div>
                    </div>
                </div>
            </div>

            // Bottom copyright bar
            <div class="bg-abyss py-3">
                <p class="text-center text-[10px] text-text-dim/60">
                    "\u{00A9} 2025 Sequoia Guild"
                </p>
            </div>
        </footer>
    }
}
