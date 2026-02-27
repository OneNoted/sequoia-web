use leptos::prelude::*;

use super::ui::particles::ParticleCanvas;

/// Full-viewport hero with parallax background, logo, tagline, and firefly particles.
#[component]
pub fn Hero() -> impl IntoView {
    // Parallax scroll effect
    let scroll_y = RwSignal::new(0.0_f64);

    Effect::new(move |_| {
        use wasm_bindgen::closure::Closure;
        use wasm_bindgen::JsCast;

        let Some(window) = web_sys::window() else { return };

        let handler = Closure::<dyn Fn()>::new(move || {
            if let Some(w) = web_sys::window() {
                scroll_y.set(w.scroll_y().unwrap_or(0.0));
            }
        });
        let _ = window.add_event_listener_with_callback("scroll", handler.as_ref().unchecked_ref());
        handler.forget();
    });

    view! {
        <section class="relative h-screen flex items-center justify-center overflow-hidden">
            // Background image with parallax
            <div
                class="absolute inset-0 bg-cover bg-center will-change-transform"
                style="background-image: url('/images/logo_fall.png');"
                style:transform=move || format!("translateY({}px) scale(1.1)", scroll_y.get() * -0.3)
            />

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
                <img
                    src="/images/sequoia-logo.png"
                    alt="Sequoia guild emblem"
                    class="w-36 h-36 sm:w-48 sm:h-48 mx-auto mb-6 drop-shadow-[0_0_30px_rgba(245,197,66,0.3)] animate-fade-in"
                    style="image-rendering: pixelated;"
                />
                <h1 class="font-display text-4xl sm:text-5xl md:text-6xl font-bold tracking-wide text-gold-gradient animate-fade-in-up">
                    "Sequoia"
                </h1>
                <p class="mt-4 font-display text-sm sm:text-base tracking-widest uppercase text-text-secondary animate-fade-in-up delay-200">
                    "Wynncraft Guild"
                </p>
                <p class="mt-3 text-lg sm:text-xl text-text-secondary/80 max-w-lg mx-auto animate-fade-in-up delay-300 leading-relaxed">
                    "Rooted in community. Growing through adventure."
                </p>
            </div>

            // Scroll indicator
            <div class="absolute bottom-8 left-1/2 -translate-x-1/2 z-20 flex flex-col items-center gap-2 animate-fade-in delay-600">
                <span class="text-text-dim text-xs font-display tracking-widest uppercase">"Explore"</span>
                <div class="w-5 h-5 border-b-2 border-r-2 border-gold/50 animate-scroll-hint" style="transform: rotate(45deg);" />
            </div>
        </section>
    }
}
