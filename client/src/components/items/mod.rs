pub mod aspect_list;
pub mod item_card;
pub mod item_filters;

use leptos::prelude::*;

use sequoia_home_shared::items::ItemSearchParams;

use crate::api::items::search_items;

use self::aspect_list::AspectList;
use self::item_card::ItemCard;
use self::item_filters::ItemFilters;

#[component]
pub fn ItemsPage() -> impl IntoView {
    let active_tab = RwSignal::new("items");

    view! {
        <div class="pt-14 min-h-screen">
            <div class="max-w-7xl mx-auto px-4 sm:px-6 py-8">
                // Header
                <div class="flex items-center gap-4 mb-6">
                    <h1 class="font-display text-xl sm:text-2xl text-gold-gradient tracking-wide">
                        "GAME DATABASE"
                    </h1>
                </div>

                // Tabs
                <div class="flex gap-1 mb-6">
                    <button
                        class=move || {
                            let base = "px-4 py-2 text-xs font-display tracking-wider uppercase rounded-t border border-b-0 transition-colors";
                            if active_tab.get() == "items" {
                                format!("{base} bg-surface text-gold border-border-accent")
                            } else {
                                format!("{base} bg-transparent text-text-dim border-transparent hover:text-text-secondary")
                            }
                        }
                        on:click=move |_| active_tab.set("items")
                    >
                        "Items"
                    </button>
                    <button
                        class=move || {
                            let base = "px-4 py-2 text-xs font-display tracking-wider uppercase rounded-t border border-b-0 transition-colors";
                            if active_tab.get() == "aspects" {
                                format!("{base} bg-surface text-gold border-border-accent")
                            } else {
                                format!("{base} bg-transparent text-text-dim border-transparent hover:text-text-secondary")
                            }
                        }
                        on:click=move |_| active_tab.set("aspects")
                    >
                        "Aspects"
                    </button>
                </div>

                // Divider
                <div class="divider-gold mb-6"></div>

                // Tab content
                <Show when=move || active_tab.get() == "items">
                    <ItemSearchPanel />
                </Show>
                <Show when=move || active_tab.get() == "aspects">
                    <AspectList />
                </Show>
            </div>
        </div>
    }
}

#[component]
fn ItemSearchPanel() -> impl IntoView {
    let search_text = RwSignal::new(String::new());
    let selected_type = RwSignal::new(None::<String>);
    let selected_sub_type = RwSignal::new(None::<String>);
    let selected_rarity = RwSignal::new(None::<String>);
    let level_min = RwSignal::new(None::<i32>);
    let level_max = RwSignal::new(None::<i32>);
    let results = RwSignal::new(None::<Result<Vec<sequoia_home_shared::items::WynnItemSummary>, String>>);
    let loading = RwSignal::new(false);

    let do_search = move || {
        let params = ItemSearchParams {
            name: {
                let t = search_text.get();
                if t.is_empty() { None } else { Some(t) }
            },
            item_type: selected_type.get(),
            sub_type: selected_sub_type.get(),
            rarity: selected_rarity.get(),
            level_min: level_min.get(),
            level_max: level_max.get(),
            limit: Some(100),
            offset: None,
        };

        loading.set(true);
        leptos::task::spawn_local(async move {
            let result = search_items(&params).await;
            results.set(Some(result));
            loading.set(false);
        });
    };

    view! {
        <div>
            <ItemFilters
                search_text=search_text
                selected_type=selected_type
                selected_sub_type=selected_sub_type
                selected_rarity=selected_rarity
                level_min=level_min
                level_max=level_max
                on_search=do_search
            />

            // Loading state
            <Show when=move || loading.get()>
                <div class="text-text-dim text-sm py-8 text-center animate-fade-in">
                    "Searching items..."
                </div>
            </Show>

            // Results
            {move || {
                let res = results.get();
                match res {
                    None => {
                        view! {
                            <p class="text-text-dim text-sm py-8 text-center">
                                "Search for items using the filters above."
                            </p>
                        }.into_any()
                    }
                    Some(Ok(items)) if items.is_empty() => {
                        view! {
                            <p class="text-text-secondary text-sm py-8 text-center">
                                "No items found matching your search."
                            </p>
                        }.into_any()
                    }
                    Some(Ok(items)) => {
                        view! {
                            <div class="mb-4">
                                <span class="text-xs text-text-dim">
                                    {format!("{} result{}", items.len(), if items.len() == 1 { "" } else { "s" })}
                                </span>
                            </div>
                            <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-4">
                                {items.into_iter().map(|item| {
                                    view! { <ItemCard item=item /> }
                                }).collect::<Vec<_>>()}
                            </div>
                        }.into_any()
                    }
                    Some(Err(e)) => {
                        view! {
                            <p class="text-nether text-sm py-4">{format!("Error: {e}")}</p>
                        }.into_any()
                    }
                }
            }}
        </div>
    }
}
