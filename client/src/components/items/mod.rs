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
            // Atmospheric background glow
            <div class="pointer-events-none fixed inset-0 z-0"
                style="background: radial-gradient(ellipse 60% 30% at 50% 0%, rgba(245,197,66,0.025) 0%, transparent 70%)"
            ></div>

            <div class="relative z-10 max-w-7xl mx-auto px-4 sm:px-6 py-8">
                // Header
                <div class="mb-8">
                    <div class="flex items-center gap-4 mb-1">
                        <div class="h-px flex-1 max-w-16 bg-gradient-to-r from-transparent to-gold/20"></div>
                        <h1 class="font-display text-xl sm:text-2xl text-gold-gradient tracking-widest">
                            "GAME DATABASE"
                        </h1>
                        <div class="h-px flex-1 max-w-16 bg-gradient-to-l from-transparent to-gold/20"></div>
                    </div>
                    <p class="text-center text-xs text-text-dim tracking-wide">
                        "Browse Wynncraft items and raid aspect pools"
                    </p>
                </div>

                // Tab bar
                <div class="relative flex gap-0 mb-8 border-b border-border-subtle">
                    <button
                        class=move || {
                            let base = "relative px-6 py-3 text-xs font-display tracking-widest uppercase transition-colors duration-200";
                            if active_tab.get() == "items" {
                                format!("{base} text-gold")
                            } else {
                                format!("{base} text-text-dim hover:text-text-secondary")
                            }
                        }
                        on:click=move |_| active_tab.set("items")
                    >
                        "Items"
                        <Show when=move || active_tab.get() == "items">
                            <div class="absolute bottom-0 left-2 right-2 h-[2px] bg-gradient-to-r from-transparent via-gold to-transparent"></div>
                        </Show>
                    </button>
                    <button
                        class=move || {
                            let base = "relative px-6 py-3 text-xs font-display tracking-widest uppercase transition-colors duration-200";
                            if active_tab.get() == "aspects" {
                                format!("{base} text-gold")
                            } else {
                                format!("{base} text-text-dim hover:text-text-secondary")
                            }
                        }
                        on:click=move |_| active_tab.set("aspects")
                    >
                        "Aspects"
                        <Show when=move || active_tab.get() == "aspects">
                            <div class="absolute bottom-0 left-2 right-2 h-[2px] bg-gradient-to-r from-transparent via-gold to-transparent"></div>
                        </Show>
                    </button>
                </div>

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
    let results =
        RwSignal::new(None::<Result<Vec<sequoia_home_shared::items::WynnItemSummary>, String>>);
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

            // Loading state — skeleton cards
            <Show when=move || loading.get()>
                <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3 animate-fade-in">
                    {(0..6).map(|_| view! {
                        <div class="item-skeleton h-16"></div>
                    }).collect::<Vec<_>>()}
                </div>
            </Show>

            // Results
            {move || {
                let res = results.get();
                match res {
                    None => {
                        view! {
                            <div class="flex flex-col items-center py-16 animate-fade-in">
                                <div class="text-2xl mb-3 opacity-20 font-display">"?"</div>
                                <p class="text-text-dim text-sm">
                                    "Search for items using the filters above"
                                </p>
                            </div>
                        }.into_any()
                    }
                    Some(Ok(items)) if items.is_empty() => {
                        view! {
                            <div class="flex flex-col items-center py-16 animate-fade-in">
                                <div class="text-2xl mb-3 opacity-20 font-display">"0"</div>
                                <p class="text-text-secondary text-sm">
                                    "No items found matching your search"
                                </p>
                            </div>
                        }.into_any()
                    }
                    Some(Ok(items)) => {
                        let count = items.len();
                        view! {
                            <div class="animate-fade-in">
                                <div class="flex items-center gap-3 mb-4">
                                    <span class="text-xs font-mono text-text-dim">
                                        {format!("{count} result{}", if count == 1 { "" } else { "s" })}
                                    </span>
                                    <div class="h-px flex-1 bg-border-subtle"></div>
                                </div>
                                <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3">
                                    {items.into_iter().map(|item| {
                                        view! { <ItemCard item=item /> }
                                    }).collect::<Vec<_>>()}
                                </div>
                            </div>
                        }.into_any()
                    }
                    Some(Err(e)) => {
                        view! {
                            <div class="flex items-center gap-2 py-4 px-4 bg-nether/5 border border-nether/20 rounded-lg animate-fade-in">
                                <span class="text-nether text-sm font-mono">"!"</span>
                                <p class="text-nether/80 text-sm">{format!("{e}")}</p>
                            </div>
                        }.into_any()
                    }
                }
            }}
        </div>
    }
}
