use leptos::prelude::*;

use crate::api::types::MemberEntry;
use crate::app::{OfficerResource, SelectedMember};
use crate::utils::format::{format_date_short, format_xp};

fn crafatar_url(uuid: &str) -> String {
    format!(
        "https://crafatar.com/renders/head/{}?scale=4&overlay",
        uuid.replace('-', "")
    )
}

fn rank_color_class(rank: &str) -> &'static str {
    match rank {
        "owner" => "rank-owner",
        "chief" => "rank-chief",
        "strategist" => "rank-strategist",
        "captain" => "rank-captain",
        "recruiter" => "rank-recruiter",
        _ => "rank-recruit",
    }
}

fn rank_badge_color(rank: &str) -> &'static str {
    match rank {
        "owner" => "bg-gold/20 text-gold",
        "chief" => "bg-enchant/20 text-enchant",
        "strategist" => "bg-diamond/20 text-diamond",
        "captain" => "bg-lapis/20 text-lapis",
        "recruiter" => "bg-emerald/20 text-emerald",
        _ => "bg-border-subtle text-text-dim",
    }
}

#[component]
pub fn MemberCard(
    username: String,
    member: MemberEntry,
    rank: &'static str,
    #[prop(default = false)] large: bool,
) -> impl IntoView {
    let SelectedMember(selected) = expect_context::<SelectedMember>();
    let OfficerResource(officers) = expect_context::<OfficerResource>();

    let uname_display = username.clone();
    let uname_for_click = username.clone();
    let uname_for_expanded = username.clone();
    let uname_for_officer = username.clone();
    let uuid = member.uuid.clone();
    let is_online = member.online;
    let contributed = member.contributed;
    let joined = member.joined.clone();
    let raids_total = member.guild_raids.as_ref().map(|r| r.total).unwrap_or(0);

    let head_url = crafatar_url(&uuid);
    let alt_text = format!("{uname_display}'s head");
    let xp_str = format_xp(contributed);
    let raids_str = raids_total.to_string();
    let joined_str = format_date_short(&joined);

    let is_expanded = Memo::new(move |_| {
        selected.get().as_deref() == Some(uname_for_expanded.as_str())
    });

    let on_click = move |_| {
        let uname = uname_for_click.clone();
        selected.update(|s| {
            if s.as_deref() == Some(uname.as_str()) {
                *s = None;
            } else {
                *s = Some(uname);
            }
        });
    };

    let card_size = if large { "w-44 sm:w-52" } else { "w-36 sm:w-40" };
    let head_size = if large { "w-20 h-20" } else { "w-14 h-14" };

    let rank_class = rank_color_class(rank);
    let badge_class = rank_badge_color(rank);

    view! {
        <div
            class=format!(
                "relative flex flex-col items-center gap-2 p-4 rounded-lg bg-surface border border-border-subtle cursor-pointer card-hover {card_size} {rank_class}"
            )
            on:click=on_click
        >
            {is_online.then(|| view! {
                <div class="absolute top-2 right-2 w-2.5 h-2.5 rounded-full bg-emerald status-pulse" title="Online" />
            })}

            <img
                src=head_url
                alt=alt_text
                class=format!("{head_size} rounded-sm drop-shadow-[0_2px_8px_rgba(0,0,0,0.4)]")
                loading="lazy"
                style="image-rendering: pixelated;"
            />

            <span class="font-display text-sm text-text-primary tracking-wide text-center truncate w-full">
                {uname_display}
            </span>

            <span class=format!(
                "text-[10px] font-display tracking-widest uppercase px-2 py-0.5 rounded {badge_class}"
            )>
                {rank}
            </span>

            {move || {
                is_expanded.get().then(|| {
                    let uname = uname_for_officer.clone();
                    let statement = officers.get().and_then(|res| {
                        res.as_ref().ok().and_then(|cfg| {
                            cfg.officers.get(&uname).and_then(|o| o.statement.clone())
                        })
                    });

                    view! {
                        <div class="w-full mt-2 pt-2 border-t border-border-subtle space-y-1.5 animate-fade-in-up text-left">
                            <div class="flex justify-between text-xs">
                                <span class="text-text-dim">"XP"</span>
                                <span class="text-text-secondary">{xp_str.clone()}</span>
                            </div>
                            <div class="flex justify-between text-xs">
                                <span class="text-text-dim">"Raids"</span>
                                <span class="text-text-secondary">{raids_str.clone()}</span>
                            </div>
                            <div class="flex justify-between text-xs">
                                <span class="text-text-dim">"Joined"</span>
                                <span class="text-text-secondary">{joined_str.clone()}</span>
                            </div>
                            {statement.map(|stmt| view! {
                                <p class="mt-2 text-xs text-text-secondary/80 italic leading-relaxed border-l-2 border-gold/20 pl-2">
                                    {stmt}
                                </p>
                            })}
                        </div>
                    }
                })
            }}
        </div>
    }
}
