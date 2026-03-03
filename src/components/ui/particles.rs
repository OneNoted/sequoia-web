use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use send_wrapper::SendWrapper;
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

        let reduced_motion = window
            .match_media("(prefers-reduced-motion: reduce)")
            .ok()
            .flatten()
            .map(|mql| mql.matches())
            .unwrap_or(false);
        if reduced_motion {
            return;
        }

        let Some(ctx) = canvas
            .get_context("2d")
            .ok()
            .flatten()
            .and_then(|c| c.dyn_into::<web_sys::CanvasRenderingContext2d>().ok())
        else {
            return;
        };

        let dpr = window.device_pixel_ratio().clamp(1.0, 1.5);
        let size = Rc::new(Cell::new((1200.0f64, 800.0f64)));

        let resize_canvas = {
            let canvas = canvas.clone();
            let window = window.clone();
            let size = size.clone();
            move || {
                let w = window
                    .inner_width()
                    .ok()
                    .and_then(|v| v.as_f64())
                    .unwrap_or(1200.0);
                let h = window
                    .inner_height()
                    .ok()
                    .and_then(|v| v.as_f64())
                    .unwrap_or(800.0);

                size.set((w, h));
                canvas.set_width((w * dpr) as u32);
                canvas.set_height((h * dpr) as u32);
            }
        };
        resize_canvas();

        let (w0, h0) = size.get();
        let particle_count = if w0 < 640.0 { 14usize } else { 28usize };

        // Particle state: [x, y, vx, vy, size, phase]
        let particles = Rc::new(RefCell::new(
            (0..particle_count)
                .map(|i| {
                    let seed = i as f64 * 7.31;
                    [
                        (seed * 13.37) % w0,
                        (seed * 9.71) % h0,
                        (seed * 3.14).sin() * 0.25,
                        -0.12 - ((seed * 2.17).cos().abs() * 0.2),
                        1.2 + (seed * 1.41) % 2.1,
                        seed % 6.28,
                    ]
                })
                .collect::<Vec<[f64; 6]>>(),
        ));

        let raf_id = Rc::new(Cell::new(None::<i32>));
        let raf_id_loop = raf_id.clone();
        let last_draw = Rc::new(Cell::new(0.0f64));
        let last_draw_loop = last_draw.clone();

        let ctx_loop = ctx.clone();
        let particles_loop = particles.clone();
        let size_loop = size.clone();
        let window_loop = window.clone();

        let anim: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
        let anim_clone = anim.clone();
        *anim.borrow_mut() = Some(Closure::<dyn FnMut(f64)>::new(move |ts: f64| {
            // Throttle to ~30 FPS.
            if ts - last_draw_loop.get() < 33.0 {
                if let Some(cb) = anim_clone.borrow().as_ref() {
                    if let Ok(id) = window_loop.request_animation_frame(cb.as_ref().unchecked_ref())
                    {
                        raf_id_loop.set(Some(id));
                    }
                }
                return;
            }
            last_draw_loop.set(ts);

            let (w, h) = size_loop.get();
            ctx_loop.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0).ok();
            ctx_loop.clear_rect(0.0, 0.0, w, h);

            let t = ts / 1000.0;
            let mut parts = particles_loop.borrow_mut();
            for p in parts.iter_mut() {
                p[0] += p[2];
                p[1] += p[3];

                if p[0] < -10.0 {
                    p[0] = w + 10.0;
                }
                if p[0] > w + 10.0 {
                    p[0] = -10.0;
                }
                if p[1] < -10.0 {
                    p[1] = h + 10.0;
                }

                let opacity = 0.12 + 0.38 * ((t * 0.8 + p[5]).sin() * 0.5 + 0.5);
                let size = p[4];

                ctx_loop.set_global_alpha(opacity * 0.3);
                ctx_loop.set_fill_style_str("rgba(245,197,66,1)");
                ctx_loop.begin_path();
                let _ = ctx_loop.arc(p[0], p[1], size * 2.2, 0.0, std::f64::consts::TAU);
                ctx_loop.fill();

                ctx_loop.set_global_alpha(opacity);
                ctx_loop.begin_path();
                let _ = ctx_loop.arc(p[0], p[1], size, 0.0, std::f64::consts::TAU);
                ctx_loop.fill();
            }
            ctx_loop.set_global_alpha(1.0);

            if let Some(cb) = anim_clone.borrow().as_ref() {
                if let Ok(id) = window_loop.request_animation_frame(cb.as_ref().unchecked_ref()) {
                    raf_id_loop.set(Some(id));
                }
            }
        }));

        if let Some(cb) = anim.borrow().as_ref() {
            if let Ok(id) = window.request_animation_frame(cb.as_ref().unchecked_ref()) {
                raf_id.set(Some(id));
            }
        }

        let resize_handler = Closure::<dyn Fn()>::new(move || resize_canvas());
        let _ = window
            .add_event_listener_with_callback("resize", resize_handler.as_ref().unchecked_ref());
        let window = SendWrapper::new(window);
        let raf_id = SendWrapper::new(raf_id);
        let anim = SendWrapper::new(anim);
        let resize_handler = SendWrapper::new(resize_handler);

        on_cleanup(move || {
            if let Some(id) = raf_id.get() {
                let _ = window.cancel_animation_frame(id);
            }
            anim.borrow_mut().take();

            let _ = window.remove_event_listener_with_callback(
                "resize",
                resize_handler.as_ref().unchecked_ref(),
            );
        });
    });

    view! {
        <canvas
            node_ref=canvas_ref
            class="absolute inset-0 pointer-events-none z-10"
            aria-hidden="true"
        />
    }
}
