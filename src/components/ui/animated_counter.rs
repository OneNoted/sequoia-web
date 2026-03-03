use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use send_wrapper::SendWrapper;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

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
        let duration = duration_ms.max(1) as f64;
        let suffix_clone = suffix.clone();

        let Some(window) = web_sys::window() else {
            display.set(format!("{}{}", format_number(target_val), suffix_clone));
            return;
        };

        let start_ts = Rc::new(Cell::new(None::<f64>));
        let raf_id = Rc::new(Cell::new(None::<i32>));

        let start_ts_loop = start_ts.clone();
        let raf_id_loop = raf_id.clone();
        let window_loop = window.clone();

        let frame: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
        let frame_clone = frame.clone();

        *frame.borrow_mut() = Some(Closure::<dyn FnMut(f64)>::new(move |ts: f64| {
            let start = match start_ts_loop.get() {
                Some(v) => v,
                None => {
                    start_ts_loop.set(Some(ts));
                    ts
                }
            };

            let progress = ((ts - start) / duration).min(1.0);
            let eased = 1.0 - (1.0 - progress).powi(3);
            let current = (target_val as f64 * eased) as u64;
            display.set(format!("{}{}", format_number(current), suffix_clone));

            if progress >= 1.0 {
                display.set(format!("{}{}", format_number(target_val), suffix_clone));
                return;
            }

            if let Some(cb) = frame_clone.borrow().as_ref() {
                if let Ok(id) = window_loop.request_animation_frame(cb.as_ref().unchecked_ref()) {
                    raf_id_loop.set(Some(id));
                }
            }
        }));

        if let Some(cb) = frame.borrow().as_ref() {
            if let Ok(id) = window.request_animation_frame(cb.as_ref().unchecked_ref()) {
                raf_id.set(Some(id));
            }
        }
        let window = SendWrapper::new(window);
        let raf_id = SendWrapper::new(raf_id);
        let frame = SendWrapper::new(frame);

        on_cleanup(move || {
            if let Some(id) = raf_id.get() {
                let _ = window.cancel_animation_frame(id);
            }
            frame.borrow_mut().take();
        });
    });

    view! {
        <div node_ref=node_ref class="inline-block">
            <span class="tabular-nums">{move || display.get()}</span>
        </div>
    }
}
