use leptos::prelude::*;

#[component]
pub fn Nav() -> impl IntoView {
    view! {
        <nav class="fixed top-0 left-0 right-0 z-[100] bg-abyss/80 backdrop-blur-sm border-b border-border-subtle">
            <div class="max-w-7xl mx-auto px-4 sm:px-6 flex items-center justify-between h-14">
                <a
                    href="/"
                    class="flex items-center gap-2 font-display text-sm text-gold tracking-wider hover:text-gold-light transition-colors"
                >
                    "SEQUOIA"
                </a>

                <div class="flex items-center gap-4 sm:gap-5">
                    <a
                        href="#services"
                        class="text-xs font-display tracking-wide text-text-secondary hover:text-text-primary transition-colors uppercase"
                    >
                        "Services"
                    </a>
                    <a
                        href="https://wiki.seqwawa.com"
                        target="_blank"
                        rel="noopener"
                        class="text-xs font-display tracking-wide text-text-secondary hover:text-text-primary transition-colors uppercase"
                    >
                        "Guides"
                    </a>
                    <a
                        href="#members"
                        class="text-xs font-display tracking-wide text-text-secondary hover:text-text-primary transition-colors uppercase"
                    >
                        "Members"
                    </a>
                    <a
                        href="#join"
                        class="text-xs font-display tracking-wide text-text-secondary hover:text-text-primary transition-colors uppercase"
                    >
                        "Join"
                    </a>
                    <a
                        href="https://map.seqwawa.com"
                        target="_blank"
                        rel="noopener"
                        class="text-xs font-display tracking-wide text-gold/80 hover:text-gold transition-colors uppercase"
                    >
                        "Map"
                    </a>
                </div>
            </div>
        </nav>
    }
}
