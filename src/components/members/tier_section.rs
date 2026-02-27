use leptos::prelude::*;
use std::collections::HashMap;

use crate::api::types::MemberEntry;
use crate::components::ui::scroll_gallery::ScrollGallery;
use super::member_card::MemberCard;

fn rank_accent_color(rank: &str) -> &'static str {
    match rank {
        "owner" => "via-gold/30",
        "chief" => "via-enchant/30",
        "strategist" => "via-diamond/30",
        _ => "via-border-accent/30",
    }
}

fn rank_display(rank: &str) -> &'static str {
    match rank {
        "owner" => "Owner",
        "chief" => "Chiefs",
        "strategist" => "Strategists",
        "captain" => "Captains",
        "recruiter" => "Recruiters",
        "recruit" => "Recruits",
        _ => "Members",
    }
}

#[component]
pub fn TierSection(
    rank: &'static str,
    members: HashMap<String, MemberEntry>,
) -> impl IntoView {
    let mut sorted: Vec<(String, MemberEntry)> = members.into_iter().collect();
    sorted.sort_by_key(|(_, m)| m.contribution_rank);

    let is_owner = rank == "owner";
    let accent = rank_accent_color(rank);
    let display = rank_display(rank);
    let count = sorted.len();
    let use_carousel = count > 6;

    view! {
        <div class="mb-10">
            <div class="flex items-center gap-3 mb-6">
                <div class=format!(
                    "h-px flex-1 bg-gradient-to-r from-transparent {} to-transparent", accent
                ) />
                <h3 class="font-display text-sm tracking-widest uppercase text-text-secondary">
                    {format!("{display} ({count})")}
                </h3>
                <div class=format!(
                    "h-px flex-1 bg-gradient-to-l from-transparent {} to-transparent", accent
                ) />
            </div>

            {if use_carousel {
                view! {
                    <ScrollGallery>
                        {sorted.into_iter().map(|(username, member)| {
                            view! {
                                <MemberCard
                                    username=username
                                    member=member
                                    rank=rank
                                    large=is_owner
                                />
                            }
                        }).collect::<Vec<_>>()}
                    </ScrollGallery>
                }.into_any()
            } else {
                view! {
                    <div class="flex flex-wrap gap-4 justify-center">
                        {sorted.into_iter().map(|(username, member)| {
                            view! {
                                <MemberCard
                                    username=username
                                    member=member
                                    rank=rank
                                    large=is_owner
                                />
                            }
                        }).collect::<Vec<_>>()}
                    </div>
                }.into_any()
            }}
        </div>
    }
}
