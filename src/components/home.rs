use leptos::prelude::*;

use super::chibi_parade::ChibiParade;
use super::footer::Footer;
use super::hero::Hero;
use super::members::MembersSection;
use super::recruitment::Recruitment;
use super::services::Services;
use super::exhibition::Exhibition;
use super::stats::Stats;

#[component]
pub fn HomePage() -> impl IntoView {
    view! {
        <Hero />
        <Services />
        <Stats />
        <ChibiParade />
        <MembersSection />
        <Exhibition />
        <Recruitment />
        <Footer />
    }
}
