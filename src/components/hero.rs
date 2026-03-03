use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use send_wrapper::SendWrapper;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

use super::ui::particles::ParticleCanvas;

/// Full-viewport hero with parallax background, logo, tagline, and firefly particles.
#[component]
pub fn Hero() -> impl IntoView {
    let scroll_y = RwSignal::new(0.0_f64);

    Effect::new(move |_| {
        let Some(window) = web_sys::window() else {
            return;
        };

        let reduced_motion = window
            .match_media("(prefers-reduced-motion: reduce)")
            .ok()
            .flatten()
            .is_some_and(|m| m.matches());
        if reduced_motion {
            return;
        }

        let ticking = Rc::new(Cell::new(false));
        let raf_id = Rc::new(Cell::new(None::<i32>));

        let ticking_raf = ticking.clone();
        let window_raf = window.clone();
        let raf_cb: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
        *raf_cb.borrow_mut() = Some(Closure::<dyn FnMut(f64)>::new(move |_ts: f64| {
            ticking_raf.set(false);
            scroll_y.set(window_raf.scroll_y().unwrap_or(0.0));
        }));

        let ticking_scroll = ticking.clone();
        let window_scroll = window.clone();
        let raf_id_scroll = raf_id.clone();
        let raf_cb_scroll = raf_cb.clone();
        let on_scroll = Closure::<dyn Fn()>::new(move || {
            if ticking_scroll.get() {
                return;
            }
            ticking_scroll.set(true);
            if let Some(cb) = raf_cb_scroll.borrow().as_ref() {
                if let Ok(id) = window_scroll.request_animation_frame(cb.as_ref().unchecked_ref()) {
                    raf_id_scroll.set(Some(id));
                }
            }
        });

        let _ =
            window.add_event_listener_with_callback("scroll", on_scroll.as_ref().unchecked_ref());
        let cleanup_window = SendWrapper::new(window);
        let on_scroll = SendWrapper::new(on_scroll);
        let raf_id = SendWrapper::new(raf_id);
        let raf_cb = SendWrapper::new(raf_cb);

        on_cleanup(move || {
            let _ = cleanup_window
                .remove_event_listener_with_callback("scroll", on_scroll.as_ref().unchecked_ref());
            if let Some(id) = raf_id.get() {
                let _ = cleanup_window.cancel_animation_frame(id);
            }
            raf_cb.borrow_mut().take();
        });
    });

    view! {
        <section class="hero-section-ambient relative h-[85vh] sm:h-screen flex items-center justify-center overflow-hidden">
            // Background image with parallax
            <div class="absolute inset-0 overflow-hidden">
                <img
                    src="/images/fruma_banner.avif"
                    alt=""
                    class="absolute inset-0 h-full w-full object-cover will-change-transform"
                    style:transform=move || format!("translateY({}px) scale(1.1)", scroll_y.get() * -0.3)
                    loading="eager"
                    decoding="async"
                    fetchpriority="high"
                    aria-hidden="true"
                />
            </div>

            // Dark radial vignette overlay
            <div
                class="absolute inset-0"
                style="background: radial-gradient(ellipse at center, rgba(12,14,23,0.3) 0%, rgba(12,14,23,0.75) 55%, rgba(12,14,23,0.95) 100%);"
            />

            // Bottom gradient fade to abyss
            <div class="absolute bottom-0 left-0 right-0 h-40 bg-gradient-to-t from-abyss to-transparent" />

            // Firefly particles
            <ParticleCanvas />

            // Foreground content
            <div class="relative z-20 text-center px-6 max-w-3xl mx-auto">
                <h1 class="hero-title-ambient font-display text-5xl sm:text-6xl md:text-7xl lg:text-8xl font-bold tracking-wide text-gold-gradient animate-fade-in-up">
                    "Sequoia"
                </h1>
            </div>

            // Scroll indicator
            <div class="hero-scroll-ambient absolute bottom-6 sm:bottom-8 left-1/2 -translate-x-1/2 z-20 flex flex-col items-center gap-2 animate-fade-in delay-600">
                <span class="hero-kicker-ambient text-text-dim text-sm font-display tracking-widest uppercase">"Explore"</span>
                <div class="w-5 h-5 border-b-2 border-r-2 border-gold/50 animate-scroll-hint" style="transform: rotate(45deg);" />
            </div>
        </section>
    }
}
