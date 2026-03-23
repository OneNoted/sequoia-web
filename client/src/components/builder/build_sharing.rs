use leptos::prelude::*;

use sequoia_home_shared::builder::encode::{decode_build, encode_build};
use sequoia_home_shared::builder::stats::BuildStats;

use super::BuildState;

#[component]
pub fn BuildSharing(stats: Memo<BuildStats>) -> impl IntoView {
    let _ = stats; // used for reactivity trigger if needed
    let state = expect_context::<BuildState>();
    let import_text = RwSignal::new(String::new());
    let show_import = RwSignal::new(false);
    let copied = RwSignal::new(false);
    let current_hash = Memo::new(move |_| {
        let def = super::collect_build_definition(&state);
        let wb_name_to_id = state.wb_name_to_id.get();
        encode_build(&def, &wb_name_to_id)
    });

    // Share: encode current build to hash
    let on_share = move |_| {
        let hash = current_hash.get();

        // Copy to clipboard via JS interop
        if let Some(window) = web_sys::window() {
            let location = window.location();
            let origin = location.origin().unwrap_or_default();
            let path = location.pathname().unwrap_or_default();
            let search = location.search().unwrap_or_default();
            let url = format!("{origin}{path}{search}#{hash}");
            // Use js_sys to call navigator.clipboard.writeText
            let nav = js_sys::Reflect::get(&window, &"navigator".into()).ok();
            let clipboard = nav
                .as_ref()
                .and_then(|n| js_sys::Reflect::get(n, &"clipboard".into()).ok());
            if let Some(cb) = clipboard {
                let _ = js_sys::Reflect::apply(
                    &js_sys::Function::from(
                        js_sys::Reflect::get(&cb, &"writeText".into()).unwrap_or_default(),
                    ),
                    &cb,
                    &js_sys::Array::of1(&url.into()),
                );
                copied.set(true);
                leptos::task::spawn_local(async move {
                    gloo_timers::future::TimeoutFuture::new(2000).await;
                    copied.set(false);
                });
            }
        }

        // Update URL hash
        if let Some(window) = web_sys::window() {
            let _ = window.location().set_hash(&hash);
        }
    };

    // Import: decode hash and populate build
    let on_import = move |_| {
        let text = import_text.get();
        let hash = extract_hash(&text);
        if hash.is_empty() {
            return;
        }

        let wb_id_to_name = state.wb_id_to_name.get();
        if let Some(def) = decode_build(&hash, &wb_id_to_name) {
            apply_definition(&state, &def);
            show_import.set(false);
            import_text.set(String::new());
        }
    };

    // Check for hash on initial load
    {
        let state = state.clone();
        Effect::new(move |_| {
            if state.loading.get() {
                return; // Wait until items are loaded
            }

            if let Some(window) = web_sys::window() {
                if let Ok(hash) = window.location().hash() {
                    let hash = hash.trim_start_matches('#');
                    if !hash.is_empty() {
                        let wb_id_to_name = state.wb_id_to_name.get();
                        if let Some(def) = decode_build(hash, &wb_id_to_name) {
                            apply_definition(&state, &def);
                        }
                    }
                }
            }
        });
    }

    view! {
        <div class="flex items-center gap-2">
            // Share button
            <button
                class=move || {
                    let base = "text-[0.55rem] font-display tracking-widest uppercase px-3 py-1.5 rounded border transition-colors";
                    if copied.get() {
                        format!("{base} border-xp/30 text-xp bg-xp/5")
                    } else {
                        format!("{base} border-border-subtle text-text-dim hover:text-gold hover:border-gold/30")
                    }
                }
                on:click=on_share
            >
                {move || if copied.get() { "Copied!" } else { "Share" }}
            </button>

            <a
                href=move || {
                    let hash = current_hash.get();
                    format!("/compare?a={}", js_sys::encode_uri_component(&hash))
                }
                class="text-[0.55rem] font-display tracking-widest uppercase px-3 py-1.5 rounded border border-border-subtle text-text-dim hover:text-gold hover:border-gold/30 transition-colors"
            >
                "Compare"
            </a>

            // Import toggle
            <button
                class="text-[0.55rem] font-display tracking-widest uppercase px-3 py-1.5 rounded border border-border-subtle text-text-dim hover:text-text-secondary transition-colors"
                on:click=move |_| show_import.update(|v| *v = !*v)
            >
                "Import"
            </button>

            // Import field
            <Show when=move || show_import.get()>
                <div class="flex items-center gap-1">
                    <input
                        type="text"
                        placeholder="Paste build URL or hash..."
                        class="bg-surface border border-border-subtle rounded px-2 py-1.5 text-[0.65rem] text-text-primary font-mono w-48 focus-ring"
                        prop:value=move || import_text.get()
                        on:input=move |ev| import_text.set(event_target_value(&ev))
                        on:keydown=move |ev| {
                            if ev.key() == "Enter" {
                                on_import(());
                            }
                        }
                    />
                    <button
                        class="text-[0.55rem] font-display text-gold hover:text-gold-light transition-colors px-2"
                        on:click=move |_| on_import(())
                    >
                        "Go"
                    </button>
                </div>
            </Show>
        </div>
    }
}

/// Extract hash from a WynnBuilder URL or raw hash string.
fn extract_hash(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    if let Ok(url) = web_sys::Url::new(trimmed) {
        let hash = url.hash();
        if !hash.is_empty() {
            return hash.trim_start_matches('#').to_string();
        }
        let params = url.search_params();
        if let Some(value) = params.get("hash") {
            return value;
        }
        if let Some(value) = params.get("a") {
            return value;
        }
    }

    if let Some(pos) = trimmed.rfind('#') {
        trimmed[pos + 1..].to_string()
    } else {
        trimmed.to_string()
    }
}

fn apply_definition(
    state: &BuildState,
    def: &sequoia_home_shared::builder::build::BuildDefinition,
) {
    state.level.set(def.level);
    state.class.set(def.class);
    for (i, equip) in def.equipment.iter().enumerate() {
        state.equipment[i].set(equip.clone());
    }
    for (i, powders) in def.powders.iter().enumerate() {
        state.powders[i].set(powders.clone());
    }
    for (i, &sp) in def.skill_points.iter().enumerate() {
        state.skill_points[i].set(sp);
    }
    for (i, &sp) in def.guild_tome_skill_points.iter().enumerate() {
        state.guild_tome_skill_points[i].set(sp);
    }
    for (i, tome) in def.tomes.iter().enumerate() {
        state.tomes[i].set(tome.clone());
    }
    for (i, aspect) in def.aspects.iter().enumerate() {
        state.aspects[i].set(aspect.clone());
    }
    let atree = def
        .ability_tree
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(",");
    state.ability_tree_text.set(atree);
}
