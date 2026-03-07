use leptos::prelude::*;

use crate::app::{OfficerResource, PlayerDataResource};
use crate::components::ui::lazy_image::LazyImage;
use crate::utils::format::{format_date_short, format_xp};

fn head_url(username: &str, uuid: &str, size: u32) -> String {
    format!(
        "/api/member-head/{}/{}/{}",
        username,
        uuid.replace('-', ""),
        size
    )
}

pub fn rank_color_class(rank: &str) -> &'static str {
    match rank {
        "owner" => "rank-owner",
        "chief" => "rank-chief",
        "strategist" => "rank-strategist",
        "captain" => "rank-captain",
        "recruiter" => "rank-recruiter",
        _ => "rank-recruit",
    }
}

fn rank_fallback_bg(rank: &str) -> &'static str {
    match rank {
        "owner" => "bg-gold-dark/40",
        "chief" => "bg-enchant/30",
        "strategist" => "bg-diamond/30",
        "captain" => "bg-lapis/30",
        "recruiter" => "bg-emerald/30",
        _ => "bg-border-subtle",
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

fn rank_border_left(rank: &str) -> &'static str {
    match rank {
        "owner" => "border-l-gold/50",
        "chief" => "border-l-enchant/40",
        "strategist" => "border-l-diamond/40",
        _ => "border-l-border-accent/30",
    }
}

#[component]
pub fn OfficerCard(
    username: String,
    uuid: String,
    rank: &'static str,
    online: bool,
    contributed: i64,
    raids: u32,
    joined: String,
) -> impl IntoView {
    let OfficerResource(officers) = expect_context::<OfficerResource>();
    let PlayerDataResource(player_data) = expect_context::<PlayerDataResource>();

    let uname_display = username.clone();
    let uname_for_officer = username.clone();
    let uname_for_wars = username.clone();
    let profile_url = format!("https://wynncraft.com/stats/player/{username}");
    let head_url = head_url(&username, &uuid, 64);
    let alt_text = format!("{uname_display}'s head");
    let uname_attr_card = username.clone();
    let uname_attr_head = username.clone();
    let xp_str = format_xp(contributed);
    let raids_str = raids.to_string();
    let joined_fallback = format_date_short(&joined);

    let rank_class = rank_color_class(rank);
    let badge_class = rank_badge_color(rank);
    let fallback_bg = rank_fallback_bg(rank);
    let border_left = rank_border_left(rank);

    let officer_title = {
        let uname = uname_for_officer.clone();
        move || {
            officers.get().and_then(|res| {
                res.as_ref()
                    .ok()
                    .and_then(|cfg| cfg.officers.get(&uname).and_then(|o| o.title.clone()))
            })
        }
    };

    let officer_statement = {
        let uname = uname_for_officer.clone();
        move || {
            officers.get().and_then(|res| {
                res.as_ref()
                    .ok()
                    .and_then(|cfg| cfg.officers.get(&uname).and_then(|o| o.statement.clone()))
            })
        }
    };

    let joined_str = {
        let uname = uname_for_officer.clone();
        let joined_fallback = joined_fallback.clone();
        move || {
            officers
                .get()
                .and_then(|res| {
                    res.as_ref().ok().and_then(|cfg| {
                        cfg.officers
                            .get(&uname)
                            .and_then(|o| o.joined_display_override.clone())
                    })
                })
                .unwrap_or_else(|| joined_fallback.clone())
        }
    };

    let wars_str = move || {
        player_data.get().and_then(|res| {
            res.as_ref().ok().and_then(|data| {
                data.players
                    .get(&uname_for_wars)
                    .map(|p| p.global_data.wars.to_string())
            })
        })
    };

    view! {
        <div class=format!(
            "officer-card flex flex-col items-center p-4 rounded-lg bg-surface border border-border-subtle border-l-2 {border_left} w-[160px] sm:w-[200px] flex-shrink-0 {rank_class}"
        ) data-officer-card="true" data-officer-username=uname_attr_card>
            {online.then(|| view! {
                <div class="absolute top-2 right-2 w-2.5 h-2.5 rounded-full bg-emerald status-pulse z-20" title="Online" />
            })}

            <div class="officer-identity">
                <div data-officer-head="true" data-officer-username=uname_attr_head>
                    <LazyImage
                        src=head_url
                        alt=alt_text
                        size_class="w-12 h-12 sm:w-16 sm:h-16"
                        fallback_initial=uname_display.clone()
                        fallback_bg=fallback_bg
                        background_preload=true
                    />
                </div>
                <a
                    class="officer-name font-display text-sm text-text-primary tracking-wide text-center truncate block w-full mt-2 hover:text-gold transition-colors"
                    href=profile_url
                    target="_blank"
                    rel="noopener noreferrer"
                    data-no-drag="true"
                >
                    {uname_display}
                </a>
                <span class=format!(
                    "officer-rank-badge text-xs font-display tracking-widest uppercase px-2 py-0.5 rounded inline-block mt-1 {badge_class}"
                )>
                    {rank}
                </span>
            </div>

            <div class="officer-stats">
                <div class="officer-stats-inner">
                    {move || officer_title().map(|title| view! {
                        <p class="text-xs text-gold/80 font-display tracking-wide mb-1 text-center">{title}</p>
                    })}
                    {move || officer_statement().map(|stmt| view! {
                        <p class="text-xs text-text-secondary/80 italic leading-relaxed border-l-2 border-gold/20 pl-2 mb-1.5">
                            {stmt}
                        </p>
                    })}
                    <div class="space-y-0.5 w-full text-left px-1.5">
                        <div class="flex justify-between items-center text-xs">
                            <span class="text-text-dim">"XP"</span>
                            <span class="text-text-secondary">{xp_str}</span>
                        </div>
                        <div class="flex justify-between items-center text-xs">
                            <span class="text-text-dim">"Wars"</span>
                            <span class="text-text-secondary">{move || wars_str().unwrap_or_else(|| "—".into())}</span>
                        </div>
                        <div class="flex justify-between items-center text-xs">
                            <span class="text-text-dim">"Raids"</span>
                            <span class="text-text-secondary">{raids_str}</span>
                        </div>
                        <div class="flex justify-between items-center text-xs">
                            <span class="text-text-dim">"Joined"</span>
                            <span class="text-text-secondary">{move || joined_str()}</span>
                        </div>
                    </div>
                </div>
            </div>
        </div>
    }
}
