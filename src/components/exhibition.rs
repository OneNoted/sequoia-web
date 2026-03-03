use std::cell::Cell;
use std::rc::Rc;

use leptos::prelude::*;
use send_wrapper::SendWrapper;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

use crate::app::LightboxIndex;
use crate::components::ui::lightbox::{GalleryImage, Lightbox};

pub static GALLERY_IMAGES: &[GalleryImage] = &[
    GalleryImage {
        src: "/images/fruma_banner.avif",
        title: "Fruma Banner",
        description: "Guild event artwork — the Fruma expedition.",
    },
    GalleryImage {
        src: "/images/nol_banner.avif",
        title: "NoL Banner",
        description: "Nexus of Light guild raid art.",
    },
    GalleryImage {
        src: "/images/nol_chibi_rush_all.avif",
        title: "NoL Rush",
        description: "Nexus of Light chibi raid rush — all hands on deck.",
    },
    GalleryImage {
        src: "/images/spirits_propaganda_chibis.avif",
        title: "Spirits Propaganda",
        description: "Festival of the Spirits chibi propaganda poster.",
    },
    GalleryImage {
        src: "/images/cozy_aspec.avif",
        title: "Cozy Aspec",
        description: "Cozy community art piece.",
    },
    GalleryImage {
        src: "/images/nolers2.avif",
        title: "Nolers II",
        description: "Community art — Nolers series.",
    },
    GalleryImage {
        src: "/images/nolers3.avif",
        title: "Nolers III",
        description: "Community art — Nolers series continued.",
    },
    GalleryImage {
        src: "/images/tcc_gloating_rights.avif",
        title: "TCC Gloating Rights",
        description: "The Canyon Colossus — earned bragging rights.",
    },
    GalleryImage {
        src: "/images/anni_march_page.avif",
        title: "Anniversary — March",
        description: "Guild anniversary comic page.",
    },
    GalleryImage {
        src: "/images/anni_april_page.avif",
        title: "Anniversary — April",
        description: "Guild anniversary comic page.",
    },
    GalleryImage {
        src: "/images/anni_june_page.avif",
        title: "Anniversary — June",
        description: "Guild anniversary comic page.",
    },
    GalleryImage {
        src: "/images/anni_july_page.avif",
        title: "Anniversary — July",
        description: "Guild anniversary comic page.",
    },
    GalleryImage {
        src: "/images/anni_oct_1_page.avif",
        title: "Anniversary — October",
        description: "Guild anniversary comic page.",
    },
    GalleryImage {
        src: "/images/anni_nov_page.avif",
        title: "Anniversary — November",
        description: "Guild anniversary comic page.",
    },
];

const N: usize = 14;
const DURATION: f64 = 2.5;
const FADE_RANGE: f64 = 0.15;
const DRAG_THRESHOLD: f64 = 5.0;
const COLLISION_PAD: f64 = 16.0;
const FLING_VEL_SCALE: f64 = 5.0;
const FLING_VEL_CAP: f64 = 15.0;
const FLING_FRICTION: f64 = 0.88;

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
    // ── Wave 1: anchor pieces ──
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
    // ── Wave 2: depth layer ──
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
    // ── Wave 3: final constellation ──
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

/// After a frame is moved, push any overlapping frames apart,
/// then clamp every frame so it stays fully inside the viewport.
fn resolve_collisions(
    dropped_idx: usize,
    frame_refs: [NodeRef<leptos::html::Div>; N],
    drag_offsets: [RwSignal<(f64, f64)>; N],
) {
    let Some(dropped_el) = frame_refs[dropped_idx].get_untracked() else {
        return;
    };
    let dropped_el: web_sys::Element = (*dropped_el).clone().into();
    let dr = dropped_el.get_bounding_client_rect();

    for i in 0..N {
        if i == dropped_idx {
            continue;
        }
        let Some(el) = frame_refs[i].get_untracked() else {
            continue;
        };
        let el: web_sys::Element = (*el).clone().into();
        let r = el.get_bounding_client_rect();

        // AABB overlap amounts
        let overlap_x = dr.right().min(r.right()) - dr.left().max(r.left());
        let overlap_y = dr.bottom().min(r.bottom()) - dr.top().max(r.top());

        if overlap_x <= 0.0 || overlap_y <= 0.0 {
            continue;
        }

        // Push along the axis requiring minimum separation
        let dcx = (dr.left() + dr.right()) / 2.0;
        let dcy = (dr.top() + dr.bottom()) / 2.0;
        let ocx = (r.left() + r.right()) / 2.0;
        let ocy = (r.top() + r.bottom()) / 2.0;

        let (px, py) = if overlap_x < overlap_y {
            let dir = if ocx >= dcx { 1.0 } else { -1.0 };
            (dir * (overlap_x + COLLISION_PAD), 0.0)
        } else {
            let dir = if ocy >= dcy { 1.0 } else { -1.0 };
            (0.0, dir * (overlap_y + COLLISION_PAD))
        };

        drag_offsets[i].update(|(x, y)| {
            *x += px;
            *y += py;
        });
    }

    // Clamp ALL frames (except the actively dragged one) inside the container
    clamp_all_to_container(dropped_idx, frame_refs, drag_offsets);
}

/// Keep every non-active frame fully inside its parent container.
fn clamp_all_to_container(
    skip_idx: usize,
    frame_refs: [NodeRef<leptos::html::Div>; N],
    drag_offsets: [RwSignal<(f64, f64)>; N],
) {
    // Get the container rect from the parent of any frame
    let container = (0..N).find_map(|i| {
        frame_refs[i].get_untracked().and_then(|el| {
            let el: web_sys::Element = (*el).clone().into();
            el.parent_element()
        })
    });
    let Some(container) = container else { return };
    let vr = container.get_bounding_client_rect();

    for i in 0..N {
        if i == skip_idx {
            continue;
        }
        let Some(el) = frame_refs[i].get_untracked() else {
            continue;
        };
        let el: web_sys::Element = (*el).clone().into();
        let r = el.get_bounding_client_rect();

        let mut dx = 0.0;
        let mut dy = 0.0;

        if r.left() < vr.left() {
            dx = vr.left() - r.left();
        } else if r.right() > vr.right() {
            dx = vr.right() - r.right();
        }
        if r.top() < vr.top() {
            dy = vr.top() - r.top();
        } else if r.bottom() > vr.bottom() {
            dy = vr.bottom() - r.bottom();
        }

        if dx != 0.0 || dy != 0.0 {
            drag_offsets[i].update(|(x, y)| {
                *x += dx;
                *y += dy;
            });
        }
    }
}

#[component]
pub fn Exhibition() -> impl IntoView {
    let LightboxIndex(lightbox_idx) = expect_context::<LightboxIndex>();

    let is_mobile = RwSignal::new(false);
    let progress = RwSignal::new(0.0_f64);
    let reduced_motion = RwSignal::new(false);
    let section_ref = NodeRef::<leptos::html::Div>::new();
    let frame_refs: [NodeRef<leptos::html::Div>; N] = std::array::from_fn(|_| NodeRef::new());

    // Per-frame drag state
    let drag_offsets: [RwSignal<(f64, f64)>; N] =
        std::array::from_fn(|_| RwSignal::new((0.0, 0.0)));
    let drag_z: [RwSignal<Option<i32>>; N] = std::array::from_fn(|_| RwSignal::new(None));
    let top_z = RwSignal::new(10_i32);

    // Shared drag tracking
    let active_idx = RwSignal::new(None::<usize>);
    let ptr_origin = RwSignal::new((0.0_f64, 0.0_f64));
    let off_origin = RwSignal::new((0.0_f64, 0.0_f64));
    let did_move = RwSignal::new(false);
    let last_ptr_time = RwSignal::new(0.0_f64);
    let last_ptr_pos = RwSignal::new((0.0_f64, 0.0_f64));
    let fling_vel = RwSignal::new((0.0_f64, 0.0_f64));
    let inertia_idx = RwSignal::new(None::<usize>);

    // Detect mobile on mount + resize
    Effect::new(move |_| {
        let Some(window) = web_sys::window() else {
            return;
        };
        let check = move || {
            if let Some(w) = web_sys::window() {
                let width = w
                    .inner_width()
                    .ok()
                    .and_then(|v| v.as_f64())
                    .unwrap_or(1200.0);
                let mobile = width < 640.0;
                if is_mobile.get_untracked() != mobile {
                    is_mobile.set(mobile);
                }
            }
        };
        check();
        let cleanup_window = window.clone();
        let handler = Closure::<dyn Fn()>::new(move || check());
        let _ = window.add_event_listener_with_callback("resize", handler.as_ref().unchecked_ref());
        let cleanup_window = SendWrapper::new(cleanup_window);
        let handler = SendWrapper::new(handler);
        on_cleanup(move || {
            let _ = cleanup_window
                .remove_event_listener_with_callback("resize", handler.as_ref().unchecked_ref());
        });
    });

    Effect::new(move |_| {
        // Skip desktop setup when on mobile
        if is_mobile.get() {
            return;
        }

        let Some(window) = web_sys::window() else {
            return;
        };
        let cleanup_window = window.clone();

        // Reduced motion check
        let dominated = window
            .match_media("(prefers-reduced-motion: reduce)")
            .ok()
            .flatten()
            .is_some_and(|m| m.matches());
        if dominated {
            reduced_motion.set(true);
            return;
        }

        // ── Intersection observer → entrance animation ──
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
        let observer =
            web_sys::IntersectionObserver::new_with_options(io_cb.as_ref().unchecked_ref(), &opts)
                .ok();
        if let Some(obs) = observer.as_ref() {
            obs.observe(&el);
        }
        let io_cb_cleanup = io_cb;

        // ── Pointer handlers for drag ──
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
                    resolve_collisions(idx, frame_refs, drag_offsets);

                    // Track velocity for momentum fling
                    let now = js_sys::Date::now();
                    let cx = e.client_x() as f64;
                    let cy = e.client_y() as f64;
                    let lt = last_ptr_time.get_untracked();
                    if lt > 0.0 {
                        let dt = (now - lt).max(1.0);
                        let (lx, ly) = last_ptr_pos.get_untracked();
                        let ivx =
                            ((cx - lx) / dt * FLING_VEL_SCALE).clamp(-FLING_VEL_CAP, FLING_VEL_CAP);
                        let ivy =
                            ((cy - ly) / dt * FLING_VEL_SCALE).clamp(-FLING_VEL_CAP, FLING_VEL_CAP);
                        let (pvx, pvy) = fling_vel.get_untracked();
                        fling_vel.set((pvx * 0.4 + ivx * 0.6, pvy * 0.4 + ivy * 0.6));
                    }
                    last_ptr_pos.set((cx, cy));
                    last_ptr_time.set(now);
                }
            });

        let on_up =
            Closure::<dyn Fn(web_sys::PointerEvent)>::new(move |_: web_sys::PointerEvent| {
                if let Some(idx) = active_idx.get_untracked() {
                    active_idx.set(None);
                    if did_move.get_untracked() {
                        let (vx, vy) = fling_vel.get_untracked();
                        if vx.abs() > 0.5 || vy.abs() > 0.5 {
                            // Fling with momentum
                            inertia_idx.set(Some(idx));
                            let vel = Rc::new(Cell::new((vx, vy)));
                            let cb: Rc<Cell<Option<Closure<dyn FnMut(f64)>>>> =
                                Rc::new(Cell::new(None));
                            let cb2 = cb.clone();
                            let vel2 = vel.clone();

                            let anim = Closure::<dyn FnMut(f64)>::new(move |_ts: f64| {
                                if inertia_idx.get_untracked() != Some(idx) {
                                    cb2.set(None);
                                    return;
                                }
                                let (mut vx, mut vy) = vel2.get();
                                drag_offsets[idx].update(|(x, y)| {
                                    *x += vx;
                                    *y += vy;
                                });
                                resolve_collisions(idx, frame_refs, drag_offsets);
                                vx *= FLING_FRICTION;
                                vy *= FLING_FRICTION;
                                vel2.set((vx, vy));

                                if vx.abs() > 0.1 || vy.abs() > 0.1 {
                                    if let Some(w) = web_sys::window() {
                                        let c = cb2.take();
                                        if let Some(ref f) = c {
                                            let _ = w.request_animation_frame(
                                                f.as_ref().unchecked_ref(),
                                            );
                                        }
                                        cb2.set(c);
                                    }
                                } else {
                                    inertia_idx.set(None);
                                    resolve_collisions(idx, frame_refs, drag_offsets);
                                    cb2.set(None);
                                }
                            });

                            if let Some(w) = web_sys::window() {
                                let _ = w.request_animation_frame(anim.as_ref().unchecked_ref());
                            }
                            cb.set(Some(anim));
                        } else {
                            set_timeout(
                                move || resolve_collisions(idx, frame_refs, drag_offsets),
                                std::time::Duration::from_millis(20),
                            );
                        }
                    } else {
                        lightbox_idx.set(Some(idx));
                    }
                }
            });

        let _ = window
            .add_event_listener_with_callback("pointermove", on_move.as_ref().unchecked_ref());
        let _ =
            window.add_event_listener_with_callback("pointerup", on_up.as_ref().unchecked_ref());
        let observer = SendWrapper::new(observer);
        let cleanup_window = SendWrapper::new(cleanup_window);
        let on_move = SendWrapper::new(on_move);
        let on_up = SendWrapper::new(on_up);
        let io_cb_cleanup = SendWrapper::new(io_cb_cleanup);
        on_cleanup(move || {
            if let Some(obs) = observer.as_ref() {
                obs.disconnect();
            }
            let _ = cleanup_window.remove_event_listener_with_callback(
                "pointermove",
                on_move.as_ref().unchecked_ref(),
            );
            let _ = cleanup_window
                .remove_event_listener_with_callback("pointerup", on_up.as_ref().unchecked_ref());
            drop(io_cb_cleanup);
        });
    });

    let open = move |idx: usize| move |_| lightbox_idx.set(Some(idx));

    let heading_style = move || {
        let p = progress.get();
        let opacity = (p / 0.08).min(1.0);
        format!("opacity:{opacity:.3}")
    };

    view! {
        <section class="exhibition-section">
            <Show
                when=move || is_mobile.get()
                fallback=move || {
                    // Desktop: draggable viewport or reduced-motion grid
                    view! {
                        <Show
                            when=move || !reduced_motion.get()
                            fallback=move || {
                                view! {
                                    <div class="exhibition-static-grid">
                                        {GALLERY_IMAGES
                                            .iter()
                                            .enumerate()
                                            .map(|(i, img)| {
                                                view! {
                                                    <div class="exhibition-frame" on:click=open(i)>
                                                        <img
                                                            src=img.src
                                                            alt=img.title
                                                            loading="lazy"
                                                            decoding="async"
                                                            fetchpriority="low"
                                                        />
                                                        <div class="exhibition-caption">
                                                            <span class="exhibition-caption-title">{img.title}</span>
                                                            <span class="exhibition-caption-desc">{img.description}</span>
                                                        </div>
                                                    </div>
                                                }
                                            })
                                            .collect::<Vec<_>>()}
                                    </div>
                                }
                            }
                        >
                            <div node_ref=section_ref class="exhibition-viewport">
                                <div class="exhibition-atmosphere" />
                                <div class="exhibition-vignette" />

                                <div class="exhibition-heading" style=heading_style>
                                    <div class="exhibition-heading-line" />
                                    <h2 class="font-display text-2xl sm:text-3xl text-gold-gradient tracking-[0.15em] uppercase">
                                        "Gallery"
                                    </h2>
                                    <div class="exhibition-heading-line" />
                                </div>

                                {LAYOUTS
                                    .iter()
                                    .zip(GALLERY_IMAGES.iter())
                                    .enumerate()
                                    .map(|(i, (layout, img))| {
                                        let offset = drag_offsets[i];
                                        let z_over = drag_z[i];
                                        let fref = frame_refs[i];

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

                                            let is_active = active_idx.get() == Some(i);
                                            let is_inertia = inertia_idx.get() == Some(i);
                                            let entrance_done = p >= 1.0;
                                            let transition = if !is_active && !is_inertia && entrance_done {
                                                "transition:transform 0.35s cubic-bezier(0.22,1,0.36,1),\
                                                 box-shadow 0.45s ease,border-color 0.45s ease;"
                                            } else if !is_active && !is_inertia {
                                                "transition:box-shadow 0.45s ease,border-color 0.45s ease;"
                                            } else {
                                                ""
                                            };

                                            format!(
                                                "left:{x}%;top:{y}%;width:{w};height:{h};\
                                                 opacity:{op:.3};\
                                                 transform:translate({dx:.1}px,{dy:.1}px) \
                                                 rotate({rot:.2}deg) scale({s:.3});\
                                                 z-index:{z};{transition}",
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

                                        let on_down = move |e: web_sys::PointerEvent| {
                                            e.prevent_default();
                                            inertia_idx.set(None);
                                            active_idx.set(Some(i));
                                            ptr_origin
                                                .set((e.client_x() as f64, e.client_y() as f64));
                                            off_origin.set(offset.get_untracked());
                                            did_move.set(false);
                                            last_ptr_time.set(0.0);
                                            fling_vel.set((0.0, 0.0));
                                            let z = top_z.get_untracked() + 1;
                                            top_z.set(z);
                                            z_over.set(Some(z));
                                        };

                                        view! {
                                            <div
                                                node_ref=fref
                                                class="exhibition-frame"
                                                style=frame_style
                                                on:pointerdown=on_down
                                            >
                                                <img
                                                    src=img.src
                                                    alt=img.title
                                                    loading="lazy"
                                                    decoding="async"
                                                    fetchpriority="low"
                                                    draggable="false"
                                                />
                                                <div class="exhibition-caption">
                                                    <span class="exhibition-caption-title">{img.title}</span>
                                                    <span class="exhibition-caption-desc">{img.description}</span>
                                                </div>
                                            </div>
                                        }
                                    })
                                    .collect::<Vec<_>>()}
                            </div>
                        </Show>
                    }
                }
            >
                // Mobile: horizontal snap-scroll filmstrip
                <div class="py-8 bg-deep">
                    <div class="flex items-center justify-center gap-4 mb-6 px-4">
                        <div class="exhibition-heading-line" />
                        <h2 class="font-display text-xl text-gold-gradient tracking-[0.15em] uppercase">
                            "Gallery"
                        </h2>
                        <div class="exhibition-heading-line" />
                    </div>

                    <div class="exhibition-mobile-scroll">
                        {GALLERY_IMAGES
                            .iter()
                            .enumerate()
                            .map(|(i, img)| {
                                view! {
                                    <div class="exhibition-mobile-card" on:click=open(i)>
                                        <img
                                            src=img.src
                                            alt=img.title
                                            loading="lazy"
                                            decoding="async"
                                            fetchpriority="low"
                                            draggable="false"
                                        />
                                        <div class="exhibition-caption">
                                            <span class="exhibition-caption-title">{img.title}</span>
                                            <span class="exhibition-caption-desc">{img.description}</span>
                                        </div>
                                    </div>
                                }
                            })
                            .collect::<Vec<_>>()}
                    </div>
                </div>
            </Show>

            <Lightbox images=GALLERY_IMAGES />
        </section>
    }
}
