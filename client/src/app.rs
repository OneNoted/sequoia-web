use leptos::prelude::*;
use leptos_router::components::{Route, Router, Routes};
use leptos_router::hooks::use_params_map;
use leptos_router::path;

use sequoia_home_shared::{PlayersResponse, UserInfo};

use crate::api::auth::get_current_user;
use crate::api::types::GuildData;
use crate::api::wynncraft::{fetch_guild, fetch_guild_raid_completions, fetch_players};
use crate::components::builder::BuilderPage;
use crate::components::compare::ComparePage;
use crate::components::crafter::CrafterPage;
use crate::components::home::HomePage;
use crate::components::items::ItemsPage;
use crate::components::nav::Nav;
use crate::components::wiki::WikiIndex;
use crate::components::wiki::article_view::WikiArticlePage;
use crate::config::officers::{OfficerConfig, fetch_officers};

/// Newtype wrappers for distinct context types.
#[derive(Clone, Copy)]
pub struct GuildResource(pub LocalResource<Result<GuildData, String>>);

#[derive(Clone, Copy)]
pub struct OfficerResource(pub LocalResource<Result<OfficerConfig, String>>);

#[derive(Clone, Copy)]
pub struct PlayerDataResource(pub LocalResource<Result<PlayersResponse, String>>);

#[derive(Clone, Copy)]
pub struct RaidCompletionsResource(pub LocalResource<Result<u64, String>>);

/// Lightbox image index.
#[derive(Clone, Copy)]
pub struct LightboxIndex(pub RwSignal<Option<usize>>);

/// Current authenticated user context.
#[derive(Clone, Copy)]
pub struct CurrentUser(pub LocalResource<Result<Option<UserInfo>, String>>);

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
    let raid_completions_resource = LocalResource::new(move || fetch_guild_raid_completions());
    let user_resource = LocalResource::new(move || get_current_user());

    provide_context(GuildResource(guild_resource));
    provide_context(OfficerResource(officer_resource));
    provide_context(PlayerDataResource(player_data_resource));
    provide_context(RaidCompletionsResource(raid_completions_resource));
    provide_context(LightboxIndex(RwSignal::new(None)));
    provide_context(CurrentUser(user_resource));

    // Remove loading shell once WASM mounts
    remove_loading_shell();

    view! {
        <Router>
            <Nav />
            <main class="min-h-screen bg-abyss">
                <Routes fallback=|| view! { <p class="text-text-secondary p-8">"Page not found."</p> }>
                    <Route path=path!("/") view=HomePage />
                    <Route path=path!("/guides") view=WikiIndex />
                    <Route path=path!("/guides/:slug") view=WikiArticlePage />
                    <Route path=path!("/wiki") view=LegacyWikiIndexRedirect />
                    <Route path=path!("/wiki/:slug") view=LegacyWikiArticleRedirect />
                    <Route path=path!("/items") view=ItemsPage />
                    <Route path=path!("/builder") view=BuilderPage />
                    <Route path=path!("/crafter") view=CrafterPage />
                    <Route path=path!("/compare") view=ComparePage />
                </Routes>
            </main>
        </Router>
    }
}

#[component]
fn LegacyWikiIndexRedirect() -> impl IntoView {
    Effect::new(|_| {
        if let Some(w) = web_sys::window() {
            let _ = w.location().set_href("/guides");
        }
    });

    view! { <p class="text-text-secondary p-8">"Redirecting to Guides..."</p> }
}

#[component]
fn LegacyWikiArticleRedirect() -> impl IntoView {
    let params = use_params_map();
    Effect::new(move |_| {
        let slug = params.read().get("slug").unwrap_or_default();
        if let Some(w) = web_sys::window() {
            let _ = w.location().set_href(&format!("/guides/{slug}"));
        }
    });

    view! { <p class="text-text-secondary p-8">"Redirecting to Guides..."</p> }
}
