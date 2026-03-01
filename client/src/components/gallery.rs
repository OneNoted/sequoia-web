use std::cell::Cell;
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

use crate::app::LightboxIndex;
use crate::components::ui::intersection::use_intersection_observer;
use crate::components::ui::lightbox::{GalleryImage, Lightbox};

const FILMSTRIP_DRAG_THRESHOLD: i32 = 6;
const FILMSTRIP_FRICTION: f64 = 0.92;
const FILMSTRIP_EDGE_BOUNCE: f64 = 0.35;

pub static GALLERY_IMAGES: &[GalleryImage] = &[
    GalleryImage {
        src: "/images/fruma_banner.png",
        title: "Fruma Banner",
        description: "Guild event artwork — the Fruma expedition.",
    },
    GalleryImage {
        src: "/images/nol_banner.png",
        title: "Nol Banner",
        description: "Nest of the Grootslangs guild raid art.",
    },
    GalleryImage {
        src: "/images/nol_chibi_rush_all.png",
        title: "NoL Rush",
        description: "Chibi raid rush — all hands on deck.",
    },
    GalleryImage {
        src: "/images/spirits_propaganda_chibis.png",
        title: "Spirits Propaganda",
        description: "Festival of the Spirits chibi propaganda poster.",
    },
    GalleryImage {
        src: "/images/cozy_aspec.png",
        title: "Cozy Aspec",
        description: "Cozy community art piece.",
    },
    GalleryImage {
        src: "/images/nolers2.png",
        title: "Nolers II",
        description: "Community art — Nolers series.",
    },
    GalleryImage {
        src: "/images/nolers3.png",
        title: "Nolers III",
        description: "Community art — Nolers series continued.",
    },
    GalleryImage {
        src: "/images/tcc_gloating_rights.png",
        title: "TCC Gloating Rights",
        description: "The Canyon Colossus — earned bragging rights.",
    },
    GalleryImage {
        src: "/images/anni_march_page.png",
        title: "Anniversary — March",
        description: "Guild anniversary comic page.",
    },
    GalleryImage {
        src: "/images/anni_april_page.png",
        title: "Anniversary — April",
        description: "Guild anniversary comic page.",
    },
    GalleryImage {
        src: "/images/anni_june_page.png",
        title: "Anniversary — June",
        description: "Guild anniversary comic page.",
    },
    GalleryImage {
        src: "/images/anni_july_page.png",
        title: "Anniversary — July",
        description: "Guild anniversary comic page.",
    },
    GalleryImage {
        src: "/images/anni_oct_1_page.png",
        title: "Anniversary — October",
        description: "Guild anniversary comic page.",
    },
    GalleryImage {
        src: "/images/anni_nov_page.png",
        title: "Anniversary — November",
        description: "Guild anniversary comic page.",
    },
];

#[component]
pub fn Gallery() -> impl IntoView {
    let LightboxIndex(lightbox_idx) = expect_context::<LightboxIndex>();
    let (observer_ref, visible) = use_intersection_observer(0.1);
    let filmstrip_ref = NodeRef::<leptos::html::Div>::new();
    let suppress_click_until = RwSignal::new(0.0_f64);

    Effect::new(move |_| {
        let Some(filmstrip) = filmstrip_ref.get() else {
            return;
        };
        let filmstrip: web_sys::HtmlElement = (*filmstrip).clone().into();
        let Some(window) = web_sys::window() else {
            return;
        };

        let dragging = Rc::new(Cell::new(false));
        let moved = Rc::new(Cell::new(false));
        let start_x = Rc::new(Cell::new(0_i32));
        let start_scroll = Rc::new(Cell::new(0_i32));
        let last_x = Rc::new(Cell::new(0_i32));
        let velocity = Rc::new(Cell::new(0.0_f64));

        // Inertial movement after release with light edge bounce.
        let filmstrip_tick = filmstrip.clone();
        let velocity_tick = velocity.clone();
        let dragging_tick = dragging.clone();
        let tick = Closure::<dyn Fn()>::new(move || {
            if dragging_tick.get() {
                return;
            }

            let mut v = velocity_tick.get();
            if v.abs() < 0.05 {
                velocity_tick.set(0.0);
                return;
            }

            let max_scroll =
                (filmstrip_tick.scroll_width() - filmstrip_tick.client_width()).max(0) as f64;
            let current = filmstrip_tick.scroll_left() as f64;
            let mut next = current + v;

            if next < 0.0 {
                next = 0.0;
                v = -v * FILMSTRIP_EDGE_BOUNCE;
            } else if next > max_scroll {
                next = max_scroll;
                v = -v * FILMSTRIP_EDGE_BOUNCE;
            }

            filmstrip_tick.set_scroll_left(next.round() as i32);
            velocity_tick.set(v * FILMSTRIP_FRICTION);
        });
        let _ = window.set_interval_with_callback_and_timeout_and_arguments_0(
            tick.as_ref().unchecked_ref(),
            16,
        );
        tick.forget();

        let filmstrip_md = filmstrip.clone();
        let dragging_md = dragging.clone();
        let moved_md = moved.clone();
        let start_x_md = start_x.clone();
        let start_scroll_md = start_scroll.clone();
        let last_x_md = last_x.clone();
        let velocity_md = velocity.clone();
        let mousedown =
            Closure::<dyn Fn(web_sys::MouseEvent)>::new(move |e: web_sys::MouseEvent| {
                e.prevent_default();
                dragging_md.set(true);
                moved_md.set(false);
                start_x_md.set(e.client_x());
                start_scroll_md.set(filmstrip_md.scroll_left());
                last_x_md.set(e.client_x());
                velocity_md.set(0.0);
                filmstrip_md.class_list().add_1("is-dragging").ok();
            });
        filmstrip
            .add_event_listener_with_callback("mousedown", mousedown.as_ref().unchecked_ref())
            .ok();
        mousedown.forget();

        let filmstrip_mm = filmstrip.clone();
        let dragging_mm = dragging.clone();
        let moved_mm = moved.clone();
        let start_x_mm = start_x.clone();
        let start_scroll_mm = start_scroll.clone();
        let last_x_mm = last_x.clone();
        let velocity_mm = velocity.clone();
        let mousemove =
            Closure::<dyn Fn(web_sys::MouseEvent)>::new(move |e: web_sys::MouseEvent| {
                if !dragging_mm.get() {
                    return;
                }

                let delta = e.client_x() - start_x_mm.get();
                if delta.abs() > FILMSTRIP_DRAG_THRESHOLD {
                    moved_mm.set(true);
                }

                let max_scroll =
                    (filmstrip_mm.scroll_width() - filmstrip_mm.client_width()).max(0) as f64;
                let mut target = start_scroll_mm.get() as f64 - delta as f64;

                if target < 0.0 {
                    target *= 0.35;
                } else if target > max_scroll {
                    target = max_scroll + (target - max_scroll) * 0.35;
                }

                filmstrip_mm.set_scroll_left(target.round() as i32);

                let dx = e.client_x() - last_x_mm.get();
                let instantaneous_velocity = -(dx as f64);
                velocity_mm.set(velocity_mm.get() * 0.7 + instantaneous_velocity * 0.3);
                last_x_mm.set(e.client_x());
            });
        window
            .add_event_listener_with_callback("mousemove", mousemove.as_ref().unchecked_ref())
            .ok();
        mousemove.forget();

        let filmstrip_mu = filmstrip.clone();
        let dragging_mu = dragging.clone();
        let moved_mu = moved.clone();
        let suppress_mu = suppress_click_until;
        let mouseup = Closure::<dyn Fn(web_sys::MouseEvent)>::new(move |_: web_sys::MouseEvent| {
            if !dragging_mu.get() {
                return;
            }

            dragging_mu.set(false);
            filmstrip_mu.class_list().remove_1("is-dragging").ok();
            if moved_mu.get() {
                suppress_mu.set(js_sys::Date::now() + 180.0);
            }
            moved_mu.set(false);
        });
        window
            .add_event_listener_with_callback("mouseup", mouseup.as_ref().unchecked_ref())
            .ok();
        mouseup.forget();

        let filmstrip_ts = filmstrip.clone();
        let dragging_ts = dragging.clone();
        let moved_ts = moved.clone();
        let start_x_ts = start_x.clone();
        let start_scroll_ts = start_scroll.clone();
        let last_x_ts = last_x.clone();
        let velocity_ts = velocity.clone();
        let touchstart =
            Closure::<dyn Fn(web_sys::TouchEvent)>::new(move |e: web_sys::TouchEvent| {
                if let Some(touch) = e.touches().get(0) {
                    dragging_ts.set(true);
                    moved_ts.set(false);
                    start_x_ts.set(touch.client_x());
                    start_scroll_ts.set(filmstrip_ts.scroll_left());
                    last_x_ts.set(touch.client_x());
                    velocity_ts.set(0.0);
                    filmstrip_ts.class_list().add_1("is-dragging").ok();
                }
            });
        filmstrip
            .add_event_listener_with_callback("touchstart", touchstart.as_ref().unchecked_ref())
            .ok();
        touchstart.forget();

        let filmstrip_tm = filmstrip.clone();
        let dragging_tm = dragging.clone();
        let moved_tm = moved.clone();
        let start_x_tm = start_x.clone();
        let start_scroll_tm = start_scroll.clone();
        let last_x_tm = last_x.clone();
        let velocity_tm = velocity.clone();
        let touchmove =
            Closure::<dyn Fn(web_sys::TouchEvent)>::new(move |e: web_sys::TouchEvent| {
                if !dragging_tm.get() {
                    return;
                }
                let Some(touch) = e.touches().get(0) else {
                    return;
                };

                let delta = touch.client_x() - start_x_tm.get();
                if delta.abs() > FILMSTRIP_DRAG_THRESHOLD {
                    moved_tm.set(true);
                }

                let max_scroll =
                    (filmstrip_tm.scroll_width() - filmstrip_tm.client_width()).max(0) as f64;
                let mut target = start_scroll_tm.get() as f64 - delta as f64;

                if target < 0.0 {
                    target *= 0.35;
                } else if target > max_scroll {
                    target = max_scroll + (target - max_scroll) * 0.35;
                }

                filmstrip_tm.set_scroll_left(target.round() as i32);

                let dx = touch.client_x() - last_x_tm.get();
                let instantaneous_velocity = -(dx as f64);
                velocity_tm.set(velocity_tm.get() * 0.7 + instantaneous_velocity * 0.3);
                last_x_tm.set(touch.client_x());

                if moved_tm.get() {
                    e.prevent_default();
                }
            });
        filmstrip
            .add_event_listener_with_callback("touchmove", touchmove.as_ref().unchecked_ref())
            .ok();
        touchmove.forget();

        let filmstrip_te = filmstrip.clone();
        let dragging_te = dragging.clone();
        let moved_te = moved.clone();
        let suppress_te = suppress_click_until;
        let touchend =
            Closure::<dyn Fn(web_sys::TouchEvent)>::new(move |_: web_sys::TouchEvent| {
                if !dragging_te.get() {
                    return;
                }

                dragging_te.set(false);
                filmstrip_te.class_list().remove_1("is-dragging").ok();
                if moved_te.get() {
                    suppress_te.set(js_sys::Date::now() + 180.0);
                }
                moved_te.set(false);
            });
        window
            .add_event_listener_with_callback("touchend", touchend.as_ref().unchecked_ref())
            .ok();
        touchend.forget();
    });

    let featured = &GALLERY_IMAGES[0];
    let filmstrip = &GALLERY_IMAGES[1..];

    view! {
        <section id="gallery" class="section-padding bg-deep">
            <div node_ref=observer_ref class="max-w-7xl mx-auto">
                <div class=move || {
                    if visible.get() { "animate-fade-in-up" } else { "opacity-0" }
                }>
                    <h2 class="font-display text-2xl sm:text-3xl text-gold-gradient text-center tracking-wide mb-12">
                        "Community Art"
                    </h2>

                    // Featured hero image
                    <div
                        class="gallery-featured mb-8 cursor-pointer group"
                        on:click=move |_| lightbox_idx.set(Some(0))
                    >
                        <div class="relative">
                            <img
                                src=featured.src
                                alt=featured.title
                                class="w-full block max-h-[500px] object-cover transition-transform duration-700 group-hover:scale-[1.02]"
                                loading="lazy"
                            />
                            <div class="absolute inset-0 bg-gradient-to-t from-abyss/80 via-abyss/20 to-transparent" />
                            <div class="absolute bottom-0 left-0 right-0 p-6 sm:p-8">
                                <h3 class="font-display text-lg sm:text-xl text-gold tracking-wide">{featured.title}</h3>
                                <p class="text-text-secondary text-sm mt-1">{featured.description}</p>
                            </div>
                        </div>
                    </div>

                    // Filmstrip
                    <div node_ref=filmstrip_ref class="filmstrip">
                        {filmstrip.iter().enumerate().map(|(i, img)| {
                            let idx = i + 1; // offset by 1 since featured is index 0
                            let suppress_click_until = suppress_click_until;
                            let open = move |_| {
                                if js_sys::Date::now() < suppress_click_until.get() {
                                    return;
                                }
                                lightbox_idx.set(Some(idx));
                            };
                            view! {
                                <div
                                    class="filmstrip-item group"
                                    on:click=open
                                >
                                    <img
                                        src=img.src
                                        alt=img.title
                                        class="h-full w-auto block object-cover"
                                        loading="lazy"
                                        draggable="false"
                                    />
                                    <div class="absolute inset-0 bg-gradient-to-t from-abyss/80 via-transparent to-transparent opacity-0 group-hover:opacity-100 transition-opacity duration-300" />
                                    <div class="absolute bottom-0 left-0 right-0 p-3 translate-y-full group-hover:translate-y-0 transition-transform duration-300">
                                        <h4 class="font-display text-xs text-gold tracking-wide">{img.title}</h4>
                                        <p class="text-[11px] text-text-secondary mt-0.5">{img.description}</p>
                                    </div>
                                </div>
                            }
                        }).collect::<Vec<_>>()}
                    </div>
                </div>
            </div>

            <Lightbox images=GALLERY_IMAGES />
        </section>
    }
}
