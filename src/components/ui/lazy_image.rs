use leptos::prelude::*;
use send_wrapper::SendWrapper;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

#[derive(Clone, Copy, PartialEq)]
enum LazyState {
    Pending,
    Loading,
    Loaded,
    Error,
}

#[component]
pub fn LazyImage(
    src: String,
    alt: String,
    #[prop(default = "w-14 h-14")] size_class: &'static str,
    #[prop(default = String::new())] fallback_initial: String,
    #[prop(default = "bg-border-subtle")] fallback_bg: &'static str,
    #[prop(default = false)] background_preload: bool,
) -> impl IntoView {
    let state = RwSignal::new(LazyState::Pending);
    let wrapper_ref = NodeRef::<leptos::html::Div>::new();
    let src_clone = src.clone();
    let src_for_background_preload = src.clone();

    // Set up IntersectionObserver to trigger loading when near viewport
    Effect::new(move |_| {
        let Some(el) = wrapper_ref.get() else { return };
        let el: web_sys::Element = (*el).clone().into();

        let state_sig = state;
        let callback = Closure::<dyn Fn(js_sys::Array, web_sys::IntersectionObserver)>::new(
            move |entries: js_sys::Array, observer: web_sys::IntersectionObserver| {
                for entry in entries.iter() {
                    if let Ok(entry) = entry.dyn_into::<web_sys::IntersectionObserverEntry>() {
                        if entry.is_intersecting() {
                            state_sig.set(LazyState::Loading);
                            observer.disconnect();
                        }
                    }
                }
            },
        );

        let opts = web_sys::IntersectionObserverInit::new();
        if background_preload {
            opts.set_root_margin("900px");
        } else {
            opts.set_root_margin("200px");
        }
        opts.set_threshold(&wasm_bindgen::JsValue::from_f64(0.0));

        let observer = web_sys::IntersectionObserver::new_with_options(
            callback.as_ref().unchecked_ref(),
            &opts,
        )
        .ok();
        if let Some(obs) = observer.as_ref() {
            obs.observe(&el);
        }
        let observer = SendWrapper::new(observer);
        let callback = SendWrapper::new(callback);

        on_cleanup(move || {
            if let Some(obs) = observer.as_ref() {
                obs.disconnect();
            }
            drop(callback);
        });
    });

    // For continuously auto-scrolling strips, start loading shortly after first paint
    // so cards outside the viewport are warm in cache before they scroll into view.
    Effect::new(move |_| {
        if !background_preload {
            return;
        }
        let Some(window) = web_sys::window() else {
            return;
        };

        let state_sig = state;
        let hash = src_for_background_preload.bytes().fold(0u32, |acc, byte| {
            acc.wrapping_mul(31).wrapping_add(byte as u32)
        });
        let delay_ms = 250 + (hash % 850) as i32;

        let preload_timeout = Closure::<dyn FnMut()>::new(move || {
            if state_sig.get_untracked() == LazyState::Pending {
                state_sig.set(LazyState::Loading);
            }
        });

        let timeout_id = window
            .set_timeout_with_callback_and_timeout_and_arguments_0(
                preload_timeout.as_ref().unchecked_ref(),
                delay_ms,
            )
            .ok();
        let preload_timeout = SendWrapper::new(preload_timeout);

        on_cleanup(move || {
            if let Some(id) = timeout_id {
                if let Some(window) = web_sys::window() {
                    window.clear_timeout_with_handle(id);
                }
            }
            drop(preload_timeout);
        });
    });

    let initial = if fallback_initial.is_empty() {
        "?".to_string()
    } else {
        fallback_initial
            .chars()
            .next()
            .unwrap_or('?')
            .to_uppercase()
            .to_string()
    };

    view! {
        <div node_ref=wrapper_ref class=format!("{size_class} relative flex-shrink-0")>
            {move || {
                let current = state.get();
                match current {
                    LazyState::Pending => view! {
                        <div class=format!("lazy-image-placeholder {size_class} rounded-sm") />
                    }.into_any(),
                    LazyState::Loading | LazyState::Loaded => {
                        let src = src_clone.clone();
                        let alt_text = alt.clone();
                        let on_load = move |_| state.set(LazyState::Loaded);
                        let on_error = move |_| state.set(LazyState::Error);
                        let opacity = if current == LazyState::Loaded { "opacity-100" } else { "opacity-0" };
                        let loading_mode = if background_preload { "eager" } else { "lazy" };
                        view! {
                            <div class="relative">
                                {(current == LazyState::Loading).then(|| view! {
                                    <div class=format!("lazy-image-placeholder {size_class} rounded-sm absolute inset-0") />
                                })}
                                <img
                                    src=src
                                    alt=alt_text
                                    class=format!("{size_class} rounded-sm drop-shadow-[0_2px_8px_rgba(0,0,0,0.4)] transition-opacity duration-300 {opacity}")
                                    style="image-rendering: pixelated;"
                                    loading=loading_mode
                                    decoding="async"
                                    on:load=on_load
                                    on:error=on_error
                                />
                            </div>
                        }.into_any()
                    }
                    LazyState::Error => {
                        let ch = initial.clone();
                        view! {
                            <div class=format!("lazy-image-fallback {size_class} rounded-sm {fallback_bg}")>
                                <span>{ch}</span>
                            </div>
                        }.into_any()
                    }
                }
            }}
        </div>
    }
}
