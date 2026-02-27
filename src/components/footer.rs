use leptos::prelude::*;

#[component]
pub fn Footer() -> impl IntoView {
    view! {
        <footer class="bg-deep border-t border-border-subtle">
            <div class="max-w-6xl mx-auto px-6 py-10">
                <div class="flex flex-col sm:flex-row items-center justify-between gap-6">
                    // Logo + name
                    <div class="flex items-center gap-3">
                        <img
                            src="/images/sequoia-logo.png"
                            alt="Sequoia"
                            class="w-8 h-8"
                            style="image-rendering: pixelated;"
                        />
                        <span class="font-display text-sm text-text-secondary tracking-widest uppercase">
                            "Sequoia"
                        </span>
                    </div>

                    // Links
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
                            href="https://discord.gg/sequoia"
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

                    // Credits
                    <p class="text-xs text-text-dim text-center sm:text-right">
                        "Not affiliated with Wynncraft or Mojang."
                    </p>
                </div>
            </div>
        </footer>
    }
}
