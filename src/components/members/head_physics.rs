use leptos::prelude::*;
use send_wrapper::SendWrapper;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

const HEAD_RADIUS: f64 = 24.0;
const WALL_RESTITUTION: f64 = 0.92;
const HEAD_RESTITUTION: f64 = 0.88;
const POSITION_CORRECTION_FACTOR: f64 = 0.8;
const MAX_THROW_SPEED: f64 = 1800.0;
const MOUSE_PUSH_RADIUS: f64 = 120.0;
const MOUSE_PUSH_STRENGTH: f64 = 680.0;
const TRAIL_OPACITY_MAX: f64 = 0.38;
const TRAIL_LENGTH_MAX: f64 = 2.35;
const GATHER_DURATION_SEC: f64 = 0.58;
const COMPRESS_DURATION_SEC: f64 = 0.22;
const BOOM_PULSE_DURATION_SEC: f64 = 0.42;
const BOOM_SPEED_MIN: f64 = 560.0;
const BOOM_SPEED_MAX: f64 = 980.0;
const CONFETTI_COUNT: usize = 40;
const CONFETTI_GRAVITY: f64 = 980.0;
const CONFETTI_RESTITUTION: f64 = 0.42;
const CONFETTI_DRAG: f64 = 0.985;
const CONFETTI_LIFETIME_MIN: f64 = 1.7;
const CONFETTI_LIFETIME_MAX: f64 = 2.8;
const CONFETTI_SPEED_MIN: f64 = 260.0;
const CONFETTI_SPEED_MAX: f64 = 760.0;
const CONFETTI_SPIN_MIN: f64 = 4.5;
const CONFETTI_SPIN_MAX: f64 = 14.5;
const TITLE_ID: &str = "branchmasters-title";

#[derive(Clone)]
pub struct PhysicsHeadInput {
    pub username: String,
    pub uuid: String,
}

#[derive(Clone)]
struct HeadBody {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    source_x: f64,
    source_y: f64,
    boom_vx: f64,
    boom_vy: f64,
    intro_seed: f64,
    radius: f64,
    grabbed: bool,
    trail_x: f64,
    trail_y: f64,
    trail_alpha: f64,
}

#[derive(Clone)]
struct ConfettiParticle {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    rotation: f64,
    spin: f64,
    size: f64,
    life: f64,
    max_life: f64,
    active: bool,
}

fn head_url(username: &str, uuid: &str) -> String {
    format!("/api/member-head/{}/{}/64", username, uuid.replace('-', ""))
}

fn viewport_size(window: &web_sys::Window) -> (f64, f64) {
    let width = window
        .inner_width()
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(1280.0)
        .max(1.0);
    let height = window
        .inner_height()
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(720.0)
        .max(1.0);
    (width, height)
}

fn reduced_motion_enabled(window: &web_sys::Window) -> bool {
    window
        .match_media("(prefers-reduced-motion: reduce)")
        .ok()
        .flatten()
        .is_some_and(|m| m.matches())
}

fn random_between(min: f64, max: f64) -> f64 {
    min + (max - min) * js_sys::Math::random()
}

fn random_sign() -> f64 {
    if js_sys::Math::random() < 0.5 {
        -1.0
    } else {
        1.0
    }
}

fn fallback_center(document: &web_sys::Document, vw: f64, vh: f64) -> (f64, f64) {
    if let Some(title) = document.get_element_by_id(TITLE_ID) {
        let rect = title.get_bounding_client_rect();
        return (
            rect.x() + rect.width() * 0.5,
            rect.y() + rect.height() * 0.5,
        );
    }
    (vw * 0.5, vh * 0.5)
}

fn gather_spawn_positions(
    document: &web_sys::Document,
    vw: f64,
    vh: f64,
) -> HashMap<String, (f64, f64)> {
    let viewport_center_x = vw * 0.5;
    let viewport_center_y = vh * 0.5;
    let mut best_by_name: HashMap<String, (f64, f64, f64)> = HashMap::new();

    let Ok(nodes) =
        document.query_selector_all("[data-officer-head='true'][data-officer-username]")
    else {
        return HashMap::new();
    };

    for idx in 0..nodes.length() {
        let Some(node) = nodes.item(idx) else {
            continue;
        };
        let Ok(element) = node.dyn_into::<web_sys::Element>() else {
            continue;
        };
        let Some(username) = element.get_attribute("data-officer-username") else {
            continue;
        };

        let rect = element.get_bounding_client_rect();
        let x = rect.x() + rect.width() * 0.5;
        let y = rect.y() + rect.height() * 0.5;
        let dx = x - viewport_center_x;
        let dy = y - viewport_center_y;
        let d2 = dx * dx + dy * dy;

        match best_by_name.get(&username) {
            Some((best_d2, _, _)) if d2 >= *best_d2 => {}
            _ => {
                best_by_name.insert(username, (d2, x, y));
            }
        }
    }

    best_by_name
        .into_iter()
        .map(|(k, (_, x, y))| (k, (x, y)))
        .collect()
}

fn clamp_velocity(vx: &mut f64, vy: &mut f64, max_speed: f64) {
    let speed_sq = *vx * *vx + *vy * *vy;
    if speed_sq <= max_speed * max_speed {
        return;
    }
    let speed = speed_sq.sqrt();
    if speed <= 0.0001 {
        return;
    }
    let scale = max_speed / speed;
    *vx *= scale;
    *vy *= scale;
}

fn ease_out_cubic(t: f64) -> f64 {
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

fn resolve_head_collisions(bodies: &mut [HeadBody]) {
    for i in 0..bodies.len() {
        for j in (i + 1)..bodies.len() {
            let (left, right) = bodies.split_at_mut(j);
            let a = &mut left[i];
            let b = &mut right[0];

            let dx = b.x - a.x;
            let dy = b.y - a.y;
            let min_dist = a.radius + b.radius;
            let dist_sq = dx * dx + dy * dy;
            if dist_sq >= min_dist * min_dist {
                continue;
            }

            let (nx, ny, dist) = if dist_sq > 0.000001 {
                let dist = dist_sq.sqrt();
                (dx / dist, dy / dist, dist)
            } else {
                (1.0, 0.0, 0.0)
            };

            let overlap = (min_dist - dist).max(0.0);
            let correction = overlap * 0.5 * POSITION_CORRECTION_FACTOR;
            a.x -= nx * correction;
            a.y -= ny * correction;
            b.x += nx * correction;
            b.y += ny * correction;

            let rvx = b.vx - a.vx;
            let rvy = b.vy - a.vy;
            let vel_along_normal = rvx * nx + rvy * ny;
            if vel_along_normal >= 0.0 {
                continue;
            }

            let impulse_mag = -(1.0 + HEAD_RESTITUTION) * vel_along_normal * 0.5;
            let impulse_x = impulse_mag * nx;
            let impulse_y = impulse_mag * ny;
            a.vx -= impulse_x;
            a.vy -= impulse_y;
            b.vx += impulse_x;
            b.vy += impulse_y;
        }
    }
}

#[component]
pub fn BranchmastersHeadPhysicsOverlay(
    heads: Vec<PhysicsHeadInput>,
    active: RwSignal<bool>,
) -> impl IntoView {
    let heads = Rc::new(heads);

    Effect::new(move |_| {
        if !active.get() {
            return;
        }

        let Some(window) = web_sys::window() else {
            active.set(false);
            return;
        };
        if reduced_motion_enabled(&window) {
            active.set(false);
            return;
        }
        let Some(document) = window.document() else {
            active.set(false);
            return;
        };
        let Some(body) = document.body() else {
            active.set(false);
            return;
        };
        let Ok(overlay_el) = document.create_element("div") else {
            active.set(false);
            return;
        };
        let Ok(overlay) = overlay_el.dyn_into::<web_sys::HtmlElement>() else {
            active.set(false);
            return;
        };

        overlay.set_class_name("branchmaster-physics-overlay is-active");
        let _ = body.append_child(&overlay);

        let (vw, vh) = viewport_size(&window);
        let bounds = Rc::new(Cell::new((vw, vh)));
        let spawn_positions = gather_spawn_positions(&document, vw, vh);
        let (fallback_x, fallback_y) = fallback_center(&document, vw, vh);
        let (center_x, center_y) = if !spawn_positions.is_empty() {
            let mut sx = 0.0;
            let mut sy = 0.0;
            for (x, y) in spawn_positions.values() {
                sx += *x;
                sy += *y;
            }
            let n = spawn_positions.len() as f64;
            (sx / n, sy / n)
        } else {
            (fallback_x, fallback_y)
        };

        let dragging_idx = Rc::new(Cell::new(None::<usize>));
        let launched = Rc::new(Cell::new(false));
        let last_pointer_sample = Rc::new(Cell::new((fallback_x, fallback_y, js_sys::Date::now())));
        let mut bodies_vec = Vec::<HeadBody>::with_capacity(heads.len());
        let mut nodes_vec = Vec::<web_sys::HtmlElement>::with_capacity(heads.len());
        let mut trails_vec = Vec::<web_sys::HtmlElement>::with_capacity(heads.len());
        let mut confetti_vec = Vec::<ConfettiParticle>::with_capacity(CONFETTI_COUNT);
        let mut confetti_nodes_vec = Vec::<web_sys::HtmlElement>::with_capacity(CONFETTI_COUNT);
        let mut pointer_down_handlers =
            Vec::<Closure<dyn Fn(web_sys::PointerEvent)>>::with_capacity(heads.len());
        let Ok(boom_pulse_el) = document.create_element("div") else {
            active.set(false);
            return;
        };
        let Ok(boom_pulse) = boom_pulse_el.dyn_into::<web_sys::HtmlElement>() else {
            active.set(false);
            return;
        };
        boom_pulse.set_class_name("branchmaster-physics-boom");
        let _ = overlay.append_child(&boom_pulse);

        for head in heads.iter() {
            let (sx, sy) = spawn_positions
                .get(&head.username)
                .copied()
                .unwrap_or_else(|| {
                    (
                        fallback_x + random_between(-24.0, 24.0),
                        fallback_y + random_between(-24.0, 24.0),
                    )
                });

            let Ok(trail) = document.create_element("div") else {
                continue;
            };
            let Ok(trail) = trail.dyn_into::<web_sys::HtmlElement>() else {
                continue;
            };
            let Ok(node) = document.create_element("img") else {
                continue;
            };
            let Ok(node) = node.dyn_into::<web_sys::HtmlElement>() else {
                continue;
            };
            let body_idx = nodes_vec.len();
            let dir_x = sx - center_x;
            let dir_y = sy - center_y;
            let dir_len = (dir_x * dir_x + dir_y * dir_y).sqrt();
            let (unit_x, unit_y) = if dir_len > 1.0 {
                (dir_x / dir_len, dir_y / dir_len)
            } else {
                let angle = random_between(0.0, std::f64::consts::TAU);
                (angle.cos(), angle.sin())
            };
            let boom_speed = random_between(BOOM_SPEED_MIN, BOOM_SPEED_MAX);
            let jitter_x = random_between(-90.0, 90.0);
            let jitter_y = random_between(-90.0, 90.0);
            bodies_vec.push(HeadBody {
                x: sx,
                y: sy,
                vx: 0.0,
                vy: 0.0,
                source_x: sx,
                source_y: sy,
                boom_vx: unit_x * boom_speed + jitter_x,
                boom_vy: unit_y * boom_speed + jitter_y,
                intro_seed: random_between(0.0, std::f64::consts::TAU),
                radius: HEAD_RADIUS,
                grabbed: false,
                trail_x: sx,
                trail_y: sy,
                trail_alpha: 0.0,
            });

            trail.set_class_name("branchmaster-physics-trail");
            let _ = trail.style().set_property(
                "--trail-hue",
                &format!("{:.0}", random_between(34.0, 196.0)),
            );
            let _ = node.set_attribute("src", &head_url(&head.username, &head.uuid));
            let _ = node.set_attribute("alt", &format!("{} physics head", head.username));
            let _ = node.set_attribute("draggable", "false");
            let _ = node.set_attribute("data-physics-head-index", &body_idx.to_string());
            node.set_class_name("branchmaster-physics-head");
            let _ = overlay.append_child(&trail);
            let _ = overlay.append_child(&node);

            let dragging_idx_down = dragging_idx.clone();
            let sample_down = last_pointer_sample.clone();
            let pointer_down =
                Closure::<dyn Fn(web_sys::PointerEvent)>::new(move |e: web_sys::PointerEvent| {
                    if e.pointer_type() != "mouse" || e.button() != 0 {
                        return;
                    }
                    e.prevent_default();
                    dragging_idx_down.set(Some(body_idx));
                    sample_down.set((
                        e.client_x() as f64,
                        e.client_y() as f64,
                        js_sys::Date::now(),
                    ));
                });
            let _ = node.add_event_listener_with_callback(
                "pointerdown",
                pointer_down.as_ref().unchecked_ref(),
            );

            pointer_down_handlers.push(pointer_down);
            trails_vec.push(trail);
            nodes_vec.push(node);
        }

        for idx in 0..CONFETTI_COUNT {
            let Ok(confetti_el) = document.create_element("div") else {
                continue;
            };
            let Ok(confetti_node) = confetti_el.dyn_into::<web_sys::HtmlElement>() else {
                continue;
            };
            confetti_node.set_class_name("branchmaster-physics-confetti");
            let hue = match idx % 6 {
                0 => 46.0,
                1 => 190.0,
                2 => 270.0,
                3 => 18.0,
                4 => 140.0,
                _ => 334.0,
            };
            let _ = confetti_node
                .style()
                .set_property("--confetti-hue", &format!("{hue:.0}"));
            let _ = confetti_node.style().set_property("opacity", "0");
            let _ = overlay.append_child(&confetti_node);
            confetti_nodes_vec.push(confetti_node);
            confetti_vec.push(ConfettiParticle {
                x: center_x,
                y: center_y,
                vx: 0.0,
                vy: 0.0,
                rotation: 0.0,
                spin: 0.0,
                size: 10.0,
                life: 0.0,
                max_life: 1.0,
                active: false,
            });
        }

        let bodies = Rc::new(RefCell::new(bodies_vec));
        let nodes = Rc::new(nodes_vec);
        let trails = Rc::new(trails_vec);
        let confetti = Rc::new(RefCell::new(confetti_vec));
        let confetti_nodes = Rc::new(confetti_nodes_vec);

        let bodies_move = bodies.clone();
        let dragging_idx_move = dragging_idx.clone();
        let launched_move = launched.clone();
        let sample_move = last_pointer_sample.clone();
        let pointer_move =
            Closure::<dyn Fn(web_sys::PointerEvent)>::new(move |e: web_sys::PointerEvent| {
                if e.pointer_type() != "mouse" {
                    return;
                }
                let x = e.client_x() as f64;
                let y = e.client_y() as f64;
                let now = js_sys::Date::now();
                let (prev_x, prev_y, prev_t) = sample_move.get();
                let dt = ((now - prev_t) / 1000.0).clamp(0.001, 0.1);
                let mut vx = (x - prev_x) / dt;
                let mut vy = (y - prev_y) / dt;
                let cursor_delta_x = x - prev_x;
                let cursor_delta_y = y - prev_y;
                let cursor_dist =
                    (cursor_delta_x * cursor_delta_x + cursor_delta_y * cursor_delta_y).sqrt();
                let cursor_speed = cursor_dist / dt;

                if let Some(idx) = dragging_idx_move.get() {
                    clamp_velocity(&mut vx, &mut vy, MAX_THROW_SPEED);
                    if let Some(body) = bodies_move.borrow_mut().get_mut(idx) {
                        body.x = x;
                        body.y = y;
                        body.vx = vx;
                        body.vy = vy;
                        body.grabbed = true;
                    }
                    sample_move.set((x, y, now));
                    return;
                }

                if !launched_move.get() {
                    sample_move.set((x, y, now));
                    return;
                }

                if cursor_dist > 0.1 {
                    let tangent_x = cursor_delta_x / cursor_dist;
                    let tangent_y = cursor_delta_y / cursor_dist;
                    let impulse_base = (cursor_speed * 0.14).min(MOUSE_PUSH_STRENGTH);
                    let mut bodies = bodies_move.borrow_mut();
                    for body in bodies.iter_mut() {
                        if body.grabbed {
                            continue;
                        }
                        let dx = body.x - x;
                        let dy = body.y - y;
                        let dist_sq = dx * dx + dy * dy;
                        if dist_sq > MOUSE_PUSH_RADIUS * MOUSE_PUSH_RADIUS {
                            continue;
                        }
                        let dist = dist_sq.sqrt().max(1.0);
                        let proximity = 1.0 - (dist / MOUSE_PUSH_RADIUS);
                        let away_x = dx / dist;
                        let away_y = dy / dist;
                        let push = impulse_base * proximity;
                        body.vx += away_x * push * 0.75 + tangent_x * push * 0.45;
                        body.vy += away_y * push * 0.75 + tangent_y * push * 0.45;
                        clamp_velocity(&mut body.vx, &mut body.vy, MAX_THROW_SPEED);
                    }
                }
                sample_move.set((x, y, now));
            });
        let _ = window
            .add_event_listener_with_callback("pointermove", pointer_move.as_ref().unchecked_ref());

        let bodies_up = bodies.clone();
        let dragging_idx_up = dragging_idx.clone();
        let pointer_up =
            Closure::<dyn Fn(web_sys::PointerEvent)>::new(move |_e: web_sys::PointerEvent| {
                if let Some(idx) = dragging_idx_up.get() {
                    if let Some(body) = bodies_up.borrow_mut().get_mut(idx) {
                        body.grabbed = false;
                        clamp_velocity(&mut body.vx, &mut body.vy, MAX_THROW_SPEED);
                    }
                }
                dragging_idx_up.set(None);
            });
        let _ = window
            .add_event_listener_with_callback("pointerup", pointer_up.as_ref().unchecked_ref());

        let bodies_cancel = bodies.clone();
        let dragging_idx_cancel = dragging_idx.clone();
        let pointer_cancel =
            Closure::<dyn Fn(web_sys::PointerEvent)>::new(move |_e: web_sys::PointerEvent| {
                if let Some(idx) = dragging_idx_cancel.get() {
                    if let Some(body) = bodies_cancel.borrow_mut().get_mut(idx) {
                        body.grabbed = false;
                    }
                }
                dragging_idx_cancel.set(None);
            });
        let _ = window.add_event_listener_with_callback(
            "pointercancel",
            pointer_cancel.as_ref().unchecked_ref(),
        );

        let bounds_resize = bounds.clone();
        let window_resize = window.clone();
        let on_resize = Closure::<dyn Fn()>::new(move || {
            bounds_resize.set(viewport_size(&window_resize));
        });
        let _ =
            window.add_event_listener_with_callback("resize", on_resize.as_ref().unchecked_ref());

        let raf_id = Rc::new(Cell::new(None::<i32>));
        let raf_id_loop = raf_id.clone();
        let last_ts = Rc::new(Cell::new(None::<f64>));
        let last_ts_loop = last_ts.clone();
        let intro_start_ts = Rc::new(Cell::new(None::<f64>));
        let intro_start_ts_loop = intro_start_ts.clone();
        let bodies_anim = bodies.clone();
        let nodes_anim = nodes.clone();
        let trails_anim = trails.clone();
        let confetti_anim = confetti.clone();
        let confetti_nodes_anim = confetti_nodes.clone();
        let bounds_anim = bounds.clone();
        let dragging_anim = dragging_idx.clone();
        let launched_anim = launched.clone();
        let boom_pulse_anim = boom_pulse.clone();
        let window_anim = window.clone();

        let raf_loop: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
        let raf_loop_clone = raf_loop.clone();
        *raf_loop.borrow_mut() = Some(Closure::<dyn FnMut(f64)>::new(move |ts: f64| {
            let dt = match last_ts_loop.get() {
                Some(prev) => ((ts - prev) / 1000.0).clamp(0.0, 0.033),
                None => 0.016,
            };
            last_ts_loop.set(Some(ts));
            if intro_start_ts_loop.get().is_none() {
                intro_start_ts_loop.set(Some(ts));
            }
            let intro_elapsed = intro_start_ts_loop
                .get()
                .map(|start| ((ts - start) / 1000.0).max(0.0))
                .unwrap_or(0.0);
            let boom_trigger_sec = GATHER_DURATION_SEC + COMPRESS_DURATION_SEC;
            let just_boomed = !launched_anim.get() && intro_elapsed >= boom_trigger_sec;
            if just_boomed {
                let mut bodies = bodies_anim.borrow_mut();
                for body in bodies.iter_mut() {
                    if body.grabbed {
                        continue;
                    }
                    body.vx = body.boom_vx;
                    body.vy = body.boom_vy;
                }
                let mut confetti = confetti_anim.borrow_mut();
                for particle in confetti.iter_mut() {
                    let angle = random_between(0.0, std::f64::consts::TAU);
                    let speed = random_between(CONFETTI_SPEED_MIN, CONFETTI_SPEED_MAX);
                    let max_life = random_between(CONFETTI_LIFETIME_MIN, CONFETTI_LIFETIME_MAX);
                    particle.x = center_x + random_between(-18.0, 18.0);
                    particle.y = center_y + random_between(-18.0, 18.0);
                    particle.vx = angle.cos() * speed + random_between(-120.0, 120.0);
                    particle.vy = angle.sin() * speed - random_between(120.0, 420.0);
                    particle.rotation = random_between(0.0, std::f64::consts::TAU);
                    particle.spin =
                        random_between(CONFETTI_SPIN_MIN, CONFETTI_SPIN_MAX) * random_sign();
                    particle.size = random_between(8.0, 18.0);
                    particle.life = max_life;
                    particle.max_life = max_life;
                    particle.active = true;
                }
                launched_anim.set(true);
            }

            let (bound_w, bound_h) = bounds_anim.get();
            {
                let mut bodies = bodies_anim.borrow_mut();
                for body in bodies.iter_mut() {
                    if body.grabbed {
                        continue;
                    }

                    if !launched_anim.get() {
                        if intro_elapsed < GATHER_DURATION_SEC {
                            let t = ease_out_cubic(intro_elapsed / GATHER_DURATION_SEC);
                            body.x = body.source_x + (center_x - body.source_x) * t;
                            body.y = body.source_y + (center_y - body.source_y) * t;
                            body.vx = 0.0;
                            body.vy = 0.0;
                        } else {
                            let t = ((intro_elapsed - GATHER_DURATION_SEC) / COMPRESS_DURATION_SEC)
                                .clamp(0.0, 1.0);
                            let shake = (1.0 - t) * 8.0;
                            body.x =
                                center_x + (intro_elapsed * 17.0 + body.intro_seed).sin() * shake;
                            body.y = center_y
                                + (intro_elapsed * 14.0 + body.intro_seed * 1.3).cos() * shake;
                            body.vx = 0.0;
                            body.vy = 0.0;
                        }
                        continue;
                    }

                    body.x += body.vx * dt;
                    body.y += body.vy * dt;

                    if body.x - body.radius < 0.0 {
                        body.x = body.radius;
                        body.vx = body.vx.abs() * WALL_RESTITUTION;
                    } else if body.x + body.radius > bound_w {
                        body.x = (bound_w - body.radius).max(body.radius);
                        body.vx = -body.vx.abs() * WALL_RESTITUTION;
                    }

                    if body.y - body.radius < 0.0 {
                        body.y = body.radius;
                        body.vy = body.vy.abs() * WALL_RESTITUTION;
                    } else if body.y + body.radius > bound_h {
                        body.y = (bound_h - body.radius).max(body.radius);
                        body.vy = -body.vy.abs() * WALL_RESTITUTION;
                    }
                }

                if launched_anim.get() {
                    resolve_head_collisions(&mut bodies);
                }
                let trail_follow = (dt * 14.0).clamp(0.08, 0.42);
                let trail_alpha_lerp = (dt * 10.0).clamp(0.08, 0.35);
                for body in bodies.iter_mut() {
                    clamp_velocity(&mut body.vx, &mut body.vy, MAX_THROW_SPEED);
                    body.trail_x += (body.x - body.trail_x) * trail_follow;
                    body.trail_y += (body.y - body.trail_y) * trail_follow;
                    let speed = if launched_anim.get() {
                        (body.vx * body.vx + body.vy * body.vy).sqrt()
                    } else {
                        220.0
                    };
                    let trail_target = ((speed / MAX_THROW_SPEED) * TRAIL_OPACITY_MAX)
                        .clamp(0.04, TRAIL_OPACITY_MAX);
                    body.trail_alpha += (trail_target - body.trail_alpha) * trail_alpha_lerp;
                }

                for (idx, node) in nodes_anim.iter().enumerate() {
                    let Some(body) = bodies.get(idx) else {
                        continue;
                    };
                    if let Some(trail) = trails_anim.get(idx) {
                        let speed = (body.vx * body.vx + body.vy * body.vy).sqrt();
                        let speed_norm = (speed / MAX_THROW_SPEED).clamp(0.0, 1.0);
                        let angle = body.vy.atan2(body.vx);
                        let trail_scale_x = 0.72 + speed_norm * TRAIL_LENGTH_MAX;
                        let trail_scale_y = 0.72 + speed_norm * 0.42;
                        let trail_backtrack = 8.0 + speed_norm * 24.0;
                        let trail_center_x = body.trail_x - angle.cos() * trail_backtrack;
                        let trail_center_y = body.trail_y - angle.sin() * trail_backtrack;
                        let trail_left = trail_center_x - body.radius;
                        let trail_top = trail_center_y - body.radius;
                        let _ = trail.style().set_property(
                            "transform",
                            &format!(
                                "translate3d({trail_left:.2}px, {trail_top:.2}px, 0) rotate({angle:.4}rad) scale({trail_scale_x:.3}, {trail_scale_y:.3})"
                            ),
                        );
                        let _ = trail
                            .style()
                            .set_property("opacity", &format!("{:.3}", body.trail_alpha));
                    }
                    let left = body.x - body.radius;
                    let top = body.y - body.radius;
                    let _ = node.style().set_property(
                        "transform",
                        &format!("translate3d({left:.2}px, {top:.2}px, 0)"),
                    );

                    if Some(idx) == dragging_anim.get() {
                        let _ = node.class_list().add_1("is-grabbed");
                    } else {
                        let _ = node.class_list().remove_1("is-grabbed");
                    }
                }
            }
            {
                let mut confetti = confetti_anim.borrow_mut();
                for (idx, node) in confetti_nodes_anim.iter().enumerate() {
                    let Some(particle) = confetti.get_mut(idx) else {
                        continue;
                    };
                    if !particle.active {
                        let _ = node.style().set_property("opacity", "0");
                        continue;
                    }

                    particle.life = (particle.life - dt).max(0.0);
                    if particle.life <= 0.0 {
                        particle.active = false;
                        let _ = node.style().set_property("opacity", "0");
                        continue;
                    }

                    particle.vy += CONFETTI_GRAVITY * dt;
                    particle.vx *= CONFETTI_DRAG;
                    particle.vy *= 0.998;
                    particle.x += particle.vx * dt;
                    particle.y += particle.vy * dt;
                    particle.rotation += particle.spin * dt;

                    if particle.x < 0.0 {
                        particle.x = 0.0;
                        particle.vx = particle.vx.abs() * CONFETTI_RESTITUTION;
                    } else if particle.x + particle.size > bound_w {
                        particle.x = (bound_w - particle.size).max(0.0);
                        particle.vx = -particle.vx.abs() * CONFETTI_RESTITUTION;
                    }

                    if particle.y < 0.0 {
                        particle.y = 0.0;
                        particle.vy = particle.vy.abs() * CONFETTI_RESTITUTION;
                    } else if particle.y + particle.size > bound_h {
                        particle.y = (bound_h - particle.size).max(0.0);
                        particle.vy = -particle.vy.abs() * CONFETTI_RESTITUTION;
                        particle.vx *= 0.92;
                    }

                    let life_ratio = if particle.max_life > 0.0 {
                        particle.life / particle.max_life
                    } else {
                        0.0
                    };
                    let fade = if life_ratio > 0.82 {
                        (1.0 - life_ratio) / 0.18
                    } else if life_ratio < 0.28 {
                        life_ratio / 0.28
                    } else {
                        1.0
                    }
                    .clamp(0.0, 1.0);
                    let scale_y = 0.85 + ((particle.vy.abs() / 720.0).clamp(0.0, 1.0) * 0.9);
                    let _ = node.style().set_property(
                        "transform",
                        &format!(
                            "translate3d({:.2}px, {:.2}px, 0) rotate({:.4}rad) scale({:.3}, {:.3})",
                            particle.x, particle.y, particle.rotation, 1.0, scale_y
                        ),
                    );
                    let _ = node
                        .style()
                        .set_property("width", &format!("{:.1}px", particle.size));
                    let _ = node.style().set_property(
                        "height",
                        &format!("{:.1}px", (particle.size * 1.6).max(8.0)),
                    );
                    let _ = node.style().set_property("opacity", &format!("{fade:.3}"));
                }
            }
            if !launched_anim.get() {
                let t = (intro_elapsed / GATHER_DURATION_SEC).clamp(0.0, 1.0);
                let _ = boom_pulse_anim
                    .style()
                    .set_property("opacity", &(t * 0.12).to_string());
                let _ = boom_pulse_anim.style().set_property(
                    "transform",
                    &format!(
                        "translate3d({:.2}px, {:.2}px, 0) scale({:.3})",
                        center_x - 120.0,
                        center_y - 120.0,
                        0.5 + t * 0.45
                    ),
                );
            } else {
                let pulse_t =
                    ((intro_elapsed - boom_trigger_sec) / BOOM_PULSE_DURATION_SEC).clamp(0.0, 1.0);
                let pulse_opacity = (1.0 - pulse_t) * 0.62;
                let pulse_scale = 0.95 + pulse_t * 2.25;
                let _ = boom_pulse_anim
                    .style()
                    .set_property("opacity", &pulse_opacity.to_string());
                let _ = boom_pulse_anim.style().set_property(
                    "transform",
                    &format!(
                        "translate3d({:.2}px, {:.2}px, 0) scale({:.3})",
                        center_x - 120.0,
                        center_y - 120.0,
                        pulse_scale
                    ),
                );
            }

            if let Some(cb) = raf_loop_clone.borrow().as_ref() {
                if let Ok(id) = window_anim.request_animation_frame(cb.as_ref().unchecked_ref()) {
                    raf_id_loop.set(Some(id));
                }
            }
        }));

        if let Some(cb) = raf_loop.borrow().as_ref() {
            if let Ok(id) = window.request_animation_frame(cb.as_ref().unchecked_ref()) {
                raf_id.set(Some(id));
            }
        }

        let window = SendWrapper::new(window);
        let overlay = SendWrapper::new(overlay);
        let nodes_cleanup = SendWrapper::new(nodes);
        let pointer_down_handlers = SendWrapper::new(pointer_down_handlers);
        let pointer_move = SendWrapper::new(pointer_move);
        let pointer_up = SendWrapper::new(pointer_up);
        let pointer_cancel = SendWrapper::new(pointer_cancel);
        let on_resize = SendWrapper::new(on_resize);
        let raf_id = SendWrapper::new(raf_id);
        let raf_loop = SendWrapper::new(raf_loop);

        on_cleanup(move || {
            if let Some(id) = raf_id.get() {
                let _ = window.cancel_animation_frame(id);
            }
            raf_loop.borrow_mut().take();

            let _ = window.remove_event_listener_with_callback(
                "pointermove",
                pointer_move.as_ref().unchecked_ref(),
            );
            let _ = window.remove_event_listener_with_callback(
                "pointerup",
                pointer_up.as_ref().unchecked_ref(),
            );
            let _ = window.remove_event_listener_with_callback(
                "pointercancel",
                pointer_cancel.as_ref().unchecked_ref(),
            );
            let _ = window
                .remove_event_listener_with_callback("resize", on_resize.as_ref().unchecked_ref());

            for (idx, handler) in pointer_down_handlers.iter().enumerate() {
                if let Some(node) = nodes_cleanup.get(idx) {
                    let _ = node.remove_event_listener_with_callback(
                        "pointerdown",
                        handler.as_ref().unchecked_ref(),
                    );
                }
            }

            overlay.remove();
        });
    });

    view! { <></> }
}
