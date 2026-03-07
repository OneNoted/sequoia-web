pub mod head_physics;
pub mod member_card;
pub mod officer_strip;

use leptos::prelude::*;
use send_wrapper::SendWrapper;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

use crate::app::GuildResource;
use crate::components::ui::intersection::use_intersection_observer;
use head_physics::{BranchmastersHeadPhysicsOverlay, PhysicsHeadInput};
use officer_strip::{OfficerData, OfficerStrip, ScrollDirection};

/// Merge owner + chief + strategist into a single Vec of OfficerData.
fn collect_officers(data: &crate::api::types::GuildData) -> Vec<OfficerData> {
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
    officers.sort_by_key(|o| match o.rank {
        "owner" => 0,
        "chief" => 1,
        "strategist" => 2,
        _ => 3,
    });

    officers
}

#[component]
pub fn MembersSection() -> impl IntoView {
    let GuildResource(guild) = expect_context::<GuildResource>();
    let (observer_ref, visible) = use_intersection_observer(0.1);
    let easter_egg_active = RwSignal::new(false);
    let title_click_times = Rc::new(RefCell::new(Vec::<f64>::new()));

    let on_title_click = {
        let title_click_times = title_click_times.clone();
        move |_| {
            if easter_egg_active.get_untracked() {
                easter_egg_active.set(false);
                title_click_times.borrow_mut().clear();
                return;
            }

            let Some(window) = web_sys::window() else {
                return;
            };
            let reduced_motion = window
                .match_media("(prefers-reduced-motion: reduce)")
                .ok()
                .flatten()
                .is_some_and(|m| m.matches());
            if reduced_motion {
                return;
            }

            let now = js_sys::Date::now();
            let mut history = title_click_times.borrow_mut();
            history.push(now);
            history.retain(|t| now - *t <= 1800.0);
            if history.len() >= 5 {
                easter_egg_active.set(true);
                history.clear();
            }
        }
    };

    Effect::new(move |_| {
        if !easter_egg_active.get() {
            return;
        }

        let Some(window) = web_sys::window() else {
            return;
        };
        let active = easter_egg_active;
        let handler =
            Closure::<dyn Fn(web_sys::KeyboardEvent)>::new(move |e: web_sys::KeyboardEvent| {
                if e.key() == "Escape" {
                    active.set(false);
                }
            });

        let _ =
            window.add_event_listener_with_callback("keydown", handler.as_ref().unchecked_ref());
        let window = SendWrapper::new(window);
        let handler = SendWrapper::new(handler);

        on_cleanup(move || {
            let _ = window
                .remove_event_listener_with_callback("keydown", handler.as_ref().unchecked_ref());
        });
    });

    view! {
        <section id="members" class="section-padding officer-section">
            <div node_ref=observer_ref class="max-w-7xl mx-auto">
                <div class=move || {
                    if visible.get() { "animate-fade-in-up" } else { "opacity-0" }
                }>
                    <h2
                        id="branchmasters-title"
                        class="section-heading-ambient font-display text-2xl sm:text-3xl text-gold-gradient text-center tracking-wide mb-6 sm:mb-10"
                        on:click=on_title_click
                    >
                        "The Branchmasters"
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
                                    let physics_heads: Vec<PhysicsHeadInput> = all
                                        .iter()
                                        .map(|o| PhysicsHeadInput {
                                            username: o.username.clone(),
                                            uuid: o.uuid.clone(),
                                        })
                                        .collect();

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
                                            <BranchmastersHeadPhysicsOverlay
                                                heads=physics_heads
                                                active=easter_egg_active
                                            />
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
