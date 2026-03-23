use std::cell::Cell;
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

use crate::app::LightboxIndex;
use crate::components::gallery::GALLERY_IMAGES;
use crate::components::ui::lightbox::Lightbox;

const N: usize = 14;

/// Total animation duration in seconds once triggered.
const DURATION: f64 = 2.5;

/// Each image fades in over this fraction of the total timeline.
const FADE_RANGE: f64 = 0.15;

/// Pixels of movement before a pointerdown is treated as drag (not click).
const DRAG_THRESHOLD: f64 = 5.0;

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
    rot: f64,
}

static LAYOUTS: [FrameLayout; N] = [
    // ── Wave 1 (0.00–0.04): anchor pieces ──
    FrameLayout {
        x_pct: 2.0,
        y_pct: 6.0,
        w: "clamp(300px, 38vw, 560px)",
        h: "clamp(240px, 34vh, 450px)",
        appear_at: 0.0,
        from_x: -140.0,
        from_y: 20.0,
        drift_x: 0.6,
        drift_y: -0.2,
        z: 3,
        rot: -1.5,
    },
    FrameLayout {
        x_pct: 62.0,
        y_pct: 3.0,
        w: "clamp(210px, 28vw, 400px)",
        h: "clamp(170px, 25vh, 340px)",
        appear_at: 0.01,
        from_x: 100.0,
        from_y: -40.0,
        drift_x: -0.4,
        drift_y: 0.3,
        z: 4,
        rot: 1.2,
    },
    FrameLayout {
        x_pct: 30.0,
        y_pct: 52.0,
        w: "clamp(150px, 19vw, 260px)",
        h: "clamp(120px, 17vh, 220px)",
        appear_at: 0.02,
        from_x: -30.0,
        from_y: 70.0,
        drift_x: 0.3,
        drift_y: -0.5,
        z: 2,
        rot: 2.0,
    },
    FrameLayout {
        x_pct: 66.0,
        y_pct: 38.0,
        w: "clamp(200px, 26vw, 380px)",
        h: "clamp(170px, 25vh, 330px)",
        appear_at: 0.03,
        from_x: 80.0,
        from_y: 15.0,
        drift_x: -0.5,
        drift_y: -0.2,
        z: 5,
        rot: -0.8,
    },
    FrameLayout {
        x_pct: 4.0,
        y_pct: 58.0,
        w: "clamp(150px, 18vw, 250px)",
        h: "clamp(130px, 18vh, 230px)",
        appear_at: 0.04,
        from_x: -90.0,
        from_y: 30.0,
        drift_x: 0.4,
        drift_y: -0.3,
        z: 2,
        rot: 1.8,
    },
    // ── Wave 2 (0.20–0.24): depth layer ──
    FrameLayout {
        x_pct: 28.0,
        y_pct: 18.0,
        w: "clamp(280px, 36vw, 540px)",
        h: "clamp(220px, 32vh, 430px)",
        appear_at: 0.20,
        from_x: 0.0,
        from_y: -110.0,
        drift_x: -0.2,
        drift_y: 0.4,
        z: 6,
        rot: 0.6,
    },
    FrameLayout {
        x_pct: 82.0,
        y_pct: 16.0,
        w: "clamp(130px, 16vw, 220px)",
        h: "clamp(110px, 15vh, 190px)",
        appear_at: 0.21,
        from_x: 60.0,
        from_y: -35.0,
        drift_x: -0.5,
        drift_y: 0.2,
        z: 3,
        rot: -2.2,
    },
    FrameLayout {
        x_pct: 1.0,
        y_pct: 32.0,
        w: "clamp(220px, 28vw, 400px)",
        h: "clamp(180px, 26vh, 350px)",
        appear_at: 0.22,
        from_x: -120.0,
        from_y: 0.0,
        drift_x: 0.5,
        drift_y: 0.15,
        z: 7,
        rot: -0.5,
    },
    FrameLayout {
        x_pct: 50.0,
        y_pct: 68.0,
        w: "clamp(140px, 18vw, 240px)",
        h: "clamp(115px, 16vh, 200px)",
        appear_at: 0.23,
        from_x: 10.0,
        from_y: 80.0,
        drift_x: 0.15,
        drift_y: -0.6,
        z: 4,
        rot: 1.4,
    },
    FrameLayout {
        x_pct: 38.0,
        y_pct: 1.0,
        w: "clamp(190px, 24vw, 350px)",
        h: "clamp(155px, 22vh, 290px)",
        appear_at: 0.24,
        from_x: -15.0,
        from_y: -90.0,
        drift_x: 0.3,
        drift_y: 0.5,
        z: 5,
        rot: -1.0,
    },
    // ── Wave 3 (0.40–0.43): final constellation ──
    FrameLayout {
        x_pct: 80.0,
        y_pct: 50.0,
        w: "clamp(135px, 16vw, 230px)",
        h: "clamp(115px, 15vh, 200px)",
        appear_at: 0.40,
        from_x: 55.0,
        from_y: 25.0,
        drift_x: -0.4,
        drift_y: -0.25,
        z: 3,
        rot: 2.5,
    },
    FrameLayout {
        x_pct: 14.0,
        y_pct: 68.0,
        w: "clamp(190px, 23vw, 340px)",
        h: "clamp(155px, 21vh, 280px)",
        appear_at: 0.41,
        from_x: -80.0,
        from_y: 20.0,
        drift_x: 0.6,
        drift_y: -0.3,
        z: 8,
        rot: 0.9,
    },
    FrameLayout {
        x_pct: 36.0,
        y_pct: 76.0,
        w: "clamp(130px, 17vw, 230px)",
        h: "clamp(105px, 15vh, 190px)",
        appear_at: 0.42,
        from_x: 20.0,
        from_y: 65.0,
        drift_x: -0.2,
        drift_y: -0.4,
        z: 6,
        rot: -1.8,
    },
    FrameLayout {
        x_pct: 60.0,
        y_pct: 62.0,
        w: "clamp(180px, 22vw, 320px)",
        h: "clamp(145px, 20vh, 260px)",
        appear_at: 0.43,
        from_x: 40.0,
        from_y: 50.0,
        drift_x: -0.3,
        drift_y: -0.35,
        z: 9,
        rot: 0.4,
    },
];

#[component]
pub fn Showcase() -> impl IntoView {
    let LightboxIndex(lightbox_idx) = expect_context::<LightboxIndex>();

    let progress = RwSignal::new(0.0_f64);
    let reduced_motion = RwSignal::new(false);
    let section_ref = NodeRef::<leptos::html::Div>::new();

    // ── Draggable state ──
    // Per-frame: accumulated user drag offset and z-index override
    let drag_offsets: [RwSignal<(f64, f64)>; N] =
        std::array::from_fn(|_| RwSignal::new((0.0, 0.0)));
    let drag_z: [RwSignal<Option<i32>>; N] = std::array::from_fn(|_| RwSignal::new(None));
    let top_z = RwSignal::new(10_i32);

    // Shared drag tracking (signals are Copy + Send + Sync)
    let active_idx = RwSignal::new(None::<usize>);
    let ptr_origin = RwSignal::new((0.0_f64, 0.0_f64));
    let off_origin = RwSignal::new((0.0_f64, 0.0_f64));
    let did_move = RwSignal::new(false);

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

        // ── Intersection observer → auto-animate ──
        let Some(el) = section_ref.get() else {
            return;
        };
        let el: web_sys::Element = (*el).clone().into();

        let started = Rc::new(Cell::new(false));
        let started_c = started.clone();
        let io_cb = Closure::<dyn Fn(js_sys::Array, web_sys::IntersectionObserver)>::new(
            move |entries: js_sys::Array, observer: web_sys::IntersectionObserver| {
                if started_c.get() {
                    return;
                }
                for entry in entries.iter() {
                    if let Ok(e) = entry.dyn_into::<web_sys::IntersectionObserverEntry>() {
                        if e.is_intersecting() {
                            started_c.set(true);
                            observer.disconnect();

                            let t0: Rc<Cell<f64>> = Rc::new(Cell::new(-1.0));
                            let cb: Rc<Cell<Option<Closure<dyn FnMut(f64)>>>> =
                                Rc::new(Cell::new(None));
                            let cb2 = cb.clone();
                            let t0c = t0.clone();

                            let anim = Closure::<dyn FnMut(f64)>::new(move |ts: f64| {
                                if t0c.get() < 0.0 {
                                    t0c.set(ts);
                                }
                                let p = ((ts - t0c.get()) / 1000.0 / DURATION).min(1.0);
                                progress.set(p);
                                if p < 1.0 {
                                    if let Some(w) = web_sys::window() {
                                        let c = cb2.take();
                                        if let Some(ref f) = c {
                                            let _ = w.request_animation_frame(
                                                f.as_ref().unchecked_ref(),
                                            );
                                        }
                                        cb2.set(c);
                                    }
                                }
                            });

                            if let Some(w) = web_sys::window() {
                                let _ = w.request_animation_frame(anim.as_ref().unchecked_ref());
                            }
                            cb.set(Some(anim));
                        }
                    }
                }
            },
        );

        let opts = web_sys::IntersectionObserverInit::new();
        opts.set_threshold(&wasm_bindgen::JsValue::from_f64(0.1));
        if let Ok(obs) =
            web_sys::IntersectionObserver::new_with_options(io_cb.as_ref().unchecked_ref(), &opts)
        {
            obs.observe(&el);
        }
        io_cb.forget();

        // ── Window-level pointer handlers for dragging ──
        let on_move =
            Closure::<dyn Fn(web_sys::PointerEvent)>::new(move |e: web_sys::PointerEvent| {
                if let Some(idx) = active_idx.get_untracked() {
                    let (sx, sy) = ptr_origin.get_untracked();
                    let (ox, oy) = off_origin.get_untracked();
                    let dx = e.client_x() as f64 - sx;
                    let dy = e.client_y() as f64 - sy;
                    if (dx * dx + dy * dy).sqrt() > DRAG_THRESHOLD {
                        did_move.set(true);
                    }
                    drag_offsets[idx].set((ox + dx, oy + dy));
                }
            });

        let on_up =
            Closure::<dyn Fn(web_sys::PointerEvent)>::new(move |_: web_sys::PointerEvent| {
                if let Some(idx) = active_idx.get_untracked() {
                    if !did_move.get_untracked() {
                        lightbox_idx.set(Some(idx));
                    }
                    active_idx.set(None);
                }
            });

        let _ = window
            .add_event_listener_with_callback("pointermove", on_move.as_ref().unchecked_ref());
        let _ =
            window.add_event_listener_with_callback("pointerup", on_up.as_ref().unchecked_ref());
        on_move.forget();
        on_up.forget();
    });

    let open = move |idx: usize| move |_| lightbox_idx.set(Some(idx));

    let heading_style = move || {
        let p = progress.get();
        let opacity = (p / 0.08).min(1.0);
        format!("opacity:{opacity:.3}")
    };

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
                                            <div class="showcase-caption">
                                                <span class="showcase-caption-title">{img.title}</span>
                                                <span class="showcase-caption-desc">{img.description}</span>
                                            </div>
                                        </div>
                                    }
                                })
                                .collect::<Vec<_>>()}
                        </div>
                    }
                }
            >
                <div node_ref=section_ref class="showcase-viewport">
                    <div class="showcase-atmosphere" />
                    <div class="showcase-vignette" />

                    <div class="showcase-heading" style=heading_style>
                        <div class="showcase-heading-line" />
                        <h2 class="font-display text-2xl sm:text-3xl text-gold-gradient tracking-[0.15em] uppercase">
                            "Gallery"
                        </h2>
                        <div class="showcase-heading-line" />
                    </div>

                    {LAYOUTS
                        .iter()
                        .zip(GALLERY_IMAGES.iter())
                        .enumerate()
                        .map(|(i, (layout, img))| {
                            let offset = drag_offsets[i];
                            let z_over = drag_z[i];

                            let frame_style = move || {
                                let p = progress.get();
                                let (user_dx, user_dy) = offset.get();
                                let z_override = z_over.get();

                                let local =
                                    ((p - layout.appear_at) / FADE_RANGE).clamp(0.0, 1.0);
                                let eased = 1.0 - (1.0 - local).powi(3);

                                let opacity = eased;
                                let mut dx = layout.from_x * (1.0 - eased) + user_dx;
                                let mut dy = layout.from_y * (1.0 - eased) + user_dy;
                                let scale = 0.8 + 0.2 * eased;
                                let rot = layout.rot * eased;

                                if local >= 1.0 {
                                    let extra = p - layout.appear_at - FADE_RANGE;
                                    dx += layout.drift_x * extra * 8.0;
                                    dy += layout.drift_y * extra * 8.0;
                                }

                                let final_z = z_override.unwrap_or(layout.z);

                                format!(
                                    "left:{x}%;top:{y}%;width:{w};height:{h};\
                                     opacity:{op:.3};\
                                     transform:translate({dx:.1}px,{dy:.1}px) \
                                     rotate({rot:.2}deg) scale({s:.3});\
                                     z-index:{z}",
                                    x = layout.x_pct,
                                    y = layout.y_pct,
                                    w = layout.w,
                                    h = layout.h,
                                    op = opacity,
                                    dx = dx,
                                    dy = dy,
                                    rot = rot,
                                    s = scale,
                                    z = final_z,
                                )
                            };

                            // Per-frame pointerdown: start drag
                            let on_down = move |e: web_sys::PointerEvent| {
                                e.prevent_default();
                                active_idx.set(Some(i));
                                ptr_origin.set((e.client_x() as f64, e.client_y() as f64));
                                off_origin.set(offset.get_untracked());
                                did_move.set(false);
                                let z = top_z.get_untracked() + 1;
                                top_z.set(z);
                                z_over.set(Some(z));
                            };

                            view! {
                                <div
                                    class="showcase-frame"
                                    style=frame_style
                                    on:pointerdown=on_down
                                >
                                    <img
                                        src=img.src
                                        alt=img.title
                                        loading="lazy"
                                        draggable="false"
                                    />
                                    <div class="showcase-caption">
                                        <span class="showcase-caption-title">{img.title}</span>
                                    </div>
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
