use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

/// Paged carousel with hidden scrollbar, nav arrows, and page dots.
#[component]
pub fn ScrollGallery(children: Children) -> impl IntoView {
    let container_ref = NodeRef::<leptos::html::Div>::new();
    let current_page = RwSignal::new(0usize);
    let total_pages = RwSignal::new(1usize);

    // Track scroll position → update current page and total pages
    Effect::new(move |_| {
        let Some(el) = container_ref.get() else {
            return;
        };
        let el: web_sys::HtmlElement = (*el).clone().into();

        let update = {
            let el = el.clone();
            move || {
                let client_w = el.client_width() as f64;
                let scroll_w = el.scroll_width() as f64;
                let scroll_l = el.scroll_left() as f64;

                if client_w > 0.0 {
                    let pages = ((scroll_w / client_w).ceil() as usize).max(1);
                    total_pages.set(pages);
                    let page =
                        ((scroll_l / client_w).round() as usize).min(pages.saturating_sub(1));
                    current_page.set(page);
                }
            }
        };

        update();

        let update_clone = update.clone();
        let callback = Closure::<dyn Fn()>::new(move || update_clone());
        el.add_event_listener_with_callback("scroll", callback.as_ref().unchecked_ref())
            .ok();
        callback.forget();
    });

    let scroll_to_page = move |page: usize| {
        let Some(el) = container_ref.get() else {
            return;
        };
        let el: web_sys::Element = (*el).clone().into();
        let client_w = el.client_width() as f64;
        let target = page as f64 * client_w;

        let opts = web_sys::ScrollToOptions::new();
        opts.set_left(target);
        opts.set_behavior(web_sys::ScrollBehavior::Smooth);
        el.scroll_to_with_scroll_to_options(&opts);
    };

    let go_prev = move |_| {
        let p = current_page.get();
        if p > 0 {
            scroll_to_page(p - 1);
        }
    };

    let go_next = move |_| {
        let p = current_page.get();
        if p + 1 < total_pages.get() {
            scroll_to_page(p + 1);
        }
    };

    view! {
        <div class="relative group/gallery">
            // Left fade
            <div class="absolute left-0 top-0 bottom-0 w-8 bg-gradient-to-r from-abyss to-transparent z-10 pointer-events-none" />
            // Right fade
            <div class="absolute right-0 top-0 bottom-0 w-8 bg-gradient-to-l from-abyss to-transparent z-10 pointer-events-none" />

            // Left arrow
            <button
                class=move || format!(
                    "gallery-nav gallery-nav-left {}",
                    if current_page.get() > 0 { "opacity-60 hover:opacity-100" } else { "opacity-0 pointer-events-none" }
                )
                on:click=go_prev
                aria-label="Previous page"
            >
                <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class="w-5 h-5">
                    <polyline points="15 18 9 12 15 6" />
                </svg>
            </button>

            // Right arrow
            <button
                class=move || format!(
                    "gallery-nav gallery-nav-right {}",
                    if current_page.get() + 1 < total_pages.get() { "opacity-60 hover:opacity-100" } else { "opacity-0 pointer-events-none" }
                )
                on:click=go_next
                aria-label="Next page"
            >
                <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class="w-5 h-5">
                    <polyline points="9 18 15 12 9 6" />
                </svg>
            </button>

            <div node_ref=container_ref class="carousel-track px-4">
                {children()}
            </div>

            // Page dots
            {move || {
                let total = total_pages.get();
                let current = current_page.get();
                (total > 1).then(|| view! {
                    <div class="flex justify-center gap-1.5 mt-3">
                        {(0..total).map(|i| {
                            let active = i == current;
                            view! {
                                <button
                                    class=if active { "carousel-dot carousel-dot-active" } else { "carousel-dot" }
                                    on:click=move |_| scroll_to_page(i)
                                    aria-label=format!("Page {}", i + 1)
                                />
                            }
                        }).collect::<Vec<_>>()}
                    </div>
                })
            }}
        </div>
    }
}
