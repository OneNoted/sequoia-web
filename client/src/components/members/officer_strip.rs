use leptos::prelude::*;
use std::cell::Cell;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

use super::member_card::OfficerCard;

pub struct OfficerData {
    pub username: String,
    pub uuid: String,
    pub rank: &'static str,
    pub online: bool,
    pub contributed: i64,
    pub raids: u32,
    pub joined: String,
}

#[derive(Clone, Copy, PartialEq)]
pub enum ScrollDirection {
    Ltr,
    Rtl,
}

#[component]
pub fn OfficerStrip(officers: Vec<OfficerData>, direction: ScrollDirection) -> impl IntoView {
    let container_ref = NodeRef::<leptos::html::Div>::new();
    let track_ref = NodeRef::<leptos::html::Div>::new();

    // Duplicate the list for seamless infinite scroll
    let officers_dup: Vec<OfficerData> = officers
        .iter()
        .chain(officers.iter())
        .map(|o| OfficerData {
            username: o.username.clone(),
            uuid: o.uuid.clone(),
            rank: o.rank,
            online: o.online,
            contributed: o.contributed,
            raids: o.raids,
            joined: o.joined.clone(),
        })
        .collect();

    // JS-driven auto-scroll + mouse/touch drag
    Effect::new(move |_| {
        let Some(container) = container_ref.get() else {
            return;
        };
        let Some(track) = track_ref.get() else { return };
        let container: web_sys::HtmlElement = (*container).clone().into();
        let track: web_sys::HtmlElement = (*track).clone().into();
        let window = web_sys::window().unwrap();

        let speed = match direction {
            ScrollDirection::Ltr => 0.7,
            ScrollDirection::Rtl => -0.7,
        };

        // Shared state via Rc<Cell> (single-threaded JS)
        let pos = Rc::new(Cell::new(0.0f64));
        let dragging = Rc::new(Cell::new(false));
        let drag_start_x = Rc::new(Cell::new(0i32));
        let drag_start_pos = Rc::new(Cell::new(0.0f64));

        // Helper: get half-width (one copy's worth of content)
        let track_hw = track.clone();
        let half_width = move || track_hw.scroll_width() as f64 / 2.0;

        // Helper: wrap position into [0, half) range
        let wrap = |p: f64, half: f64| -> f64 {
            if half <= 0.0 {
                return 0.0;
            }
            let mut v = p % half;
            if v < 0.0 {
                v += half;
            }
            v
        };

        // Helper: apply position to track transform
        let track_apply = track.clone();
        let apply = move |p: f64| {
            track_apply
                .style()
                .set_property("transform", &format!("translateX({}px)", -p))
                .ok();
        };

        // --- Auto-scroll via setInterval (~60fps) ---
        let pos_auto = pos.clone();
        let dragging_auto = dragging.clone();
        let half_auto = half_width.clone();
        let apply_auto = apply.clone();
        let auto_cb = Closure::<dyn Fn()>::new(move || {
            if dragging_auto.get() {
                return;
            }
            let half = half_auto();
            if half <= 0.0 {
                return;
            }
            let p = wrap(pos_auto.get() + speed, half);
            pos_auto.set(p);
            apply_auto(p);
        });
        let _ = window.set_interval_with_callback_and_timeout_and_arguments_0(
            auto_cb.as_ref().unchecked_ref(),
            16,
        );
        auto_cb.forget();

        // --- Mouse drag ---
        let container_md = container.clone();
        let dragging_md = dragging.clone();
        let dx_md = drag_start_x.clone();
        let dp_md = drag_start_pos.clone();
        let pos_md = pos.clone();
        let mousedown =
            Closure::<dyn Fn(web_sys::MouseEvent)>::new(move |e: web_sys::MouseEvent| {
                e.prevent_default();
                dragging_md.set(true);
                dx_md.set(e.client_x());
                dp_md.set(pos_md.get());
                container_md.class_list().add_1("is-dragging").ok();
            });
        container
            .add_event_listener_with_callback("mousedown", mousedown.as_ref().unchecked_ref())
            .ok();
        mousedown.forget();

        let dragging_mm = dragging.clone();
        let dx_mm = drag_start_x.clone();
        let dp_mm = drag_start_pos.clone();
        let pos_mm = pos.clone();
        let half_mm = half_width.clone();
        let apply_mm = apply.clone();
        let mousemove =
            Closure::<dyn Fn(web_sys::MouseEvent)>::new(move |e: web_sys::MouseEvent| {
                if !dragging_mm.get() {
                    return;
                }
                let delta = e.client_x() - dx_mm.get();
                let half = half_mm();
                let p = wrap(dp_mm.get() - delta as f64, half);
                pos_mm.set(p);
                apply_mm(p);
            });
        window
            .add_event_listener_with_callback("mousemove", mousemove.as_ref().unchecked_ref())
            .ok();
        mousemove.forget();

        let container_mu = container.clone();
        let dragging_mu = dragging.clone();
        let mouseup = Closure::<dyn Fn(web_sys::MouseEvent)>::new(move |_: web_sys::MouseEvent| {
            if dragging_mu.get() {
                dragging_mu.set(false);
                container_mu.class_list().remove_1("is-dragging").ok();
            }
        });
        window
            .add_event_listener_with_callback("mouseup", mouseup.as_ref().unchecked_ref())
            .ok();
        mouseup.forget();

        // --- Touch drag ---
        let dragging_ts = dragging.clone();
        let dx_ts = drag_start_x.clone();
        let dp_ts = drag_start_pos.clone();
        let pos_ts = pos.clone();
        let touchstart =
            Closure::<dyn Fn(web_sys::TouchEvent)>::new(move |e: web_sys::TouchEvent| {
                if let Some(touch) = e.touches().get(0) {
                    dragging_ts.set(true);
                    dx_ts.set(touch.client_x());
                    dp_ts.set(pos_ts.get());
                }
            });
        container
            .add_event_listener_with_callback("touchstart", touchstart.as_ref().unchecked_ref())
            .ok();
        touchstart.forget();

        let dragging_tm = dragging.clone();
        let dx_tm = drag_start_x.clone();
        let dp_tm = drag_start_pos.clone();
        let pos_tm = pos.clone();
        let half_tm = half_width.clone();
        let apply_tm = apply.clone();
        let touchmove =
            Closure::<dyn Fn(web_sys::TouchEvent)>::new(move |e: web_sys::TouchEvent| {
                if !dragging_tm.get() {
                    return;
                }
                if let Some(touch) = e.touches().get(0) {
                    let delta = touch.client_x() - dx_tm.get();
                    let half = half_tm();
                    let p = wrap(dp_tm.get() - delta as f64, half);
                    pos_tm.set(p);
                    apply_tm(p);
                }
            });
        container
            .add_event_listener_with_callback("touchmove", touchmove.as_ref().unchecked_ref())
            .ok();
        touchmove.forget();

        let dragging_te = dragging.clone();
        let touchend =
            Closure::<dyn Fn(web_sys::TouchEvent)>::new(move |_: web_sys::TouchEvent| {
                dragging_te.set(false);
            });
        window
            .add_event_listener_with_callback("touchend", touchend.as_ref().unchecked_ref())
            .ok();
        touchend.forget();
    });

    view! {
        <div node_ref=container_ref class="officer-parade py-3">
            <div node_ref=track_ref class="officer-track">
                {officers_dup.into_iter().map(|o| {
                    view! {
                        <OfficerCard
                            username=o.username
                            uuid=o.uuid
                            rank=o.rank
                            online=o.online
                            contributed=o.contributed
                            raids=o.raids
                            joined=o.joined
                        />
                    }
                }).collect::<Vec<_>>()}
            </div>
        </div>
    }
}
