use std::cell::Cell;
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

use crate::app::LightboxIndex;
use crate::components::gallery::GALLERY_IMAGES;
use crate::components::ui::lightbox::Lightbox;

const N: usize = 14;

/// Total animation duration in seconds once triggered.
const DURATION: f64 = 2.5;

/// Each image fades in over this fraction of the total timeline.
const FADE_RANGE: f64 = 0.15;

struct FrameLayout {
    x_pct: f64,
    y_pct: f64,
    w: &'static str,
    h: &'static str,
    appear_at: f64,
    from_x: f64,
    from_y: f64,
    drift_x: f64,
    drift_y: f64,
    z: i32,
}

static LAYOUTS: [FrameLayout; N] = [
    // ── Wave 1 (appear 0.00–0.04): first burst ──
    FrameLayout {
        x_pct: 3.0,
        y_pct: 8.0,
        w: "clamp(280px, 38vw, 560px)",
        h: "clamp(220px, 32vh, 440px)",
        appear_at: 0.0,
        from_x: -120.0,
        from_y: 0.0,
        drift_x: 0.8,
        drift_y: -0.3,
        z: 2,
    },
    FrameLayout {
        x_pct: 58.0,
        y_pct: 3.0,
        w: "clamp(200px, 28vw, 400px)",
        h: "clamp(160px, 24vh, 340px)",
        appear_at: 0.01,
        from_x: 100.0,
        from_y: -30.0,
        drift_x: -0.5,
        drift_y: 0.4,
        z: 3,
    },
    FrameLayout {
        x_pct: 33.0,
        y_pct: 58.0,
        w: "clamp(150px, 20vw, 260px)",
        h: "clamp(120px, 17vh, 220px)",
        appear_at: 0.02,
        from_x: 0.0,
        from_y: 80.0,
        drift_x: 0.3,
        drift_y: -0.6,
        z: 1,
    },
    FrameLayout {
        x_pct: 66.0,
        y_pct: 42.0,
        w: "clamp(200px, 26vw, 380px)",
        h: "clamp(170px, 24vh, 330px)",
        appear_at: 0.03,
        from_x: 90.0,
        from_y: 20.0,
        drift_x: -0.7,
        drift_y: -0.2,
        z: 4,
    },
    FrameLayout {
        x_pct: 5.0,
        y_pct: 62.0,
        w: "clamp(150px, 18vw, 250px)",
        h: "clamp(130px, 18vh, 230px)",
        appear_at: 0.04,
        from_x: -80.0,
        from_y: 20.0,
        drift_x: 0.5,
        drift_y: -0.4,
        z: 2,
    },
    // ── Wave 2 (appear 0.20–0.24): middle cluster ──
    FrameLayout {
        x_pct: 28.0,
        y_pct: 22.0,
        w: "clamp(260px, 35vw, 520px)",
        h: "clamp(200px, 30vh, 420px)",
        appear_at: 0.20,
        from_x: 15.0,
        from_y: -100.0,
        drift_x: -0.3,
        drift_y: 0.5,
        z: 5,
    },
    FrameLayout {
        x_pct: 78.0,
        y_pct: 14.0,
        w: "clamp(140px, 18vw, 240px)",
        h: "clamp(120px, 16vh, 210px)",
        appear_at: 0.21,
        from_x: 70.0,
        from_y: -25.0,
        drift_x: -0.6,
        drift_y: 0.3,
        z: 3,
    },
    FrameLayout {
        x_pct: 2.0,
        y_pct: 34.0,
        w: "clamp(230px, 30vw, 440px)",
        h: "clamp(190px, 28vh, 380px)",
        appear_at: 0.22,
        from_x: -110.0,
        from_y: 0.0,
        drift_x: 0.6,
        drift_y: 0.2,
        z: 6,
    },
    FrameLayout {
        x_pct: 54.0,
        y_pct: 68.0,
        w: "clamp(150px, 19vw, 260px)",
        h: "clamp(120px, 17vh, 220px)",
        appear_at: 0.23,
        from_x: 0.0,
        from_y: 90.0,
        drift_x: 0.2,
        drift_y: -0.7,
        z: 4,
    },
    FrameLayout {
        x_pct: 44.0,
        y_pct: 1.0,
        w: "clamp(190px, 25vw, 360px)",
        h: "clamp(160px, 22vh, 300px)",
        appear_at: 0.24,
        from_x: -20.0,
        from_y: -80.0,
        drift_x: 0.4,
        drift_y: 0.6,
        z: 5,
    },
    // ── Wave 3 (appear 0.40–0.43): final reveal ──
    FrameLayout {
        x_pct: 80.0,
        y_pct: 52.0,
        w: "clamp(140px, 17vw, 240px)",
        h: "clamp(120px, 16vh, 210px)",
        appear_at: 0.40,
        from_x: 60.0,
        from_y: 30.0,
        drift_x: -0.5,
        drift_y: -0.3,
        z: 3,
    },
    FrameLayout {
        x_pct: 14.0,
        y_pct: 48.0,
        w: "clamp(200px, 24vw, 360px)",
        h: "clamp(160px, 22vh, 300px)",
        appear_at: 0.41,
        from_x: -90.0,
        from_y: -15.0,
        drift_x: 0.7,
        drift_y: 0.4,
        z: 7,
    },
    FrameLayout {
        x_pct: 42.0,
        y_pct: 74.0,
        w: "clamp(140px, 18vw, 250px)",
        h: "clamp(110px, 16vh, 200px)",
        appear_at: 0.42,
        from_x: 15.0,
        from_y: 70.0,
        drift_x: -0.3,
        drift_y: -0.5,
        z: 6,
    },
    FrameLayout {
        x_pct: 18.0,
        y_pct: 2.0,
        w: "clamp(190px, 24vw, 350px)",
        h: "clamp(150px, 21vh, 280px)",
        appear_at: 0.43,
        from_x: 0.0,
        from_y: -90.0,
        drift_x: 0.5,
        drift_y: 0.3,
        z: 8,
    },
];

#[component]
pub fn Showcase() -> impl IntoView {
    let LightboxIndex(lightbox_idx) = expect_context::<LightboxIndex>();

    let progress = RwSignal::new(0.0_f64);
    let reduced_motion = RwSignal::new(false);

    let section_ref = NodeRef::<leptos::html::Div>::new();

    Effect::new(move |_| {
        let Some(window) = web_sys::window() else {
            return;
        };

        let dominated = window
            .match_media("(prefers-reduced-motion: reduce)")
            .ok()
            .flatten()
            .is_some_and(|m| m.matches());
        if dominated {
            reduced_motion.set(true);
            return;
        }

        let Some(el) = section_ref.get() else {
            return;
        };
        let el: web_sys::Element = (*el).clone().into();

        let started = Rc::new(Cell::new(false));

        let started_clone = started.clone();
        let callback = Closure::<dyn Fn(js_sys::Array, web_sys::IntersectionObserver)>::new(
            move |entries: js_sys::Array, observer: web_sys::IntersectionObserver| {
                if started_clone.get() {
                    return;
                }
                for entry in entries.iter() {
                    if let Ok(entry) = entry.dyn_into::<web_sys::IntersectionObserverEntry>() {
                        if entry.is_intersecting() {
                            started_clone.set(true);
                            observer.disconnect();

                            // Kick off the rAF animation loop
                            let start_time: Rc<Cell<f64>> = Rc::new(Cell::new(-1.0));
                            let cb: Rc<Cell<Option<Closure<dyn FnMut(f64)>>>> =
                                Rc::new(Cell::new(None));

                            let cb_clone = cb.clone();
                            let start_clone = start_time.clone();

                            let anim = Closure::<dyn FnMut(f64)>::new(move |timestamp: f64| {
                                if start_clone.get() < 0.0 {
                                    start_clone.set(timestamp);
                                }
                                let elapsed = (timestamp - start_clone.get()) / 1000.0;
                                let p = (elapsed / DURATION).min(1.0);
                                progress.set(p);

                                if p < 1.0 {
                                    if let Some(win) = web_sys::window() {
                                        // Safe: we only borrow to call rAF, then put it back
                                        let closure = cb_clone.take();
                                        if let Some(ref c) = closure {
                                            let _ = win.request_animation_frame(
                                                c.as_ref().unchecked_ref(),
                                            );
                                        }
                                        cb_clone.set(closure);
                                    }
                                }
                            });

                            if let Some(win) = web_sys::window() {
                                let _ = win
                                    .request_animation_frame(anim.as_ref().unchecked_ref());
                            }
                            cb.set(Some(anim));
                        }
                    }
                }
            },
        );

        let opts = web_sys::IntersectionObserverInit::new();
        opts.set_threshold(&wasm_bindgen::JsValue::from_f64(0.1));

        if let Ok(observer) = web_sys::IntersectionObserver::new_with_options(
            callback.as_ref().unchecked_ref(),
            &opts,
        ) {
            observer.observe(&el);
        }

        callback.forget();
    });

    let open = move |idx: usize| move |_| lightbox_idx.set(Some(idx));

    view! {
        <section class="bg-deep">
            <Show
                when=move || !reduced_motion.get()
                fallback=move || {
                    view! {
                        <div class="showcase-grid">
                            {GALLERY_IMAGES
                                .iter()
                                .enumerate()
                                .map(|(i, img)| {
                                    view! {
                                        <div class="showcase-frame" on:click=open(i)>
                                            <img
                                                src=img.src
                                                alt=img.title
                                                loading="lazy"
                                            />
                                        </div>
                                    }
                                })
                                .collect::<Vec<_>>()}
                        </div>
                    }
                }
            >
                <div node_ref=section_ref class="showcase-viewport">
                    {LAYOUTS
                        .iter()
                        .zip(GALLERY_IMAGES.iter())
                        .enumerate()
                        .map(|(i, (layout, img))| {
                            let frame_style = move || {
                                let p = progress.get();
                                let local =
                                    ((p - layout.appear_at) / FADE_RANGE).clamp(0.0, 1.0);

                                let opacity = local;
                                let mut dx = layout.from_x * (1.0 - local);
                                let mut dy = layout.from_y * (1.0 - local);
                                let scale = 0.85 + 0.15 * local;

                                if local >= 1.0 {
                                    let extra = p - layout.appear_at - FADE_RANGE;
                                    dx += layout.drift_x * extra * 10.0;
                                    dy += layout.drift_y * extra * 10.0;
                                }

                                format!(
                                    "left:{x}%;top:{y}%;width:{w};height:{h};\
                                     opacity:{op:.3};\
                                     transform:translate({dx:.1}px,{dy:.1}px) scale({s:.3});\
                                     z-index:{z}",
                                    x = layout.x_pct,
                                    y = layout.y_pct,
                                    w = layout.w,
                                    h = layout.h,
                                    op = opacity,
                                    dx = dx,
                                    dy = dy,
                                    s = scale,
                                    z = layout.z,
                                )
                            };

                            view! {
                                <div class="showcase-frame" style=frame_style on:click=open(i)>
                                    <img
                                        src=img.src
                                        alt=img.title
                                        loading="lazy"
                                    />
                                </div>
                            }
                        })
                        .collect::<Vec<_>>()}
                </div>
            </Show>

            <Lightbox images=GALLERY_IMAGES />
        </section>
    }
}
