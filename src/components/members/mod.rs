pub mod member_card;
pub mod member_gallery;
pub mod tier_section;

use leptos::prelude::*;

use crate::app::GuildResource;
use crate::components::ui::intersection::use_intersection_observer;
use member_gallery::MemberGallery;
use tier_section::TierSection;

#[component]
pub fn MembersSection() -> impl IntoView {
    let GuildResource(guild) = expect_context::<GuildResource>();
    let (observer_ref, visible) = use_intersection_observer(0.1);

    view! {
        <section id="members" class="section-padding max-w-7xl mx-auto">
            <div node_ref=observer_ref class=move || {
                if visible.get() { "animate-fade-in-up" } else { "opacity-0" }
            }>
                <h2 class="font-display text-2xl sm:text-3xl text-gold-gradient text-center tracking-wide mb-2">
                    "Members"
                </h2>
                <p class="text-text-secondary text-center mb-12 max-w-md mx-auto">
                    "The adventurers who make Sequoia what it is."
                </p>

                <Suspense fallback=move || view! {
                    <div class="flex justify-center">
                        <div class="animate-shimmer h-64 w-full rounded-lg" />
                    </div>
                }>
                    {move || {
                        guild.get().map(|result| match &*result {
                            Ok(data) => {
                                let members = &data.members;
                                view! {
                                    <div>
                                        <TierSection rank="owner" members=members.owner.clone() />
                                        <TierSection rank="chief" members=members.chief.clone() />
                                        <TierSection rank="strategist" members=members.strategist.clone() />
                                        <MemberGallery rank="captain" members=members.captain.clone() />
                                        <MemberGallery rank="recruiter" members=members.recruiter.clone() />
                                        <MemberGallery rank="recruit" members=members.recruit.clone() />
                                    </div>
                                }.into_any()
                            }
                            Err(e) => view! {
                                <p class="text-center text-nether/80 text-sm">{format!("Failed to load members: {e}")}</p>
                            }.into_any(),
                        })
                    }}
                </Suspense>
            </div>
        </section>
    }
}
