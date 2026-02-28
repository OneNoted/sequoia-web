use leptos::prelude::*;

use crate::app::LightboxIndex;
use crate::components::gallery::GALLERY_IMAGES;
use crate::components::ui::intersection::use_intersection_observer;
use crate::components::ui::lightbox::Lightbox;

fn showcase_anim(visible: bool, anim: &str, delay: &str) -> String {
    if visible {
        if delay.is_empty() {
            anim.to_string()
        } else {
            format!("{anim} {delay}")
        }
    } else {
        "opacity-0".to_string()
    }
}

#[component]
pub fn Showcase() -> impl IntoView {
    let LightboxIndex(lightbox_idx) = expect_context::<LightboxIndex>();

    let (ref1, vis1) = use_intersection_observer(0.1);
    let (ref2, vis2) = use_intersection_observer(0.1);
    let (ref3, vis3) = use_intersection_observer(0.1);
    let (ref4, vis4) = use_intersection_observer(0.1);
    let (ref5, vis5) = use_intersection_observer(0.1);
    let (ref6, vis6) = use_intersection_observer(0.1);
    let (ref7, vis7) = use_intersection_observer(0.1);

    let open = move |idx: usize| move |_| lightbox_idx.set(Some(idx));

    view! {
        <section class="bg-deep">
            <div class="max-w-7xl mx-auto px-4 sm:px-6 py-24 space-y-20">

                // Group 1: Hero — full-width banner
                <div node_ref=ref1>
                    <div
                        class=move || format!("showcase-item showcase-item-hero cursor-pointer {}",
                            showcase_anim(vis1.get(), "animate-slide-in-left", ""))
                        on:click=open(0)
                    >
                        <img src=GALLERY_IMAGES[0].src alt=GALLERY_IMAGES[0].title class="showcase-img" loading="lazy" />
                        <div class="showcase-vignette" />
                    </div>
                </div>

                // Group 2: Duo — 2-col + 1-col
                <div node_ref=ref2 class="grid grid-cols-1 md:grid-cols-3 gap-6">
                    <div
                        class=move || format!("showcase-item showcase-item-tall md:col-span-2 cursor-pointer {}",
                            showcase_anim(vis2.get(), "animate-slide-in-left", ""))
                        on:click=open(1)
                    >
                        <img src=GALLERY_IMAGES[1].src alt=GALLERY_IMAGES[1].title class="showcase-img" loading="lazy" />
                        <div class="showcase-vignette" />
                    </div>
                    <div
                        class=move || format!("showcase-item showcase-item-tall cursor-pointer {}",
                            showcase_anim(vis2.get(), "animate-slide-in-right", "delay-200"))
                        on:click=open(3)
                    >
                        <img src=GALLERY_IMAGES[3].src alt=GALLERY_IMAGES[3].title class="showcase-img" loading="lazy" />
                        <div class="showcase-vignette" />
                    </div>
                </div>

                // Group 3: Strip — full-width panoramic
                <div node_ref=ref3>
                    <div
                        class=move || format!("showcase-item showcase-item-wide cursor-pointer {}",
                            showcase_anim(vis3.get(), "animate-slide-in-right", ""))
                        on:click=open(2)
                    >
                        <img src=GALLERY_IMAGES[2].src alt=GALLERY_IMAGES[2].title class="showcase-img" loading="lazy" />
                        <div class="showcase-vignette" />
                    </div>
                </div>

                // Group 4: Triple — all from left, staggered
                <div node_ref=ref4 class="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 gap-6">
                    <div
                        class=move || format!("showcase-item showcase-item-med cursor-pointer {}",
                            showcase_anim(vis4.get(), "animate-slide-in-left", ""))
                        on:click=open(4)
                    >
                        <img src=GALLERY_IMAGES[4].src alt=GALLERY_IMAGES[4].title class="showcase-img" loading="lazy" />
                        <div class="showcase-vignette" />
                    </div>
                    <div
                        class=move || format!("showcase-item showcase-item-med cursor-pointer {}",
                            showcase_anim(vis4.get(), "animate-slide-in-left", "delay-200"))
                        on:click=open(5)
                    >
                        <img src=GALLERY_IMAGES[5].src alt=GALLERY_IMAGES[5].title class="showcase-img" loading="lazy" />
                        <div class="showcase-vignette" />
                    </div>
                    <div
                        class=move || format!("showcase-item showcase-item-med cursor-pointer {}",
                            showcase_anim(vis4.get(), "animate-slide-in-left", "delay-400"))
                        on:click=open(6)
                    >
                        <img src=GALLERY_IMAGES[6].src alt=GALLERY_IMAGES[6].title class="showcase-img" loading="lazy" />
                        <div class="showcase-vignette" />
                    </div>
                </div>

                // Group 5: Accent — centered, from right
                <div node_ref=ref5 class="flex justify-center">
                    <div
                        class=move || format!("showcase-item showcase-item-med w-full md:w-2/3 cursor-pointer {}",
                            showcase_anim(vis5.get(), "animate-slide-in-right", ""))
                        on:click=open(7)
                    >
                        <img src=GALLERY_IMAGES[7].src alt=GALLERY_IMAGES[7].title class="showcase-img" loading="lazy" />
                        <div class="showcase-vignette" />
                    </div>
                </div>

                // Group 6: Comics A — all from left, staggered
                <div node_ref=ref6 class="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 gap-6">
                    <div
                        class=move || format!("showcase-item showcase-item-med cursor-pointer {}",
                            showcase_anim(vis6.get(), "animate-slide-in-left", ""))
                        on:click=open(8)
                    >
                        <img src=GALLERY_IMAGES[8].src alt=GALLERY_IMAGES[8].title class="showcase-img" loading="lazy" />
                        <div class="showcase-vignette" />
                    </div>
                    <div
                        class=move || format!("showcase-item showcase-item-med cursor-pointer {}",
                            showcase_anim(vis6.get(), "animate-slide-in-left", "delay-200"))
                        on:click=open(9)
                    >
                        <img src=GALLERY_IMAGES[9].src alt=GALLERY_IMAGES[9].title class="showcase-img" loading="lazy" />
                        <div class="showcase-vignette" />
                    </div>
                    <div
                        class=move || format!("showcase-item showcase-item-med cursor-pointer {}",
                            showcase_anim(vis6.get(), "animate-slide-in-left", "delay-400"))
                        on:click=open(10)
                    >
                        <img src=GALLERY_IMAGES[10].src alt=GALLERY_IMAGES[10].title class="showcase-img" loading="lazy" />
                        <div class="showcase-vignette" />
                    </div>
                </div>

                // Group 7: Comics B — all from right, staggered
                <div node_ref=ref7 class="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 gap-6">
                    <div
                        class=move || format!("showcase-item showcase-item-med cursor-pointer {}",
                            showcase_anim(vis7.get(), "animate-slide-in-right", ""))
                        on:click=open(11)
                    >
                        <img src=GALLERY_IMAGES[11].src alt=GALLERY_IMAGES[11].title class="showcase-img" loading="lazy" />
                        <div class="showcase-vignette" />
                    </div>
                    <div
                        class=move || format!("showcase-item showcase-item-med cursor-pointer {}",
                            showcase_anim(vis7.get(), "animate-slide-in-right", "delay-200"))
                        on:click=open(12)
                    >
                        <img src=GALLERY_IMAGES[12].src alt=GALLERY_IMAGES[12].title class="showcase-img" loading="lazy" />
                        <div class="showcase-vignette" />
                    </div>
                    <div
                        class=move || format!("showcase-item showcase-item-med cursor-pointer {}",
                            showcase_anim(vis7.get(), "animate-slide-in-right", "delay-400"))
                        on:click=open(13)
                    >
                        <img src=GALLERY_IMAGES[13].src alt=GALLERY_IMAGES[13].title class="showcase-img" loading="lazy" />
                        <div class="showcase-vignette" />
                    </div>
                </div>

            </div>

            <Lightbox images=GALLERY_IMAGES />
        </section>
    }
}
