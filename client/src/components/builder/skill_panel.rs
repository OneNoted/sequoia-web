use leptos::prelude::*;

use sequoia_home_shared::builder::stats::BuildStats;
use sequoia_home_shared::builder::types::Element;

use super::BuildState;

#[component]
pub fn SkillPanel(stats: Memo<BuildStats>) -> impl IntoView {
    let state = expect_context::<BuildState>();

    view! {
        <div>
            <div class="flex items-center gap-2 mb-3">
                <span class="text-[0.55rem] font-display text-text-dim tracking-widest uppercase">"Skill Points"</span>
                <div class="h-px flex-1 bg-border-subtle/50"></div>
                <span class="text-[0.55rem] font-mono text-text-dim">
                    {move || {
                        let s = stats.get();
                        format!("{} / {}", s.remaining_skill_points, s.available_skill_points)
                    }}
                    " remaining"
                </span>
            </div>

            <div class="space-y-3">
                {Element::ALL.iter().enumerate().map(|(i, elem)| {
                    let element = *elem;
                    let signal = state.skill_points[i];
                    view! {
                        <SkillSlider
                            element=element
                            manual_sp=signal
                            total=Signal::derive(move || stats.get().total_skill_points[i])
                        />
                    }
                }).collect::<Vec<_>>()}
            </div>
        </div>
    }
}

#[component]
fn SkillSlider(
    element: Element,
    manual_sp: RwSignal<i32>,
    total: Signal<i32>,
) -> impl IntoView {
    let slider_class = match element {
        Element::Earth => "skill-slider-earth",
        Element::Thunder => "skill-slider-thunder",
        Element::Water => "skill-slider-water",
        Element::Fire => "skill-slider-fire",
        Element::Air => "skill-slider-air",
    };

    let fill_pct = move || {
        let val = manual_sp.get().max(0) as f64;
        (val / 150.0 * 100.0).min(100.0)
    };

    view! {
        <div class="flex items-center gap-3">
            // Label
            <span
                class="w-8 text-[0.6rem] font-display tracking-wider"
                style=format!("color: {}", element.color())
            >
                {element.short_name()}
            </span>

            // Slider track
            <div class=format!("flex-1 {slider_class}")>
                <div class="skill-slider-track"
                    on:click=move |ev| {
                        use wasm_bindgen::JsCast;
                        if let Some(target) = ev.current_target() {
                            if let Ok(el) = target.dyn_into::<web_sys::HtmlElement>() {
                                let rect = el.get_bounding_client_rect();
                                let x = ev.client_x() as f64 - rect.left();
                                let pct = (x / rect.width()).clamp(0.0, 1.0);
                                let val = (pct * 150.0).round() as i32;
                                manual_sp.set(val);
                            }
                        }
                    }
                >
                    <div
                        class="skill-slider-fill"
                        style=move || format!("width: {}%", fill_pct())
                    ></div>
                </div>
            </div>

            // Number input
            <input
                type="number"
                min="0"
                max="150"
                class="w-12 bg-surface border border-border-subtle rounded px-1.5 py-1 text-[0.65rem] text-text-primary font-mono text-center focus-ring"
                prop:value=move || manual_sp.get().to_string()
                on:change=move |ev| {
                    let val: String = event_target_value(&ev);
                    if let Ok(n) = val.parse::<i32>() {
                        manual_sp.set(n.clamp(0, 150));
                    }
                }
            />

            // Total (with bonuses)
            <span class="w-10 text-[0.6rem] font-mono text-text-dim text-right">
                {move || {
                    let t = total.get();
                    let m = manual_sp.get();
                    if t != m {
                        format!("({})", t)
                    } else {
                        String::new()
                    }
                }}
            </span>
        </div>
    }
}
