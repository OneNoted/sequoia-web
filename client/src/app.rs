use leptos::prelude::*;

use sequoia_home_shared::PlayersResponse;

use crate::api::types::GuildData;
use crate::api::wynncraft::{fetch_guild, fetch_players};
use crate::components::chibi_parade::ChibiParade;
use crate::components::footer::Footer;
use crate::components::gallery::Gallery;
use crate::components::hero::Hero;
use crate::components::members::MembersSection;
use crate::components::recruitment::Recruitment;
use crate::components::services::Services;
use crate::components::stats::Stats;
use crate::config::officers::{OfficerConfig, fetch_officers};

/// Newtype wrappers for distinct context types.
#[derive(Clone, Copy)]
pub struct GuildResource(pub LocalResource<Result<GuildData, String>>);

#[derive(Clone, Copy)]
pub struct OfficerResource(pub LocalResource<Result<OfficerConfig, String>>);

#[derive(Clone, Copy)]
pub struct PlayerDataResource(pub LocalResource<Result<PlayersResponse, String>>);

/// Lightbox image index.
#[derive(Clone, Copy)]
pub struct LightboxIndex(pub RwSignal<Option<usize>>);

fn remove_loading_shell() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };
    if let Some(shell) = document.get_element_by_id("app-loading-shell") {
        shell.remove();
    }
}

#[component]
pub fn App() -> impl IntoView {
    let guild_resource = LocalResource::new(move || fetch_guild());
    let officer_resource = LocalResource::new(move || fetch_officers());
    let player_data_resource = LocalResource::new(move || fetch_players());

    provide_context(GuildResource(guild_resource));
    provide_context(OfficerResource(officer_resource));
    provide_context(PlayerDataResource(player_data_resource));
    provide_context(LightboxIndex(RwSignal::new(None)));

    // Remove loading shell once WASM mounts
    remove_loading_shell();

    view! {
        <div class="min-h-screen bg-abyss">
            <Hero />
            <Services />
            <Stats />
            <ChibiParade />
            <MembersSection />
            <Gallery />
            <Recruitment />
            <Footer />
        </div>
    }
}
