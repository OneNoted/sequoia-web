pub mod member_card;
pub mod officer_strip;

use leptos::prelude::*;

use crate::app::GuildResource;
use crate::components::ui::intersection::use_intersection_observer;
use officer_strip::{OfficerData, OfficerStrip, ScrollDirection};

/// Merge owner + chief + strategist into a single Vec of OfficerData.
fn collect_officers(
    data: &crate::api::types::GuildData,
) -> Vec<OfficerData> {
    let mut officers = Vec::new();

    for (username, m) in &data.members.owner {
        officers.push(OfficerData {
            username: username.clone(),
            uuid: m.uuid.clone(),
            rank: "owner",
            online: m.online,
            contributed: m.contributed,
            raids: m.guild_raids.as_ref().map(|r| r.total).unwrap_or(0),
            joined: m.joined.clone(),
        });
    }
    for (username, m) in &data.members.chief {
        officers.push(OfficerData {
            username: username.clone(),
            uuid: m.uuid.clone(),
            rank: "chief",
            online: m.online,
            contributed: m.contributed,
            raids: m.guild_raids.as_ref().map(|r| r.total).unwrap_or(0),
            joined: m.joined.clone(),
        });
    }
    for (username, m) in &data.members.strategist {
        officers.push(OfficerData {
            username: username.clone(),
            uuid: m.uuid.clone(),
            rank: "strategist",
            online: m.online,
            contributed: m.contributed,
            raids: m.guild_raids.as_ref().map(|r| r.total).unwrap_or(0),
            joined: m.joined.clone(),
        });
    }

    // Sort by contribution rank (most contributed first)
    officers.sort_by_key(|o| {
        match o.rank {
            "owner" => 0,
            "chief" => 1,
            "strategist" => 2,
            _ => 3,
        }
    });

    officers
}

#[component]
pub fn MembersSection() -> impl IntoView {
    let GuildResource(guild) = expect_context::<GuildResource>();
    let (observer_ref, visible) = use_intersection_observer(0.1);

    view! {
        <section id="members" class="section-padding officer-section">
            <div node_ref=observer_ref class="max-w-7xl mx-auto">
                <div class=move || {
                    if visible.get() { "animate-fade-in-up" } else { "opacity-0" }
                }>
                    <h2 class="font-display text-2xl sm:text-3xl text-gold-gradient text-center tracking-wide mb-10">
                        "The Officers"
                    </h2>

                    <Suspense fallback=move || view! {
                        <div class="flex justify-center">
                            <div class="animate-shimmer h-64 w-full rounded-lg" />
                        </div>
                    }>
                        {move || {
                            guild.get().map(|result| match &*result {
                                Ok(data) => {
                                    let all = collect_officers(data);

                                    // Split roughly in half for two strips
                                    let mid = (all.len() + 1) / 2;
                                    let strip1: Vec<OfficerData> = all.iter().take(mid).map(|o| OfficerData {
                                        username: o.username.clone(),
                                        uuid: o.uuid.clone(),
                                        rank: o.rank,
                                        online: o.online,
                                        contributed: o.contributed,
                                        raids: o.raids,
                                        joined: o.joined.clone(),
                                    }).collect();
                                    let strip2: Vec<OfficerData> = all.iter().skip(mid).map(|o| OfficerData {
                                        username: o.username.clone(),
                                        uuid: o.uuid.clone(),
                                        rank: o.rank,
                                        online: o.online,
                                        contributed: o.contributed,
                                        raids: o.raids,
                                        joined: o.joined.clone(),
                                    }).collect();

                                    view! {
                                        <div>
                                            <OfficerStrip officers=strip1 direction=ScrollDirection::Ltr />
                                            <div class="divider-gold my-4" />
                                            <OfficerStrip officers=strip2 direction=ScrollDirection::Rtl />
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
            </div>
        </section>
    }
}
