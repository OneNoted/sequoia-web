pub mod article_editor;
pub mod article_list;
pub mod article_view;
pub mod login_gate;
pub mod markdown;
pub mod sidebar;

use leptos::prelude::*;

use crate::app::CurrentUser;

use self::article_list::ArticleList;
use self::login_gate::LoginGate;
use self::sidebar::WikiSidebar;

/// Guides index page — shown at /guides
#[component]
pub fn WikiIndex() -> impl IntoView {
    let user_ctx = expect_context::<CurrentUser>();
    let active_category = RwSignal::new(None::<String>);
    let search_query = RwSignal::new(String::new());

    view! {
        <div class="pt-14 min-h-screen">
            <Suspense fallback=|| view! {
                <div class="flex items-center justify-center min-h-[60vh]">
                    <div class="text-text-dim text-sm animate-fade-in">"Loading..."</div>
                </div>
            }>
                {move || Suspend::new(async move {
                    let user_result = user_ctx.0.await;
                    match user_result {
                        Ok(Some(user)) => {
                            let can_edit = user.can_edit;
                            view! {
                                <div class="flex min-h-[calc(100vh-3.5rem)]">
                                    <WikiSidebar
                                        active_category=active_category
                                        search_query=search_query
                                    />
                                    <div class="flex-1 p-6 sm:p-8 overflow-y-auto">
                                        <ArticleList
                                            active_category=active_category
                                            search_query=search_query
                                            can_edit=can_edit
                                        />
                                    </div>
                                </div>
                            }.into_any()
                        }
                        _ => {
                            view! { <LoginGate /> }.into_any()
                        }
                    }
                })}
            </Suspense>
        </div>
    }
}
