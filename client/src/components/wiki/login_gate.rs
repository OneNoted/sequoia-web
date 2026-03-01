use leptos::prelude::*;

use crate::api::auth::login_url;

#[component]
pub fn LoginGate() -> impl IntoView {
    let dev_logging_in = RwSignal::new(false);

    let on_dev_login = move |_| {
        dev_logging_in.set(true);
        leptos::task::spawn_local(async move {
            let resp = gloo_net::http::Request::post("/api/auth/dev-login")
                .send()
                .await;
            match resp {
                Ok(r) if r.ok() => {
                    // Cookie is set — reload to pick up the session
                    if let Some(w) = web_sys::window() {
                        let _ = w.location().set_href("/guides");
                    }
                }
                _ => {
                    dev_logging_in.set(false);
                }
            }
        });
    };

    view! {
        <div class="flex items-center justify-center min-h-[80vh] px-4">
            <div class="login-gate-card relative bg-surface rounded-lg border border-gold/20 p-8 sm:p-10 max-w-sm w-full text-center animate-scale-in">
                // Glow effect
                <div class="absolute inset-0 rounded-lg animate-gold-glow pointer-events-none" />

                <div class="relative z-10">
                    // Icon
                    <div class="w-14 h-14 mx-auto mb-5 rounded-full bg-gold/10 flex items-center justify-center">
                        <svg class="w-7 h-7 text-gold" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.5">
                            <path stroke-linecap="round" stroke-linejoin="round" d="M12 6.042A8.967 8.967 0 006 3.75c-1.052 0-2.062.18-3 .512v14.25A8.987 8.987 0 016 18c2.305 0 4.408.867 6 2.292m0-14.25a8.966 8.966 0 016-2.292c1.052 0 2.062.18 3 .512v14.25A8.987 8.987 0 0018 18a8.967 8.967 0 00-6 2.292m0-14.25v14.25" />
                        </svg>
                    </div>

                    <h2 class="font-display text-lg text-gold-gradient tracking-wide mb-2">
                        "Sequoia Guides"
                    </h2>
                    <p class="text-sm text-text-secondary leading-relaxed mb-6">
                        "Guild knowledge base for class builds, raid strategies, and more. Log in with Discord to access."
                    </p>

                    <div class="flex flex-col gap-2">
                        <a
                            href=login_url()
                            rel="external"
                            class="inline-flex items-center justify-center gap-2 px-5 py-2.5 rounded-lg font-display text-sm tracking-wide text-white transition-all hover:brightness-110"
                            style="background: #5865F2"
                        >
                            // Discord icon
                            <svg class="w-4 h-4" fill="currentColor" viewBox="0 0 24 24">
                                <path d="M20.317 4.37a19.791 19.791 0 00-4.885-1.515.074.074 0 00-.079.037c-.21.375-.444.864-.608 1.25a18.27 18.27 0 00-5.487 0 12.64 12.64 0 00-.617-1.25.077.077 0 00-.079-.037A19.736 19.736 0 003.677 4.37a.07.07 0 00-.032.027C.533 9.046-.32 13.58.099 18.057a.082.082 0 00.031.057 19.9 19.9 0 005.993 3.03.078.078 0 00.084-.028 14.09 14.09 0 001.226-1.994.076.076 0 00-.041-.106 13.107 13.107 0 01-1.872-.892.077.077 0 01-.008-.128 10.2 10.2 0 00.372-.292.074.074 0 01.077-.01c3.928 1.793 8.18 1.793 12.062 0a.074.074 0 01.078.01c.12.098.246.198.373.292a.077.077 0 01-.006.127 12.299 12.299 0 01-1.873.892.077.077 0 00-.041.107c.36.698.772 1.362 1.225 1.993a.076.076 0 00.084.028 19.839 19.839 0 006.002-3.03.077.077 0 00.032-.054c.5-5.177-.838-9.674-3.549-13.66a.061.061 0 00-.031-.03zM8.02 15.33c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.956-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.956 2.418-2.157 2.418zm7.975 0c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.955-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.946 2.418-2.157 2.418z" />
                            </svg>
                            "Login with Discord"
                        </a>

                        // Dev login — uses fetch so Trunk proxy handles it
                        <button
                            class="inline-flex items-center justify-center gap-2 px-5 py-2 rounded-lg font-display text-xs tracking-wide text-text-dim border border-border-subtle hover:text-text-secondary hover:border-border-accent transition-colors disabled:opacity-50"
                            disabled=move || dev_logging_in.get()
                            on:click=on_dev_login
                        >
                            {move || if dev_logging_in.get() { "Logging in..." } else { "Dev Login (no OAuth)" }}
                        </button>
                    </div>
                </div>
            </div>
        </div>
    }
}
