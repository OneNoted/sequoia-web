use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::{use_navigate, use_params_map};

use crate::api::wiki::fetch_article;
use crate::app::CurrentUser;
use crate::components::wiki::article_editor::ArticleEditor;
use crate::components::wiki::login_gate::LoginGate;
use crate::components::wiki::markdown::render_markdown;
use crate::components::wiki::sidebar::CATEGORIES;

/// Article page — shown at /guides/:slug
#[component]
pub fn WikiArticlePage() -> impl IntoView {
    let user_ctx = expect_context::<CurrentUser>();
    let params = use_params_map();

    view! {
        <div class="pt-14 min-h-screen">
            <Suspense fallback=|| view! {
                <div class="flex items-center justify-center min-h-[60vh]">
                    <div class="text-text-dim text-sm animate-fade-in">"Loading..."</div>
                </div>
            }>
                {move || {
                    let slug = params.read().get("slug").unwrap_or_default();
                    Suspend::new(async move {
                        let user_result = user_ctx.0.await;
                        match user_result {
                            Ok(Some(user)) => {
                                view! { <ArticleContent slug=slug can_edit=user.can_edit /> }.into_any()
                            }
                            _ => {
                                view! { <LoginGate /> }.into_any()
                            }
                        }
                    })
                }}
            </Suspense>
        </div>
    }
}

#[component]
fn ArticleContent(slug: String, can_edit: bool) -> impl IntoView {
    let slug_for_fetch = slug.clone();
    let article = LocalResource::new(move || {
        let s = slug_for_fetch.clone();
        async move { fetch_article(&s).await }
    });

    let editing = RwSignal::new(false);
    let navigate = use_navigate();

    view! {
        <Suspense fallback=|| view! {
            <div class="text-text-dim text-sm p-8">"Loading article..."</div>
        }>
            {move || {
                let slug = slug.clone();
                let nav = navigate.clone();
                Suspend::new(async move {
                    let result = article.await;
                    match result {
                        Ok(article) => {
                            let cat_color = CATEGORIES.iter()
                                .find(|(s, _, _)| *s == article.category)
                                .map(|(_, _, c)| *c)
                                .unwrap_or("#9a9590");
                            let cat_label = CATEGORIES.iter()
                                .find(|(s, _, _)| *s == article.category)
                                .map(|(_, l, _)| *l)
                                .unwrap_or("General");

                            let rendered_html = render_markdown(&article.content);
                            let slug_for_editor = slug.clone();
                            let title = article.title.clone();
                            let author_name = article.author_name.clone();
                            let created = crate::utils::format::format_date_short(&article.created_at);

                            view! {
                                <div class="max-w-4xl mx-auto p-6 sm:p-8">
                                    // Breadcrumb
                                    <nav class="flex items-center gap-1.5 text-xs text-text-dim mb-6">
                                        <A href="/guides" attr:class="hover:text-text-secondary transition-colors">
                                            "Guides"
                                        </A>
                                        <span>"/"</span>
                                        <span style=format!("color: {cat_color}")>{cat_label}</span>
                                        <span>"/"</span>
                                    </nav>

                                    // Article header
                                    <header class="mb-8">
                                        <h1 class="font-display text-2xl sm:text-3xl text-gold-gradient tracking-wide mb-3">
                                            {title}
                                        </h1>
                                        <div class="flex items-center gap-3 text-xs text-text-dim">
                                            <span>{author_name}</span>
                                            <span class="text-border-subtle">"|"</span>
                                            <span>{created}</span>
                                            {can_edit.then(|| {
                                                view! {
                                                    <button
                                                        class="ml-auto px-2 py-1 text-gold/70 hover:text-gold border border-gold/20 hover:border-gold/40 rounded text-xs font-display tracking-wide transition-colors uppercase"
                                                        on:click=move |_| editing.set(true)
                                                    >
                                                        "Edit"
                                                    </button>
                                                }
                                            })}
                                        </div>
                                    </header>

                                    <div class="divider-gold mb-8" />

                                    // Content
                                    <div
                                        class="wiki-content"
                                        inner_html=rendered_html
                                    />

                                    // Editor overlay
                                    <Show when=move || editing.get()>
                                        {
                                            let slug_c = slug_for_editor.clone();
                                            let nav_c = nav.clone();
                                            view! {
                                                <ArticleEditor
                                                    slug=Some(slug_c.clone())
                                                    on_close=move || editing.set(false)
                                                    on_save=move |new_slug: String| {
                                                        editing.set(false);
                                                        nav_c(&format!("/guides/{new_slug}"), Default::default());
                                                    }
                                                />
                                            }
                                        }
                                    </Show>
                                </div>
                            }.into_any()
                        }
                        Err(e) => {
                            view! {
                                <div class="max-w-4xl mx-auto p-8">
                                    <p class="text-nether text-sm">{format!("Error: {e}")}</p>
                                    <A href="/guides" attr:class="text-gold text-sm mt-4 inline-block hover:underline">
                                        "Back to Guides"
                                    </A>
                                </div>
                            }.into_any()
                        }
                    }
                })
            }}
        </Suspense>
    }
}
