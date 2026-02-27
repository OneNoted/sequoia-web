use leptos::prelude::*;

/// Horizontal snap-scroll container with fade edges.
#[component]
pub fn ScrollGallery(children: Children) -> impl IntoView {
    view! {
        <div class="relative">
            // Left fade
            <div class="absolute left-0 top-0 bottom-0 w-8 bg-gradient-to-r from-abyss to-transparent z-10 pointer-events-none" />
            // Right fade
            <div class="absolute right-0 top-0 bottom-0 w-8 bg-gradient-to-l from-abyss to-transparent z-10 pointer-events-none" />
            <div class="scroll-gallery scrollbar-thin px-4">
                {children()}
            </div>
        </div>
    }
}
