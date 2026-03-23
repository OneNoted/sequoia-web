use leptos::prelude::*;

use super::intersection::use_intersection_observer;
use crate::utils::format::format_number;

/// Animated count-up that triggers when scrolled into view.
#[component]
pub fn AnimatedCounter(
    #[prop(into)] target: u64,
    #[prop(default = 1200)] duration_ms: u32,
    #[prop(optional, into)] suffix: String,
) -> impl IntoView {
    let (node_ref, visible) = use_intersection_observer(0.3);
    let display = RwSignal::new("0".to_string());

    Effect::new(move |_| {
        if !visible.get() {
            return;
        }
        let target_val = target;
        let dur = duration_ms;
        let suffix_clone = suffix.clone();

        // Animate over ~duration_ms using requestAnimationFrame
        wasm_bindgen_futures::spawn_local(async move {
            let start = js_sys::Date::now();
            loop {
                let elapsed = js_sys::Date::now() - start;
                let progress = (elapsed / dur as f64).min(1.0);
                // Ease-out cubic
                let eased = 1.0 - (1.0 - progress).powi(3);
                let current = (target_val as f64 * eased) as u64;
                display.set(format!("{}{}", format_number(current), suffix_clone));

                if progress >= 1.0 {
                    display.set(format!("{}{}", format_number(target_val), suffix_clone));
                    break;
                }

                // Yield to next frame
                gloo_timers::future::TimeoutFuture::new(16).await;
            }
        });
    });

    view! {
        <div node_ref=node_ref class="inline-block">
            <span class="tabular-nums">{move || display.get()}</span>
        </div>
    }
}
