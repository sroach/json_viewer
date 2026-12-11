use leptos::prelude::*;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

/// Apple-style "About" sheet for the app.
///
/// Always mounted by `App`; renders nothing while `open` is false. A single
/// Escape-to-close listener is registered for the whole app lifetime — the
/// closure is intentionally leaked with `forget()` because the dialog lives as
/// long as the app, so this is not a real leak.
#[component]
pub fn AboutDialog(open: RwSignal<bool>) -> impl IntoView {
    // Close the sheet when Escape is pressed anywhere, regardless of focus.
    let on_keydown = Closure::wrap(Box::new(move |ev: web_sys::KeyboardEvent| {
        if ev.key() == "Escape" && open.get_untracked() {
            open.set(false);
        }
    }) as Box<dyn FnMut(web_sys::KeyboardEvent)>);
    if let Some(window) = web_sys::window() {
        let _ = window.add_event_listener_with_callback(
            "keydown",
            on_keydown.as_ref().unchecked_ref(),
        );
    }
    // Keep the closure alive for the app's lifetime (see doc comment above).
    on_keydown.forget();

    view! {
        {move || {
            if open.get() {
                view! {
                    <div class="about-overlay" on:click=move |_| open.set(false)>
                        <div
                            class="about-dialog"
                            role="dialog"
                            aria-modal="true"
                            aria-labelledby="about-title"
                            on:click=move |ev: web_sys::MouseEvent| ev.stop_propagation()
                        >
                            <button
                                class="about-close"
                                on:click=move |_| open.set(false)
                                title="Close"
                                aria_label="Close"
                            >"×"</button>

                            <div class="about-logo">
                                <svg viewBox="0 0 512 512" width="72" height="72" role="img" aria_label="JSON Formatter & Visualizer logo">
                                    <rect class="about-logo-bg" width="512" height="512" rx="112"/>
                                    <rect class="about-logo-border" x="8" y="8" width="496" height="496" rx="104"/>
                                    <g class="about-logo-brace">
                                        <path d="M 196 136 C 156 136 148 168 148 208 C 148 236 136 248 116 256 C 136 264 148 276 148 304 C 148 344 156 376 196 376"/>
                                        <path d="M 316 136 C 356 136 364 168 364 208 C 364 236 376 248 396 256 C 376 264 364 276 364 304 C 364 344 356 376 316 376"/>
                                    </g>
                                    <circle class="about-logo-dot" cx="256" cy="256" r="28"/>
                                </svg>
                            </div>

                            <h2 class="about-title" id="about-title">"JSON Formatter & Visualizer"</h2>
                            <div class="about-version">
                                {format!("Version {}", env!("CARGO_PKG_VERSION"))}
                            </div>
                            <p class="about-desc">
                                "Format, explore, and visualize JSON in your browser. Tree, table, graph, and side-by-side compare views — 100% client-side, nothing leaves your device."
                            </p>

                            <div class="about-meta">
                                <div class="about-meta-row">
                                    <span class="about-meta-label">"Author"</span>
                                    <span class="about-meta-value">"Steve Roach"</span>
                                </div>
                                <div class="about-meta-row">
                                    <span class="about-meta-label">"Source"</span>
                                    <a
                                        class="about-link"
                                        href="https://github.com/sroach/json_viewer"
                                        target="_blank"
                                        rel="noopener noreferrer"
                                    >"github.com/sroach/json_viewer"</a>
                                </div>
                                <div class="about-meta-row">
                                    <span class="about-meta-label">"License"</span>
                                    <span class="about-meta-value">"MIT"</span>
                                </div>
                            </div>
                        </div>
                    </div>
                }
                    .into_any()
            } else {
                ().into_any()
            }
        }}
    }
}