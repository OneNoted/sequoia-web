use leptos::prelude::*;
use sequoia_home_shared::{CreateArticleRequest, UpdateArticleRequest};

use crate::api::wiki::{create_article, fetch_article, update_article};
use crate::components::wiki::markdown::render_markdown;
use crate::components::wiki::sidebar::CATEGORIES;

#[component]
pub fn ArticleEditor(
    slug: Option<String>,
    on_close: impl Fn() + 'static + Clone,
    on_save: impl Fn(String) + 'static + Clone,
) -> impl IntoView {
    let title = RwSignal::new(String::new());
    let content = RwSignal::new(String::new());
    let category = RwSignal::new("class-builds".to_string());
    let saving = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let is_edit = slug.is_some();

    // Load existing article data if editing
    if let Some(slug) = slug.clone() {
        leptos::task::spawn_local(async move {
            if let Ok(article) = fetch_article(&slug).await {
                title.set(article.title);
                content.set(article.content);
                category.set(article.category);
            }
        });
    }

    let on_close_save = on_close.clone();
    let slug_for_save = slug.clone();
    let on_save_cb = on_save.clone();

    let handle_save = move |_| {
        saving.set(true);
        error.set(None);

        let t = title.get_untracked();
        let c = content.get_untracked();
        let cat = category.get_untracked();
        let slug = slug_for_save.clone();
        let on_save = on_save_cb.clone();

        leptos::task::spawn_local(async move {
            let result = if let Some(slug) = slug {
                update_article(
                    &slug,
                    &UpdateArticleRequest {
                        title: Some(t),
                        content: Some(c),
                        category: Some(cat),
                    },
                )
                .await
            } else {
                create_article(&CreateArticleRequest {
                    title: t,
                    content: c,
                    category: cat,
                })
                .await
            };

            match result {
                Ok(article) => on_save(article.slug),
                Err(e) => {
                    error.set(Some(e));
                    saving.set(false);
                }
            }
        });
    };

    view! {
        <div class="fixed inset-0 z-[200] bg-abyss/95 backdrop-blur-sm flex flex-col">
            // Top bar
            <div class="flex items-center justify-between px-4 py-3 border-b border-border-subtle bg-deep">
                <div class="flex items-center gap-3">
                    <h2 class="font-display text-sm text-gold tracking-wide">
                        {if is_edit { "Edit Article" } else { "New Article" }}
                    </h2>

                    // Title input
                    <input
                        type="text"
                        placeholder="Article title..."
                        class="bg-surface border border-border-subtle rounded px-3 py-1 text-sm text-text-primary w-64 focus:border-gold/40 focus:outline-none transition-colors"
                        prop:value=move || title.get()
                        on:input=move |ev| title.set(event_target_value(&ev))
                    />

                    // Category selector
                    <select
                        class="bg-surface border border-border-subtle rounded px-2 py-1 text-sm text-text-primary focus:border-gold/40 focus:outline-none transition-colors"
                        on:change=move |ev| category.set(event_target_value(&ev))
                    >
                        {CATEGORIES.iter().map(|(slug, label, _)| {
                            let slug = slug.to_string();
                            let selected = category.get_untracked() == slug;
                            view! {
                                <option value=slug.clone() selected=selected>{*label}</option>
                            }
                        }).collect::<Vec<_>>()}
                    </select>
                </div>

                <div class="flex items-center gap-2">
                    {move || error.get().map(|e| view! {
                        <span class="text-nether text-xs">{e}</span>
                    })}

                    <button
                        class="px-3 py-1 text-xs text-text-secondary hover:text-text-primary border border-border-subtle rounded transition-colors"
                        on:click={
                            let on_close = on_close_save.clone();
                            move |_| on_close()
                        }
                    >
                        "Cancel"
                    </button>
                    <button
                        class="px-3 py-1 text-xs font-display text-abyss bg-gold hover:bg-gold-light rounded transition-colors tracking-wide disabled:opacity-50"
                        disabled=move || saving.get()
                        on:click=handle_save
                    >
                        {move || if saving.get() { "Saving..." } else { "Save" }}
                    </button>
                </div>
            </div>

            // Split pane: editor | preview
            <div class="flex flex-1 overflow-hidden">
                // Editor
                <div class="flex-1 flex flex-col border-r border-border-subtle">
                    <textarea
                        class="flex-1 bg-deep text-text-primary font-mono text-sm p-4 resize-none focus:outline-none leading-relaxed"
                        placeholder="Write your article in Markdown..."
                        prop:value=move || content.get()
                        on:input=move |ev| content.set(event_target_value(&ev))
                    />
                </div>

                // Preview
                <div class="flex-1 overflow-y-auto bg-surface p-6">
                    <div class="text-xs text-text-dim font-display tracking-wider uppercase mb-4">
                        "Preview"
                    </div>
                    <div
                        class="wiki-content"
                        inner_html=move || render_markdown(&content.get())
                    />
                </div>
            </div>
        </div>
    }
}
