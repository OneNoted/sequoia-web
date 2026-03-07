use leptos::prelude::*;
use send_wrapper::SendWrapper;
use std::cell::{Cell, RefCell};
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

fn wrap_position(p: f64, half: f64) -> f64 {
    if half <= 0.0 {
        return 0.0;
    }
    let mut v = p % half;
    if v < 0.0 {
        v += half;
    }
    v
}

fn started_on_interactive_target(target: Option<web_sys::EventTarget>) -> bool {
    let Some(target) = target else { return false };
    let Ok(element) = target.dyn_into::<web_sys::Element>() else {
        return false;
    };

    element
        .closest("a,button,input,select,textarea,label,[data-no-drag]")
        .ok()
        .flatten()
        .is_some()
}

fn closest_officer_card(target: Option<web_sys::EventTarget>) -> Option<web_sys::Element> {
    let target = target?;
    let element = target.dyn_into::<web_sys::Element>().ok()?;
    element.closest("[data-officer-card='true']").ok().flatten()
}

fn set_locked_hover_card(
    locked_card: &Rc<RefCell<Option<web_sys::Element>>>,
    next_card: Option<web_sys::Element>,
) {
    if let Some(prev) = locked_card.borrow_mut().take() {
        let _ = prev.class_list().remove_1("drag-hover-lock");
    }

    if let Some(card) = next_card {
        let _ = card.class_list().add_1("drag-hover-lock");
        *locked_card.borrow_mut() = Some(card);
    }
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
        let Some(window) = web_sys::window() else {
            return;
        };

        let speed_px_per_sec = match direction {
            ScrollDirection::Ltr => 42.0,
            ScrollDirection::Rtl => -42.0,
        };

        // Shared state via Rc<Cell> (single-threaded JS)
        let pos = Rc::new(Cell::new(0.0f64));
        let dragging = Rc::new(Cell::new(false));
        let locked_hover_card = Rc::new(RefCell::new(None::<web_sys::Element>));
        let drag_start_x = Rc::new(Cell::new(0i32));
        let drag_start_y = Rc::new(Cell::new(0i32));
        let drag_start_pos = Rc::new(Cell::new(0.0f64));
        let dpr = Rc::new(Cell::new(window.device_pixel_ratio().max(1.0)));

        // Cached half-width (one copy's worth of content) to avoid per-frame layout reads.
        let track_hw = track.clone();
        let half_width_px = Rc::new(Cell::new(0.0f64));
        let half_width_set = half_width_px.clone();
        let recalc_half_width = Rc::new(move || {
            let half = track_hw.scroll_width() as f64 / 2.0;
            half_width_set.set(half.max(0.0));
        });
        (recalc_half_width.as_ref())();

        // Helper: apply position to track transform
        let track_apply = track.clone();
        let dpr_apply = dpr.clone();
        let last_applied = Rc::new(Cell::new(f64::NAN));
        let last_applied_for_apply = last_applied.clone();
        let apply = move |p: f64| {
            // Snap to physical pixels to reduce text shimmer on transformed cards.
            let scale = dpr_apply.get();
            let snapped = (p * scale).round() / scale;
            if (snapped - last_applied_for_apply.get()).abs() < 0.001 {
                return;
            }
            last_applied_for_apply.set(snapped);
            let _ = track_apply.style().set_property(
                "transform",
                &format!("translate3d({snapped:.3}px, 0, 0)", snapped = -snapped),
            );
        };

        // Pause auto-scroll when strip is out of viewport.
        let is_visible = Rc::new(Cell::new(true));
        let is_visible_sig = is_visible.clone();
        let io_cb = Closure::<dyn Fn(js_sys::Array, web_sys::IntersectionObserver)>::new(
            move |entries: js_sys::Array, _observer: web_sys::IntersectionObserver| {
                for entry in entries.iter() {
                    if let Ok(e) = entry.dyn_into::<web_sys::IntersectionObserverEntry>() {
                        is_visible_sig.set(e.is_intersecting());
                    }
                }
            },
        );
        let io_opts = web_sys::IntersectionObserverInit::new();
        io_opts.set_threshold(&wasm_bindgen::JsValue::from_f64(0.05));
        let observer = web_sys::IntersectionObserver::new_with_options(
            io_cb.as_ref().unchecked_ref(),
            &io_opts,
        )
        .ok();
        if let Some(obs) = observer.as_ref() {
            let container_el: web_sys::Element = container.clone().into();
            obs.observe(&container_el);
        }

        // Auto-scroll via requestAnimationFrame.
        let raf_id = Rc::new(Cell::new(None::<i32>));
        let raf_id_loop = raf_id.clone();
        let last_ts = Rc::new(Cell::new(None::<f64>));
        let last_ts_loop = last_ts.clone();
        let last_measure_ts = Rc::new(Cell::new(-1000.0_f64));

        let pos_auto = pos.clone();
        let dragging_auto = dragging.clone();
        let half_auto = half_width_px.clone();
        let recalc_half_width_auto = recalc_half_width.clone();
        let last_measure_ts_loop = last_measure_ts.clone();
        let apply_auto = apply.clone();
        let visible_auto = is_visible.clone();
        let window_for_loop = window.clone();

        let raf_loop: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
        let raf_loop_clone = raf_loop.clone();
        *raf_loop.borrow_mut() = Some(Closure::<dyn FnMut(f64)>::new(move |ts: f64| {
            let frame_dt_ms = match last_ts_loop.get() {
                Some(prev) => (ts - prev).clamp(0.0, 64.0),
                None => 16.0,
            };
            last_ts_loop.set(Some(ts));

            // Re-measure occasionally to pick up async content/font/layout changes
            // without forcing layout reads every frame.
            let needs_remeasure =
                half_auto.get() <= 0.0 || (ts - last_measure_ts_loop.get()) >= 800.0;
            if needs_remeasure {
                (recalc_half_width_auto.as_ref())();
                last_measure_ts_loop.set(ts);
                let half = half_auto.get();
                if half > 0.0 {
                    let p = wrap_position(pos_auto.get(), half);
                    pos_auto.set(p);
                    apply_auto(p);
                }
            }

            if !dragging_auto.get() && visible_auto.get() {
                let half = half_auto.get();
                if half > 0.0 {
                    let delta = speed_px_per_sec * (frame_dt_ms / 1000.0);
                    let p = wrap_position(pos_auto.get() + delta, half);
                    pos_auto.set(p);
                    apply_auto(p);
                }
            }

            if let Some(cb) = raf_loop_clone.borrow().as_ref() {
                if let Ok(id) = window_for_loop.request_animation_frame(cb.as_ref().unchecked_ref())
                {
                    raf_id_loop.set(Some(id));
                }
            }
        }));

        if let Some(cb) = raf_loop.borrow().as_ref() {
            if let Ok(id) = window.request_animation_frame(cb.as_ref().unchecked_ref()) {
                raf_id.set(Some(id));
            }
        }

        // Keep position and pixel snapping coherent during viewport resizes.
        let pos_resize = pos.clone();
        let half_resize = half_width_px.clone();
        let recalc_half_width_resize = recalc_half_width.clone();
        let apply_resize = apply.clone();
        let dpr_resize = dpr.clone();
        let last_ts_resize = last_ts.clone();
        let last_measure_ts_resize = last_measure_ts.clone();
        let window_resize = window.clone();
        let on_resize = Closure::<dyn Fn()>::new(move || {
            dpr_resize.set(window_resize.device_pixel_ratio().max(1.0));
            (recalc_half_width_resize.as_ref())();
            let half = half_resize.get();
            if half > 0.0 {
                let p = wrap_position(pos_resize.get(), half);
                pos_resize.set(p);
                apply_resize(p);
            }
            // Reset timers so we don't apply oversized deltas after a resize.
            last_ts_resize.set(None);
            last_measure_ts_resize.set(-1000.0);
        });
        let _ =
            window.add_event_listener_with_callback("resize", on_resize.as_ref().unchecked_ref());

        // --- Mouse drag ---
        let container_md = container.clone();
        let dragging_md = dragging.clone();
        let dx_md = drag_start_x.clone();
        let dp_md = drag_start_pos.clone();
        let pos_md = pos.clone();
        let locked_hover_card_md = locked_hover_card.clone();
        let recalc_half_width_md = recalc_half_width.clone();
        let mousedown =
            Closure::<dyn Fn(web_sys::MouseEvent)>::new(move |e: web_sys::MouseEvent| {
                if e.button() != 0 {
                    return;
                }
                if started_on_interactive_target(e.target()) {
                    return;
                }
                e.prevent_default();
                (recalc_half_width_md.as_ref())();
                dragging_md.set(true);
                dx_md.set(e.client_x());
                dp_md.set(pos_md.get());
                set_locked_hover_card(&locked_hover_card_md, closest_officer_card(e.target()));
                let _ = container_md.class_list().add_1("is-dragging");
            });
        let _ = container
            .add_event_listener_with_callback("mousedown", mousedown.as_ref().unchecked_ref());

        let dragging_mm = dragging.clone();
        let dx_mm = drag_start_x.clone();
        let dp_mm = drag_start_pos.clone();
        let pos_mm = pos.clone();
        let half_mm = half_width_px.clone();
        let apply_mm = apply.clone();
        let mousemove =
            Closure::<dyn Fn(web_sys::MouseEvent)>::new(move |e: web_sys::MouseEvent| {
                if !dragging_mm.get() {
                    return;
                }
                let delta = e.client_x() - dx_mm.get();
                let half = half_mm.get();
                let p = wrap_position(dp_mm.get() - delta as f64, half);
                pos_mm.set(p);
                apply_mm(p);
            });
        let _ = window
            .add_event_listener_with_callback("mousemove", mousemove.as_ref().unchecked_ref());

        let container_mu = container.clone();
        let dragging_mu = dragging.clone();
        let locked_hover_card_mu = locked_hover_card.clone();
        let mouseup = Closure::<dyn Fn(web_sys::MouseEvent)>::new(move |_: web_sys::MouseEvent| {
            if dragging_mu.get() {
                dragging_mu.set(false);
                let _ = container_mu.class_list().remove_1("is-dragging");
            }
            set_locked_hover_card(&locked_hover_card_mu, None);
        });
        let _ =
            window.add_event_listener_with_callback("mouseup", mouseup.as_ref().unchecked_ref());

        // --- Touch drag ---
        let container_ts = container.clone();
        let dragging_ts = dragging.clone();
        let dx_ts = drag_start_x.clone();
        let dy_ts = drag_start_y.clone();
        let dp_ts = drag_start_pos.clone();
        let pos_ts = pos.clone();
        let locked_hover_card_ts = locked_hover_card.clone();
        let recalc_half_width_ts = recalc_half_width.clone();
        let touchstart =
            Closure::<dyn Fn(web_sys::TouchEvent)>::new(move |e: web_sys::TouchEvent| {
                if started_on_interactive_target(e.target()) {
                    return;
                }
                if let Some(touch) = e.touches().get(0) {
                    (recalc_half_width_ts.as_ref())();
                    dragging_ts.set(true);
                    dx_ts.set(touch.client_x());
                    dy_ts.set(touch.client_y());
                    dp_ts.set(pos_ts.get());
                    set_locked_hover_card(&locked_hover_card_ts, closest_officer_card(e.target()));
                    let _ = container_ts.class_list().add_1("is-dragging");
                }
            });
        let _ = container
            .add_event_listener_with_callback("touchstart", touchstart.as_ref().unchecked_ref());

        let dragging_tm = dragging.clone();
        let dx_tm = drag_start_x.clone();
        let dy_tm = drag_start_y.clone();
        let dp_tm = drag_start_pos.clone();
        let pos_tm = pos.clone();
        let half_tm = half_width_px.clone();
        let apply_tm = apply.clone();
        let touchmove =
            Closure::<dyn Fn(web_sys::TouchEvent)>::new(move |e: web_sys::TouchEvent| {
                if !dragging_tm.get() {
                    return;
                }
                if let Some(touch) = e.touches().get(0) {
                    let delta_x = touch.client_x() - dx_tm.get();
                    let delta_y = touch.client_y() - dy_tm.get();
                    // Intercept only predominantly-horizontal drags.
                    if delta_x.abs() > 4 && delta_x.abs() > delta_y.abs() {
                        e.prevent_default();
                    }
                    let half = half_tm.get();
                    let p = wrap_position(dp_tm.get() - delta_x as f64, half);
                    pos_tm.set(p);
                    apply_tm(p);
                }
            });
        let _ = container
            .add_event_listener_with_callback("touchmove", touchmove.as_ref().unchecked_ref());

        let container_te = container.clone();
        let dragging_te = dragging.clone();
        let locked_hover_card_te = locked_hover_card.clone();
        let touchend =
            Closure::<dyn Fn(web_sys::TouchEvent)>::new(move |_: web_sys::TouchEvent| {
                dragging_te.set(false);
                let _ = container_te.class_list().remove_1("is-dragging");
                set_locked_hover_card(&locked_hover_card_te, None);
            });
        let _ =
            window.add_event_listener_with_callback("touchend", touchend.as_ref().unchecked_ref());

        let window = SendWrapper::new(window);
        let raf_id = SendWrapper::new(raf_id);
        let raf_loop = SendWrapper::new(raf_loop);
        let observer = SendWrapper::new(observer);
        let io_cb = SendWrapper::new(io_cb);
        let container = SendWrapper::new(container);
        let locked_hover_card = SendWrapper::new(locked_hover_card);
        let mousedown = SendWrapper::new(mousedown);
        let mousemove = SendWrapper::new(mousemove);
        let mouseup = SendWrapper::new(mouseup);
        let touchstart = SendWrapper::new(touchstart);
        let touchmove = SendWrapper::new(touchmove);
        let touchend = SendWrapper::new(touchend);
        let on_resize = SendWrapper::new(on_resize);

        on_cleanup(move || {
            if let Some(id) = raf_id.get() {
                let _ = window.cancel_animation_frame(id);
            }
            raf_loop.borrow_mut().take();

            if let Some(obs) = observer.as_ref() {
                obs.disconnect();
            }
            drop(io_cb);
            set_locked_hover_card(&locked_hover_card, None);

            let _ = container.remove_event_listener_with_callback(
                "mousedown",
                mousedown.as_ref().unchecked_ref(),
            );
            let _ = window.remove_event_listener_with_callback(
                "mousemove",
                mousemove.as_ref().unchecked_ref(),
            );
            let _ = window
                .remove_event_listener_with_callback("mouseup", mouseup.as_ref().unchecked_ref());
            let _ = container.remove_event_listener_with_callback(
                "touchstart",
                touchstart.as_ref().unchecked_ref(),
            );
            let _ = container.remove_event_listener_with_callback(
                "touchmove",
                touchmove.as_ref().unchecked_ref(),
            );
            let _ = window
                .remove_event_listener_with_callback("touchend", touchend.as_ref().unchecked_ref());
            let _ = window
                .remove_event_listener_with_callback("resize", on_resize.as_ref().unchecked_ref());
        });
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
