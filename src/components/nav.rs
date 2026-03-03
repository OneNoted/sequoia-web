use leptos::prelude::*;
use send_wrapper::SendWrapper;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

#[component]
pub fn Nav() -> impl IntoView {
    let menu_open = RwSignal::new(false);

    let toggle = move |_| menu_open.update(|v| *v = !*v);

    let close_menu = move || menu_open.set(false);

    // Close on scroll
    Effect::new(move |_| {
        let Some(window) = web_sys::window() else {
            return;
        };
        let cleanup_window = window.clone();
        let handler = Closure::<dyn Fn()>::new(move || {
            if menu_open.get_untracked() {
                menu_open.set(false);
            }
        });
        let _ = window.add_event_listener_with_callback("scroll", handler.as_ref().unchecked_ref());
        let cleanup_window = SendWrapper::new(cleanup_window);
        let handler = SendWrapper::new(handler);
        on_cleanup(move || {
            let _ = cleanup_window
                .remove_event_listener_with_callback("scroll", handler.as_ref().unchecked_ref());
        });
    });

    let nav_link_class = "nav-link-animated text-sm font-display tracking-wide text-text-secondary hover:text-text-primary transition-colors uppercase";
    let mobile_link_class = "mobile-link-animated block text-base font-display tracking-wide text-text-secondary hover:text-text-primary transition-colors uppercase py-2";

    view! {
        <nav class="fixed top-0 left-0 right-0 z-[100] bg-abyss/80 backdrop-blur-sm border-b border-border-subtle">
            <div class="max-w-7xl mx-auto px-4 sm:px-6 flex items-center justify-between h-14">
                <a
                    href="/"
                    class="nav-brand-ambient flex items-center gap-2 font-display text-sm text-gold tracking-wider hover:text-gold-light transition-colors"
                >
                    "SEQUOIA"
                </a>

                // Desktop links
                <div class="hidden md:flex items-center gap-4 sm:gap-5">
                    <a href="#services" class=nav_link_class>"Services"</a>
                    <a
                        href="https://wiki.seqwawa.com"
                        target="_blank"
                        rel="noopener"
                        class=nav_link_class
                    >
                        "Guides"
                    </a>
                    <a href="#members" class=nav_link_class>"Members"</a>
                    <a href="#join" class=nav_link_class>"Join"</a>
                    <a
                        href="https://map.seqwawa.com"
                        target="_blank"
                        rel="noopener"
                        class="nav-link-animated text-sm font-display tracking-wide text-gold/80 hover:text-gold transition-colors uppercase"
                    >
                        "Map"
                    </a>
                </div>

                // Hamburger button (mobile only)
                <button
                    class="md:hidden flex flex-col items-center justify-center w-10 h-10 gap-1.5 text-text-secondary hover:text-text-primary transition-colors"
                    on:click=toggle
                    aria-label="Toggle menu"
                    aria-expanded=move || menu_open.get().to_string()
                >
                    <span class=move || format!(
                        "block w-5 h-0.5 bg-current transition-all duration-200 {}",
                        if menu_open.get() { "translate-y-[4px] rotate-45" } else { "" }
                    ) />
                    <span class=move || format!(
                        "block w-5 h-0.5 bg-current transition-all duration-200 {}",
                        if menu_open.get() { "opacity-0" } else { "" }
                    ) />
                    <span class=move || format!(
                        "block w-5 h-0.5 bg-current transition-all duration-200 {}",
                        if menu_open.get() { "-translate-y-[4px] -rotate-45" } else { "" }
                    ) />
                </button>
            </div>

            // Mobile dropdown
            <Show when=move || menu_open.get()>
                <div class="md:hidden bg-abyss/95 backdrop-blur-md border-b border-border-subtle mobile-menu-enter">
                    <div class="px-6 py-4 flex flex-col gap-1">
                        <a href="#services" class=mobile_link_class on:click=move |_| close_menu()>"Services"</a>
                        <a
                            href="https://wiki.seqwawa.com"
                            target="_blank"
                            rel="noopener"
                            class=mobile_link_class
                            on:click=move |_| close_menu()
                        >
                            "Guides"
                        </a>
                        <a href="#members" class=mobile_link_class on:click=move |_| close_menu()>"Members"</a>
                        <a href="#join" class=mobile_link_class on:click=move |_| close_menu()>"Join"</a>
                        <a
                            href="https://map.seqwawa.com"
                            target="_blank"
                            rel="noopener"
                            class="mobile-link-animated block text-base font-display tracking-wide text-gold/80 hover:text-gold transition-colors uppercase py-2"
                            on:click=move |_| close_menu()
                        >
                            "Map"
                        </a>
                    </div>
                </div>
            </Show>
        </nav>
    }
}
