use std::cell::Cell;
use std::rc::Rc;

use leptos::prelude::*;
use send_wrapper::SendWrapper;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

use crate::app::LightboxIndex;

pub struct GalleryImage {
    pub src: &'static str,
    pub title: &'static str,
    pub description: &'static str,
}

/// Full-screen lightbox overlay with keyboard + swipe navigation.
#[component]
pub fn Lightbox(images: &'static [GalleryImage]) -> impl IntoView {
    let LightboxIndex(index_signal) = expect_context::<LightboxIndex>();

    let close = move |_| index_signal.set(None);

    let prev = move |_| {
        index_signal.update(|idx| {
            if let Some(i) = idx {
                *i = if *i == 0 { images.len() - 1 } else { *i - 1 };
            }
        });
    };

    let next = move |_| {
        index_signal.update(|idx| {
            if let Some(i) = idx {
                *i = (*i + 1) % images.len();
            }
        });
    };

    // Keyboard navigation + touch swipe
    Effect::new(move |_| {
        let Some(_) = index_signal.get() else { return };
        let Some(window) = web_sys::window() else {
            return;
        };

        let index_sig = index_signal;
        let img_len = images.len();
        let cleanup_window = window.clone();

        // Keyboard handler
        let handler = Closure::<dyn Fn(web_sys::KeyboardEvent)>::new(
            move |e: web_sys::KeyboardEvent| match e.key().as_str() {
                "Escape" => index_sig.set(None),
                "ArrowLeft" => index_sig.update(|idx| {
                    if let Some(i) = idx {
                        *i = if *i == 0 { img_len - 1 } else { *i - 1 };
                    }
                }),
                "ArrowRight" => index_sig.update(|idx| {
                    if let Some(i) = idx {
                        *i = (*i + 1) % img_len;
                    }
                }),
                _ => {}
            },
        );
        let _ =
            window.add_event_listener_with_callback("keydown", handler.as_ref().unchecked_ref());

        // Touch swipe handler
        let touch_start_x: Rc<Cell<f64>> = Rc::new(Cell::new(0.0));
        let touch_start_x2 = touch_start_x.clone();

        let on_touchstart =
            Closure::<dyn Fn(web_sys::TouchEvent)>::new(move |e: web_sys::TouchEvent| {
                if let Some(touch) = e.touches().get(0) {
                    touch_start_x.set(touch.client_x() as f64);
                }
            });

        let on_touchend =
            Closure::<dyn Fn(web_sys::TouchEvent)>::new(move |e: web_sys::TouchEvent| {
                if let Some(touch) = e.changed_touches().get(0) {
                    let dx = touch.client_x() as f64 - touch_start_x2.get();
                    if dx.abs() > 50.0 {
                        if dx > 0.0 {
                            // Swipe right → previous
                            index_sig.update(|idx| {
                                if let Some(i) = idx {
                                    *i = if *i == 0 { img_len - 1 } else { *i - 1 };
                                }
                            });
                        } else {
                            // Swipe left → next
                            index_sig.update(|idx| {
                                if let Some(i) = idx {
                                    *i = (*i + 1) % img_len;
                                }
                            });
                        }
                    }
                }
            });

        let _ = window
            .add_event_listener_with_callback("touchstart", on_touchstart.as_ref().unchecked_ref());
        let _ = window
            .add_event_listener_with_callback("touchend", on_touchend.as_ref().unchecked_ref());
        let cleanup_window = SendWrapper::new(cleanup_window);
        let handler = SendWrapper::new(handler);
        let on_touchstart = SendWrapper::new(on_touchstart);
        let on_touchend = SendWrapper::new(on_touchend);

        on_cleanup(move || {
            let _ = cleanup_window
                .remove_event_listener_with_callback("keydown", handler.as_ref().unchecked_ref());
            let _ = cleanup_window.remove_event_listener_with_callback(
                "touchstart",
                on_touchstart.as_ref().unchecked_ref(),
            );
            let _ = cleanup_window.remove_event_listener_with_callback(
                "touchend",
                on_touchend.as_ref().unchecked_ref(),
            );
        });
    });

    view! {
        <Show when=move || index_signal.get().is_some()>
            <div class="lightbox-overlay" on:click=close>
                <button
                    class="lightbox-nav left-2 sm:left-4"
                    on:click=move |e| { e.stop_propagation(); prev(e); }
                    aria-label="Previous image"
                >
                    <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
                        <path d="M12 4L6 10L12 16" stroke="currentColor" stroke-width="2" stroke-linecap="round" />
                    </svg>
                </button>

                <div class="text-center" on:click=move |e| e.stop_propagation()>
                    {move || {
                        index_signal.get().map(|i| {
                            let img = &images[i];
                            view! {
                                <img
                                    src=img.src
                                    alt=img.title
                                    class="lightbox-image"
                                    loading="eager"
                                    decoding="async"
                                    fetchpriority="high"
                                />
                                <div class="mt-4 px-4">
                                    <h3 class="font-display text-gold text-base tracking-wide uppercase">{img.title}</h3>
                                    <p class="text-text-secondary text-base mt-1">{img.description}</p>
                                </div>
                            }
                        })
                    }}
                </div>

                <button
                    class="lightbox-nav right-2 sm:right-4"
                    on:click=move |e| { e.stop_propagation(); next(e); }
                    aria-label="Next image"
                >
                    <svg width="20" height="20" viewBox="0 0 20 20" fill="none">
                        <path d="M8 4L14 10L8 16" stroke="currentColor" stroke-width="2" stroke-linecap="round" />
                    </svg>
                </button>

                <button
                    class="absolute top-4 right-4 w-10 h-10 flex items-center justify-center rounded-full bg-surface/80 border border-border-subtle text-text-primary hover:border-gold/30 transition-colors"
                    on:click=close
                    aria-label="Close lightbox"
                >
                    <svg width="16" height="16" viewBox="0 0 16 16" fill="none">
                        <path d="M4 4L12 12M12 4L4 12" stroke="currentColor" stroke-width="2" stroke-linecap="round" />
                    </svg>
                </button>
            </div>
        </Show>
    }
}
