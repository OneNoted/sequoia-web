use leptos::prelude::*;
use std::collections::HashMap;

use crate::api::types::MemberEntry;
use crate::components::ui::scroll_gallery::ScrollGallery;
use super::member_card::MemberCard;

/// Horizontal scroll gallery for non-officer ranks (captains, recruiters, recruits).
#[component]
pub fn MemberGallery(
    rank: &'static str,
    members: HashMap<String, MemberEntry>,
) -> impl IntoView {
    let mut sorted: Vec<(String, MemberEntry)> = members.into_iter().collect();
    sorted.sort_by_key(|(_, m)| m.contribution_rank);

    let rank_label = match rank {
        "captain" => "Captains",
        "recruiter" => "Recruiters",
        "recruit" => "Recruits",
        _ => rank,
    };

    if sorted.is_empty() {
        return view! { <div /> }.into_any();
    }

    view! {
        <div class="mb-8">
            <h4 class="font-display text-xs tracking-widest uppercase text-text-dim mb-4 px-4">
                {format!("{rank_label} ({})", sorted.len())}
            </h4>
            <ScrollGallery>
                {sorted.into_iter().map(|(username, member)| {
                    view! {
                        <MemberCard
                            username=username
                            member=member
                            rank=rank
                        />
                    }
                }).collect::<Vec<_>>()}
            </ScrollGallery>
        </div>
    }.into_any()
}
