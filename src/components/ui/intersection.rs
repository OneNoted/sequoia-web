use leptos::prelude::*;
use send_wrapper::SendWrapper;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

/// Returns `(node_ref, is_visible)`.
/// Attach `node_ref` to a `<div>` sentinel element; the signal flips `true`
/// once the element enters the viewport.
pub fn use_intersection_observer(threshold: f64) -> (NodeRef<leptos::html::Div>, ReadSignal<bool>) {
    let node_ref = NodeRef::<leptos::html::Div>::new();
    let (visible, set_visible) = signal(false);

    Effect::new(move |_| {
        let Some(el) = node_ref.get() else { return };
        let el: web_sys::Element = (*el).clone().into();

        let set_vis = set_visible;
        let callback = Closure::<dyn Fn(js_sys::Array, web_sys::IntersectionObserver)>::new(
            move |entries: js_sys::Array, observer: web_sys::IntersectionObserver| {
                for entry in entries.iter() {
                    if let Ok(entry) = entry.dyn_into::<web_sys::IntersectionObserverEntry>() {
                        if entry.is_intersecting() {
                            set_vis.set(true);
                            observer.disconnect();
                        }
                    }
                }
            },
        );

        let opts = web_sys::IntersectionObserverInit::new();
        opts.set_threshold(&wasm_bindgen::JsValue::from_f64(threshold));

        let observer = web_sys::IntersectionObserver::new_with_options(
            callback.as_ref().unchecked_ref(),
            &opts,
        )
        .ok();
        if let Some(obs) = observer.as_ref() {
            obs.observe(&el);
        }
        let observer = SendWrapper::new(observer);
        let callback = SendWrapper::new(callback);

        on_cleanup(move || {
            if let Some(obs) = observer.as_ref() {
                obs.disconnect();
            }
            drop(callback);
        });
    });

    (node_ref, visible)
}
