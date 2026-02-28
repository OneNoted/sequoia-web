use leptos::prelude::*;

use crate::app::LightboxIndex;
use crate::components::ui::intersection::use_intersection_observer;
use crate::components::ui::lightbox::{GalleryImage, Lightbox};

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
                    <div class="filmstrip">
                        {filmstrip.iter().enumerate().map(|(i, img)| {
                            let idx = i + 1; // offset by 1 since featured is index 0
                            let open = move |_| lightbox_idx.set(Some(idx));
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
