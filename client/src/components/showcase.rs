use std::cell::Cell;
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

use crate::app::LightboxIndex;
use crate::components::gallery::GALLERY_IMAGES;
use crate::components::ui::lightbox::Lightbox;

const N: usize = 14;
const RUNWAY_FACTOR: f64 = 2.0;
const FADE_RANGE: f64 = 0.12;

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
    // 0: Fruma Banner — large hero, left side, enters from left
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
    // 1: Nol Banner — medium, top-right, enters from right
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
    // 2: NoL Chibi Rush — small, center-bottom, enters from below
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
    // 3: Spirits Propaganda — medium, right, enters from right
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
    // 4: Cozy Aspec — small, bottom-left, enters from left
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
    // ── Wave 2 (appear 0.30–0.34): middle cluster ──
    // 5: Nolers II — large, center, enters from above
    FrameLayout {
        x_pct: 28.0,
        y_pct: 22.0,
        w: "clamp(260px, 35vw, 520px)",
        h: "clamp(200px, 30vh, 420px)",
        appear_at: 0.30,
        from_x: 15.0,
        from_y: -100.0,
        drift_x: -0.3,
        drift_y: 0.5,
        z: 5,
    },
    // 6: Nolers III — small, far right, enters from right
    FrameLayout {
        x_pct: 78.0,
        y_pct: 14.0,
        w: "clamp(140px, 18vw, 240px)",
        h: "clamp(120px, 16vh, 210px)",
        appear_at: 0.31,
        from_x: 70.0,
        from_y: -25.0,
        drift_x: -0.6,
        drift_y: 0.3,
        z: 3,
    },
    // 7: TCC Gloating — medium-large, left, enters from left
    FrameLayout {
        x_pct: 2.0,
        y_pct: 34.0,
        w: "clamp(230px, 30vw, 440px)",
        h: "clamp(190px, 28vh, 380px)",
        appear_at: 0.32,
        from_x: -110.0,
        from_y: 0.0,
        drift_x: 0.6,
        drift_y: 0.2,
        z: 6,
    },
    // 8: Anni March — small, bottom-right, enters from below
    FrameLayout {
        x_pct: 54.0,
        y_pct: 68.0,
        w: "clamp(150px, 19vw, 260px)",
        h: "clamp(120px, 17vh, 220px)",
        appear_at: 0.33,
        from_x: 0.0,
        from_y: 90.0,
        drift_x: 0.2,
        drift_y: -0.7,
        z: 4,
    },
    // 9: Anni April — medium, top-center, enters from above
    FrameLayout {
        x_pct: 44.0,
        y_pct: 1.0,
        w: "clamp(190px, 25vw, 360px)",
        h: "clamp(160px, 22vh, 300px)",
        appear_at: 0.34,
        from_x: -20.0,
        from_y: -80.0,
        drift_x: 0.4,
        drift_y: 0.6,
        z: 5,
    },
    // ── Wave 3 (appear 0.60–0.63): final reveal ──
    // 10: Anni June — small, right edge, enters from right
    FrameLayout {
        x_pct: 80.0,
        y_pct: 52.0,
        w: "clamp(140px, 17vw, 240px)",
        h: "clamp(120px, 16vh, 210px)",
        appear_at: 0.60,
        from_x: 60.0,
        from_y: 30.0,
        drift_x: -0.5,
        drift_y: -0.3,
        z: 3,
    },
    // 11: Anni July — medium, mid-left, enters from left
    FrameLayout {
        x_pct: 14.0,
        y_pct: 48.0,
        w: "clamp(200px, 24vw, 360px)",
        h: "clamp(160px, 22vh, 300px)",
        appear_at: 0.61,
        from_x: -90.0,
        from_y: -15.0,
        drift_x: 0.7,
        drift_y: 0.4,
        z: 7,
    },
    // 12: Anni October — small, bottom-center, enters from below
    FrameLayout {
        x_pct: 42.0,
        y_pct: 74.0,
        w: "clamp(140px, 18vw, 250px)",
        h: "clamp(110px, 16vh, 200px)",
        appear_at: 0.62,
        from_x: 15.0,
        from_y: 70.0,
        drift_x: -0.3,
        drift_y: -0.5,
        z: 6,
    },
    // 13: Anni November — medium, upper area, enters from above
    FrameLayout {
        x_pct: 18.0,
        y_pct: 2.0,
        w: "clamp(190px, 24vw, 350px)",
        h: "clamp(150px, 21vh, 280px)",
        appear_at: 0.63,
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
    let runway = RwSignal::new(0.0_f64);
    let reduced_motion = RwSignal::new(false);

    let wrapper_ref = NodeRef::<leptos::html::Div>::new();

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

        let vh = window
            .inner_height()
            .ok()
            .and_then(|v| v.as_f64())
            .unwrap_or(800.0);

        let available_scroll = RUNWAY_FACTOR * vh;
        let wrapper_height = available_scroll + vh;
        runway.set(wrapper_height);

        let available_cell = Rc::new(Cell::new(available_scroll));

        let compute_scroll = {
            let available_cell = available_cell.clone();
            Rc::new(move || {
                let Some(wrapper_el) = wrapper_ref.get() else {
                    return;
                };
                let el: web_sys::Element = (*wrapper_el).clone().into();
                let rect = el.get_bounding_client_rect();
                let wrapper_top = rect.top();

                let avail = available_cell.get();
                let offset = (-wrapper_top).clamp(0.0, avail);
                let p = if avail > 0.0 { offset / avail } else { 0.0 };
                progress.set(p);
            })
        };

        let compute_resize = {
            let available_cell = available_cell.clone();
            let compute_scroll = compute_scroll.clone();
            Rc::new(move || {
                let Some(window) = web_sys::window() else {
                    return;
                };
                let new_vh = window
                    .inner_height()
                    .ok()
                    .and_then(|v| v.as_f64())
                    .unwrap_or(800.0);

                let new_avail = RUNWAY_FACTOR * new_vh;
                let new_wrapper_h = new_avail + new_vh;

                available_cell.set(new_avail);
                runway.set(new_wrapper_h);

                compute_scroll();
            })
        };

        compute_scroll();

        let c1 = compute_scroll.clone();
        let c2 = compute_resize;
        let on_scroll = Closure::<dyn Fn()>::new(move || c1());
        let on_resize = Closure::<dyn Fn()>::new(move || c2());
        let _ =
            window.add_event_listener_with_callback("scroll", on_scroll.as_ref().unchecked_ref());
        let _ =
            window.add_event_listener_with_callback("resize", on_resize.as_ref().unchecked_ref());
        on_scroll.forget();
        on_resize.forget();
    });

    let open = move |idx: usize| move |_| lightbox_idx.set(Some(idx));

    let runway_style = move || format!("height:{:.0}px", runway.get());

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
                <div node_ref=wrapper_ref style=runway_style>
                    <div class="showcase-viewport">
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
                </div>
            </Show>

            <Lightbox images=GALLERY_IMAGES />
        </section>
    }
}
