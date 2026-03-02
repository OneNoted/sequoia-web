use leptos::prelude::*;

use super::ui::intersection::use_intersection_observer;

#[component]
pub fn Recruitment() -> impl IntoView {
    let (observer_ref, visible) = use_intersection_observer(0.15);

    view! {
        <section id="join" class="recruit-zone">
            <div node_ref=observer_ref class="recruit-inner">
                <div class=move || {
                    if visible.get() { "animate-fade-in-up" } else { "opacity-0" }
                }>
                    <div class="recruit-rule" />
                    <a
                        href="https://discord.gg/seq"
                        target="_blank"
                        rel="noopener"
                        class="apply-now-cta"
                    >
                        "Apply now"
                    </a>
                    <p class="recruit-sub">"Join us on Discord"</p>
                </div>
            </div>
        </section>
    }
}
