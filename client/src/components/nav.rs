use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::use_location;

use crate::api::auth::{login_url, logout};
use crate::app::CurrentUser;

#[component]
pub fn Nav() -> impl IntoView {
    let location = use_location();
    let is_subpage = Memo::new(move |_| {
        let path = location.pathname.get();
        path.starts_with("/guides")
            || path.starts_with("/wiki")
            || path.starts_with("/items")
            || path.starts_with("/builder")
            || path.starts_with("/crafter")
            || path.starts_with("/compare")
    });

    let user_ctx = expect_context::<CurrentUser>();

    let on_logout = move |_| {
        leptos::task::spawn_local(async move {
            let _ = logout().await;
            // Reload to clear state
            if let Some(w) = web_sys::window() {
                let _ = w.location().set_href("/");
            }
        });
    };

    view! {
        <nav class=move || {
            let base = "fixed top-0 left-0 right-0 z-[100] transition-colors duration-300";
            if is_subpage.get() {
                format!("{base} bg-abyss/95 backdrop-blur-sm border-b border-border-subtle")
            } else {
                format!("{base} bg-transparent")
            }
        }>
            <div class="max-w-7xl mx-auto px-4 sm:px-6 flex items-center justify-between h-14">
                // Logo / brand
                <A href="/" attr:class="flex items-center gap-2 font-display text-sm text-gold tracking-wider hover:text-gold-light transition-colors">
                    "SEQUOIA"
                </A>

                // Nav links + user
                <div class="flex items-center gap-4">
                    <A href="/" attr:class="text-xs font-display tracking-wide text-text-secondary hover:text-text-primary transition-colors uppercase">
                        "Home"
                    </A>
                    <A href="/guides" attr:class="text-xs font-display tracking-wide text-text-secondary hover:text-text-primary transition-colors uppercase">
                        "Guides"
                    </A>
                    <A href="/items" attr:class="text-xs font-display tracking-wide text-text-secondary hover:text-text-primary transition-colors uppercase">
                        "Items"
                    </A>
                    <A href="/builder" attr:class="text-xs font-display tracking-wide text-text-secondary hover:text-text-primary transition-colors uppercase">
                        "Builder"
                    </A>
                    <A href="/crafter" attr:class="text-xs font-display tracking-wide text-text-secondary hover:text-text-primary transition-colors uppercase">
                        "Crafter"
                    </A>
                    <A href="/compare" attr:class="text-xs font-display tracking-wide text-text-secondary hover:text-text-primary transition-colors uppercase">
                        "Compare"
                    </A>

                    // User area
                    <Suspense fallback=|| ()>
                        {move || Suspend::new(async move {
                            let user_result = user_ctx.0.await;
                            match user_result {
                                Ok(Some(user)) => {
                                    view! {
                                        <div class="flex items-center gap-2 ml-2">
                                            {user.avatar_url.map(|url| view! {
                                                <img
                                                    src=url
                                                    alt="avatar"
                                                    class="w-6 h-6 rounded-full border border-border-subtle"
                                                />
                                            })}
                                            <span class="text-xs text-text-secondary hidden sm:inline">
                                                {user.username.clone()}
                                            </span>
                                            <button
                                                on:click=on_logout
                                                class="text-xs text-text-dim hover:text-nether transition-colors ml-1"
                                            >
                                                "Logout"
                                            </button>
                                        </div>
                                    }.into_any()
                                }
                                _ => {
                                    view! {
                                        <a
                                            href=login_url()
                                            rel="external"
                                            class="text-xs font-display tracking-wide text-gold/70 hover:text-gold transition-colors uppercase ml-2"
                                        >
                                            "Login"
                                        </a>
                                    }.into_any()
                                }
                            }
                        })}
                    </Suspense>
                </div>
            </div>
        </nav>
    }
}
