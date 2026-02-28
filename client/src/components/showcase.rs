use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

use crate::app::LightboxIndex;
use crate::components::gallery::GALLERY_IMAGES;
use crate::components::ui::lightbox::Lightbox;

/// Inline style for scroll-driven parallax.
/// `progress` ∈ [-1.5, 1.5] where 0 = centered in viewport.
/// `strength` is max displacement in vw; sign controls drift direction.
fn scroll_style(progress: f64, strength: f64) -> String {
    let tx = progress * strength;
    let opacity = (1.3 - progress.abs()).clamp(0.0, 1.0);
    let scale = 1.0 - progress.abs() * 0.04;
    format!(
        "transform:translateX({tx:.2}vw) scale({scale:.3});opacity:{opacity:.2};will-change:transform,opacity"
    )
}

#[component]
pub fn Showcase() -> impl IntoView {
    let LightboxIndex(lightbox_idx) = expect_context::<LightboxIndex>();

    let refs: [NodeRef<leptos::html::Div>; 7] = std::array::from_fn(|_| NodeRef::new());
    let sigs: [(ReadSignal<f64>, WriteSignal<f64>); 7] = std::array::from_fn(|_| signal(0.0));
    let writers: [WriteSignal<f64>; 7] = std::array::from_fn(|i| sigs[i].1);

    // Single scroll+resize listener that updates all 7 progress signals
    {
        let refs = refs;
        let writers = writers;
        Effect::new(move |_| {
            let Some(window) = web_sys::window() else { return };

            // Respect prefers-reduced-motion — signals stay at 0 → static layout
            let dominated = window
                .match_media("(prefers-reduced-motion: reduce)")
                .ok()
                .flatten()
                .is_some_and(|m| m.matches());
            if dominated {
                return;
            }

            let compute: Rc<dyn Fn()> = Rc::new(move || {
                let vh = web_sys::window()
                    .and_then(|w| w.inner_height().ok())
                    .and_then(|v| v.as_f64())
                    .unwrap_or(800.0);
                let vp_center = vh / 2.0;
                for (i, nr) in refs.iter().enumerate() {
                    if let Some(el) = nr.get() {
                        let el: web_sys::Element = (*el).clone().into();
                        let rect = el.get_bounding_client_rect();
                        let el_center = rect.top() + rect.height() / 2.0;
                        let p = (vp_center - el_center) / vp_center;
                        writers[i].set(p.clamp(-1.5, 1.5));
                    }
                }
            });

            compute();

            let c1 = compute.clone();
            let c2 = compute;
            let on_scroll = Closure::<dyn Fn()>::new(move || c1());
            let on_resize = Closure::<dyn Fn()>::new(move || c2());
            let _ = window
                .add_event_listener_with_callback("scroll", on_scroll.as_ref().unchecked_ref());
            let _ = window
                .add_event_listener_with_callback("resize", on_resize.as_ref().unchecked_ref());
            on_scroll.forget();
            on_resize.forget();
        });
    }

    let open = move |idx: usize| move |_| lightbox_idx.set(Some(idx));

    view! {
        <section class="bg-deep overflow-hidden">
            <div class="max-w-7xl mx-auto px-4 sm:px-6 py-24 space-y-24">

                // Group 1: Hero — drifts left → right
                <div node_ref=refs[0]>
                    <div style=move || scroll_style(sigs[0].0.get(), 6.0)>
                        <div class="showcase-item showcase-item-hero cursor-pointer" on:click=open(0)>
                            <img src=GALLERY_IMAGES[0].src alt=GALLERY_IMAGES[0].title class="showcase-img" loading="lazy" />
                            <div class="showcase-vignette" />
                        </div>
                    </div>
                </div>

                // Group 2: Duo — drifts right → left
                <div node_ref=refs[1]>
                    <div class="grid grid-cols-1 md:grid-cols-3 gap-6" style=move || scroll_style(sigs[1].0.get(), -7.0)>
                        <div class="showcase-item showcase-item-tall md:col-span-2 cursor-pointer" on:click=open(1)>
                            <img src=GALLERY_IMAGES[1].src alt=GALLERY_IMAGES[1].title class="showcase-img" loading="lazy" />
                            <div class="showcase-vignette" />
                        </div>
                        <div class="showcase-item showcase-item-tall cursor-pointer" on:click=open(3)>
                            <img src=GALLERY_IMAGES[3].src alt=GALLERY_IMAGES[3].title class="showcase-img" loading="lazy" />
                            <div class="showcase-vignette" />
                        </div>
                    </div>
                </div>

                // Group 3: Strip — drifts left → right
                <div node_ref=refs[2]>
                    <div style=move || scroll_style(sigs[2].0.get(), 6.0)>
                        <div class="showcase-item showcase-item-wide cursor-pointer" on:click=open(2)>
                            <img src=GALLERY_IMAGES[2].src alt=GALLERY_IMAGES[2].title class="showcase-img" loading="lazy" />
                            <div class="showcase-vignette" />
                        </div>
                    </div>
                </div>

                // Group 4: Triple — drifts right → left
                <div node_ref=refs[3]>
                    <div class="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 gap-6" style=move || scroll_style(sigs[3].0.get(), -7.0)>
                        <div class="showcase-item showcase-item-med cursor-pointer" on:click=open(4)>
                            <img src=GALLERY_IMAGES[4].src alt=GALLERY_IMAGES[4].title class="showcase-img" loading="lazy" />
                            <div class="showcase-vignette" />
                        </div>
                        <div class="showcase-item showcase-item-med cursor-pointer" on:click=open(5)>
                            <img src=GALLERY_IMAGES[5].src alt=GALLERY_IMAGES[5].title class="showcase-img" loading="lazy" />
                            <div class="showcase-vignette" />
                        </div>
                        <div class="showcase-item showcase-item-med cursor-pointer" on:click=open(6)>
                            <img src=GALLERY_IMAGES[6].src alt=GALLERY_IMAGES[6].title class="showcase-img" loading="lazy" />
                            <div class="showcase-vignette" />
                        </div>
                    </div>
                </div>

                // Group 5: Accent — drifts left → right
                <div node_ref=refs[4]>
                    <div class="flex justify-center" style=move || scroll_style(sigs[4].0.get(), 8.0)>
                        <div class="showcase-item showcase-item-med w-full md:w-2/3 cursor-pointer" on:click=open(7)>
                            <img src=GALLERY_IMAGES[7].src alt=GALLERY_IMAGES[7].title class="showcase-img" loading="lazy" />
                            <div class="showcase-vignette" />
                        </div>
                    </div>
                </div>

                // Group 6: Comics A — drifts right → left
                <div node_ref=refs[5]>
                    <div class="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 gap-6" style=move || scroll_style(sigs[5].0.get(), -7.0)>
                        <div class="showcase-item showcase-item-med cursor-pointer" on:click=open(8)>
                            <img src=GALLERY_IMAGES[8].src alt=GALLERY_IMAGES[8].title class="showcase-img" loading="lazy" />
                            <div class="showcase-vignette" />
                        </div>
                        <div class="showcase-item showcase-item-med cursor-pointer" on:click=open(9)>
                            <img src=GALLERY_IMAGES[9].src alt=GALLERY_IMAGES[9].title class="showcase-img" loading="lazy" />
                            <div class="showcase-vignette" />
                        </div>
                        <div class="showcase-item showcase-item-med cursor-pointer" on:click=open(10)>
                            <img src=GALLERY_IMAGES[10].src alt=GALLERY_IMAGES[10].title class="showcase-img" loading="lazy" />
                            <div class="showcase-vignette" />
                        </div>
                    </div>
                </div>

                // Group 7: Comics B — drifts left → right
                <div node_ref=refs[6]>
                    <div class="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 gap-6" style=move || scroll_style(sigs[6].0.get(), 7.0)>
                        <div class="showcase-item showcase-item-med cursor-pointer" on:click=open(11)>
                            <img src=GALLERY_IMAGES[11].src alt=GALLERY_IMAGES[11].title class="showcase-img" loading="lazy" />
                            <div class="showcase-vignette" />
                        </div>
                        <div class="showcase-item showcase-item-med cursor-pointer" on:click=open(12)>
                            <img src=GALLERY_IMAGES[12].src alt=GALLERY_IMAGES[12].title class="showcase-img" loading="lazy" />
                            <div class="showcase-vignette" />
                        </div>
                        <div class="showcase-item showcase-item-med cursor-pointer" on:click=open(13)>
                            <img src=GALLERY_IMAGES[13].src alt=GALLERY_IMAGES[13].title class="showcase-img" loading="lazy" />
                            <div class="showcase-vignette" />
                        </div>
                    </div>
                </div>

            </div>

            <Lightbox images=GALLERY_IMAGES />
        </section>
    }
}
