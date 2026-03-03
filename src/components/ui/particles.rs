use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

#[component]
pub fn ParticleCanvas() -> impl IntoView {
    let canvas_ref = NodeRef::<leptos::html::Canvas>::new();

    Effect::new(move |_| {
        let Some(canvas_el) = canvas_ref.get() else {
            return;
        };
        let canvas: web_sys::HtmlCanvasElement = canvas_el.clone().unchecked_into();
        let Some(window) = web_sys::window() else {
            return;
        };

        let w = window
            .inner_width()
            .ok()
            .and_then(|v| v.as_f64())
            .unwrap_or(1200.0) as u32;
        let h = window
            .inner_height()
            .ok()
            .and_then(|v| v.as_f64())
            .unwrap_or(800.0) as u32;
        canvas.set_width(w);
        canvas.set_height(h);

        let ctx = canvas
            .get_context("2d")
            .ok()
            .flatten()
            .and_then(|c| c.dyn_into::<web_sys::CanvasRenderingContext2d>().ok());
        let Some(ctx) = ctx else { return };

        // Check reduced motion preference
        let reduced_motion = window
            .match_media("(prefers-reduced-motion: reduce)")
            .ok()
            .flatten()
            .map(|mql| mql.matches())
            .unwrap_or(false);

        if reduced_motion {
            return;
        }

        let particle_count = if w < 640 { 20usize } else { 40usize };
        let w_f = w as f64;
        let h_f = h as f64;

        // Particle state: [x, y, vx, vy, size, phase]
        let particles = std::rc::Rc::new(std::cell::RefCell::new(
            (0..particle_count)
                .map(|i| {
                    let seed = i as f64 * 7.31;
                    [
                        (seed * 13.37) % w_f,
                        (seed * 9.71) % h_f,
                        (seed * 3.14).sin() * 0.3,
                        -0.15 - ((seed * 2.17).cos().abs() * 0.25),
                        1.5 + (seed * 1.41) % 2.5,
                        seed % 6.28,
                    ]
                })
                .collect::<Vec<[f64; 6]>>(),
        ));

        let start_time = js_sys::Date::now();

        let animate: std::rc::Rc<std::cell::RefCell<Option<Closure<dyn Fn()>>>> =
            std::rc::Rc::new(std::cell::RefCell::new(None));
        let animate_clone = animate.clone();
        let particles_clone = particles.clone();

        *animate.borrow_mut() = Some(Closure::new(move || {
            let t = (js_sys::Date::now() - start_time) / 1000.0;
            ctx.clear_rect(0.0, 0.0, w_f, h_f);

            let mut parts = particles_clone.borrow_mut();
            for p in parts.iter_mut() {
                p[0] += p[2];
                p[1] += p[3];

                if p[0] < -10.0 {
                    p[0] = w_f + 10.0;
                }
                if p[0] > w_f + 10.0 {
                    p[0] = -10.0;
                }
                if p[1] < -10.0 {
                    p[1] = h_f + 10.0;
                }

                let opacity = 0.15 + 0.45 * ((t * 0.8 + p[5]).sin() * 0.5 + 0.5);
                let size = p[4];

                ctx.set_global_alpha(opacity * 0.3);
                ctx.set_fill_style_str("rgba(245,197,66,1)");
                ctx.begin_path();
                let _ = ctx.arc(p[0], p[1], size * 2.5, 0.0, std::f64::consts::TAU);
                ctx.fill();

                ctx.set_global_alpha(opacity);
                ctx.begin_path();
                let _ = ctx.arc(p[0], p[1], size, 0.0, std::f64::consts::TAU);
                ctx.fill();
            }
            ctx.set_global_alpha(1.0);

            if let Some(window) = web_sys::window() {
                if let Some(cb) = animate_clone.borrow().as_ref() {
                    let _ = window.request_animation_frame(cb.as_ref().unchecked_ref());
                }
            }
        }));

        if let Some(cb) = animate.borrow().as_ref() {
            let _ = window.request_animation_frame(cb.as_ref().unchecked_ref());
        }

        // Leak the closure so it persists
        if let Some(cb) = animate.borrow_mut().take() {
            cb.forget();
        }
    });

    view! {
        <canvas
            node_ref=canvas_ref
            class="absolute inset-0 pointer-events-none z-10"
            aria-hidden="true"
        />
    }
}
