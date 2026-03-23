use leptos::prelude::*;

use super::BuildState;

#[component]
pub fn BuffsPanel() -> impl IntoView {
    let state = expect_context::<BuildState>();

    view! {
        <div>
            <div class="flex items-center gap-2 mb-3">
                <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Buffs"</span>
                <div class="h-px flex-1 bg-border-subtle/50"></div>
            </div>

            <div class="space-y-3">
                <div class="space-y-1.5">
                    <div class="text-[0.55rem] text-text-dim uppercase tracking-wider">"Major IDs"</div>
                    <BuffToggle label="Radiance" detail="+20% positive IDs" signal=state.radiance color="#f5c542" />
                    <BuffToggle label="Divine Honor" detail="+10% positive IDs" signal=state.divine_honor color="#b88cff" />
                </div>

                <div class="space-y-1.5">
                    <div class="text-[0.55rem] text-text-dim uppercase tracking-wider">"Party Buffs"</div>
                    <BuffToggle label="War Scream" detail="+20% resistance" signal=state.war_scream color="#ff7777" />
                    <BuffToggle label="Emboldening Cry" detail="+8% damage, +5% resistance" signal=state.emboldening_cry color="#ff9933" />
                    <BuffToggle label="Vengeful Spirit" detail="+20% damage" signal=state.vengeful_spirit color="#64c8ff" />
                    <BuffToggle label="Fortitude" detail="+40% damage" signal=state.fortitude color="#64ffb4" />
                    <BuffToggle label="Eldritch Call" detail="-15% enemy resistance" signal=state.eldritch_call color="#9632ff" />
                </div>
            </div>
        </div>
    }
}

#[component]
fn BuffToggle(
    label: &'static str,
    detail: &'static str,
    signal: RwSignal<bool>,
    color: &'static str,
) -> impl IntoView {
    view! {
        <button
            class="w-full text-left px-2.5 py-1.5 rounded border transition-colors"
            style=move || {
                if signal.get() {
                    format!("border-color: {color}66; background: {color}18; color: {color}")
                } else {
                    "border-color: rgba(40,44,62,0.7); background: rgba(18,21,33,0.7); color: #8f8d97"
                        .to_string()
                }
            }
            on:click=move |_| signal.update(|v| *v = !*v)
        >
            <div class="flex items-center justify-between gap-2">
                <span class="text-[0.65rem] font-display tracking-wide">{label}</span>
                <span class="text-[0.55rem] font-mono text-right opacity-90">{detail}</span>
            </div>
        </button>
    }
}
