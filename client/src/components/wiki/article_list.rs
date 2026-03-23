use leptos::prelude::*;
use leptos_router::hooks::use_navigate;

use crate::api::wiki::fetch_articles;
use crate::components::wiki::sidebar::CATEGORIES;

#[component]
pub fn ArticleList(
    active_category: RwSignal<Option<String>>,
    search_query: RwSignal<String>,
    can_edit: bool,
) -> impl IntoView {
    let articles = LocalResource::new(move || {
        let cat = active_category.get();
        async move { fetch_articles(cat).await }
    });

    let navigate = use_navigate();
    let show_editor = RwSignal::new(false);

    view! {
        <div>
            // Header
            <div class="flex items-center justify-between mb-6">
                <h1 class="font-display text-xl sm:text-2xl text-gold-gradient tracking-wide">
                    {move || {
                        match active_category.get() {
                            Some(cat) => CATEGORIES.iter()
                                .find(|(s, _, _)| *s == cat)
                                .map(|(_, l, _)| l.to_string())
                                .unwrap_or_else(|| "Articles".to_string()),
                            None => "All Articles".to_string(),
                        }
                    }}
                </h1>

                {can_edit.then(|| view! {
                    <button
                        class="px-3 py-1.5 bg-gold/10 text-gold text-xs font-display tracking-wide rounded border border-gold/30 hover:bg-gold/20 transition-colors uppercase"
                        on:click=move |_| show_editor.set(true)
                    >
                        "+ New Article"
                    </button>
                })}
            </div>

            // Editor modal
            <Show when=move || show_editor.get()>
                {
                    let nav = navigate.clone();
                    view! {
                                <crate::components::wiki::article_editor::ArticleEditor
                            slug=None
                            on_close=move || show_editor.set(false)
                            on_save=move |slug: String| {
                                show_editor.set(false);
                                nav(&format!("/guides/{slug}"), Default::default());
                            }
                        />
                    }
                }
            </Show>

            // Article grid
            <Suspense fallback=|| view! {
                <div class="text-text-dim text-sm">"Loading articles..."</div>
            }>
                {move || Suspend::new(async move {
                    let result = articles.await;
                    let query = search_query.get().to_lowercase();

                    match result {
                        Ok(mut list) => {
                            if !query.is_empty() {
                                list.retain(|a| a.title.to_lowercase().contains(&query));
                            }

                            if list.is_empty() {
                                return view! {
                                    <p class="text-text-secondary text-sm py-8 text-center">
                                        "No articles yet. Be the first to contribute!"
                                    </p>
                                }.into_any();
                            }

                            let navigate = use_navigate();
                            view! {
                                <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
                                    {list.into_iter().map(|article| {
                                        let slug = article.slug.clone();
                                        let nav = navigate.clone();
                                        let cat_color = CATEGORIES.iter()
                                            .find(|(s, _, _)| *s == article.category)
                                            .map(|(_, _, c)| *c)
                                            .unwrap_or("#9a9590");
                                        let cat_label = CATEGORIES.iter()
                                            .find(|(s, _, _)| *s == article.category)
                                            .map(|(_, l, _)| *l)
                                            .unwrap_or("General");

                                        let title = article.title.clone();
                                        let author_name = article.author_name.clone();
                                        let updated = crate::utils::format::format_date_short(&article.updated_at);

                                        view! {
                                            <div
                                                class="bg-surface rounded-lg border border-border-subtle p-4 card-hover cursor-pointer"
                                                on:click=move |_| {
                                                    nav(&format!("/guides/{slug}"), Default::default());
                                                }
                                            >
                                                <div>
                                                    // Category badge
                                                    <span
                                                        class="inline-block text-[0.65rem] font-display tracking-wider uppercase px-1.5 py-0.5 rounded mb-2"
                                                        style=format!("color: {cat_color}; background: {cat_color}15; border: 1px solid {cat_color}30")
                                                    >
                                                        {cat_label}
                                                    </span>

                                                    <h3 class="font-display text-sm text-text-primary tracking-wide mb-2 line-clamp-2">
                                                        {title}
                                                    </h3>
                                                </div>

                                                // Author + date
                                                <div class="flex items-center gap-2 mt-auto">
                                                    {article.author_avatar.as_ref().map(|url| view! {
                                                        <img
                                                            src=url.clone()
                                                            alt="avatar"
                                                            class="w-4 h-4 rounded-full"
                                                        />
                                                    })}
                                                    <span class="text-xs text-text-dim">
                                                        {author_name}
                                                    </span>
                                                    <span class="text-xs text-text-dim ml-auto">
                                                        {updated}
                                                    </span>
                                                </div>
                                            </div>
                                        }
                                    }).collect::<Vec<_>>()}
                                </div>
                            }.into_any()
                        }
                        Err(e) => {
                            view! {
                                <p class="text-nether text-sm">{format!("Error: {e}")}</p>
                            }.into_any()
                        }
                    }
                })}
            </Suspense>
        </div>
    }
}
