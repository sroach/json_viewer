use leptos::prelude::*;
use serde_json::Value;

use crate::services::json_parser;
use crate::components::{TreeView, GraphView, TableView, SchemaView, EntityView, CompareView, ViewTabs, AboutDialog};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ViewTab {
    Tree,
    Graph,
    Table,
    Schema,
    Entity,
    Compare,
}

impl ViewTab {
    pub fn label(&self) -> &'static str {
        match self {
            ViewTab::Tree => "Tree",
            ViewTab::Graph => "Graph",
            ViewTab::Table => "Table",
            ViewTab::Schema => "Schema",
            ViewTab::Entity => "Entity",
            ViewTab::Compare => "Compare",
        }
    }

    pub fn all() -> &'static [ViewTab] {
        &[ViewTab::Tree, ViewTab::Graph, ViewTab::Table, ViewTab::Schema, ViewTab::Entity, ViewTab::Compare]
    }
}

#[component]
pub fn App() -> impl IntoView {
    let raw_json = RwSignal::new(String::new());
    let raw_json_b = RwSignal::new(String::new());
    let active_tab = RwSignal::new(ViewTab::Tree);
    let about_open = RwSignal::new(false);

    // Compare options and diff navigation state, kept here so they persist
    // across tab switches.
    let ignore_paths = RwSignal::new(String::new());
    let array_order_insensitive = RwSignal::new(false);
    let current_diff_index = RwSignal::new(0);

    // Single Effect: parse JSON once, update both signals atomically
    let parsed_value = RwSignal::new(None);
    let has_error = RwSignal::new(None);

    Effect::new(move |_| {
        let json = raw_json.get();
        if json.trim().is_empty() {
            parsed_value.set(None);
            has_error.set(None);
            return;
        }
        match json_parser::parse(&json) {
            Ok(value) => {
                parsed_value.set(Some(value));
                has_error.set(None);
            }
            Err(e) => {
                parsed_value.set(None);
                has_error.set(Some(e));
            }
        }
    });

    // Same for the right-hand (B) document used by Compare mode.
    let parsed_value_b = RwSignal::new(None);
    let has_error_b = RwSignal::new(None);

    Effect::new(move |_| {
        let json = raw_json_b.get();
        if json.trim().is_empty() {
            parsed_value_b.set(None);
            has_error_b.set(None);
            return;
        }
        match json_parser::parse(&json) {
            Ok(value) => {
                parsed_value_b.set(Some(value));
                has_error_b.set(None);
            }
            Err(e) => {
                parsed_value_b.set(None);
                has_error_b.set(Some(e));
            }
        }
    });

    view! {
        <div class="app-container">
            <div class="app-header">
                <h1>"JSON Formatter & Visualizer"</h1>
                <button
                    class="about-button"
                    on:click=move |_| about_open.set(true)
                    title="About"
                    aria_label="About"
                >
                    <svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke_width="2" stroke_linecap="round" stroke_linejoin="round" aria_hidden="true">
                        <circle cx="12" cy="12" r="10"/>
                        <line x1="12" y1="16" x2="12" y2="12"/>
                        <line x1="12" y1="8" x2="12.01" y2="8"/>
                    </svg>
                </button>
            </div>
            <div class="app-body">
                <JsonInput
                    raw_json=raw_json
                    raw_json_b=raw_json_b
                    active_tab=active_tab
                />
                <ViewPanel
                    active_tab=active_tab
                    parsed_value=parsed_value
                    has_error=has_error
                    parsed_value_b=parsed_value_b
                    has_error_b=has_error_b
                    ignore_paths=ignore_paths
                    array_order_insensitive=array_order_insensitive
                    current_diff_index=current_diff_index
                />
            </div>
            <AboutDialog open=about_open />
        </div>
    }
}

#[component]
fn JsonInput(
    raw_json: RwSignal<String>,
    raw_json_b: RwSignal<String>,
    active_tab: RwSignal<ViewTab>,
) -> impl IntoView {
    let compare_mode = move || active_tab.get() == ViewTab::Compare;

    let swap = move |_| {
        let a = raw_json.get();
        let b = raw_json_b.get();
        raw_json.set(b);
        raw_json_b.set(a);
    };

    view! {
        <div class=move || format!("input-panel{}", if compare_mode() { " input-panel--compare" } else { "" })>
            {move || if compare_mode() {
                view! {
                    <div class="compare-swap-bar">
                        <button class="swap-button" on:click=swap title="Swap A and B">
                            "Swap A \u{21C4} B"
                        </button>
                    </div>
                    <div class="compare-inputs">
                        <JsonPane label="JSON A" raw_json=raw_json id_prefix="file-upload" />
                        <JsonPane label="JSON B" raw_json=raw_json_b id_prefix="file-upload-b" />
                    </div>
                }.into_any()
            } else {
                view! {
                    <JsonPane label="" raw_json=raw_json id_prefix="file-upload" />
                }.into_any()
            }}
        </div>
    }
}

#[component]
fn JsonPane(
    label: &'static str,
    raw_json: RwSignal<String>,
    id_prefix: &'static str,
) -> impl IntoView {
    let on_input = move |ev: web_sys::Event| {
        let target = ev.target().unwrap();
        let target: web_sys::HtmlTextAreaElement =
            wasm_bindgen::JsCast::unchecked_into(target);
        raw_json.set(target.value());
    };

    let on_file_change = move |ev: web_sys::Event| {
        let target = ev.target().unwrap();
        let target: web_sys::HtmlInputElement =
            wasm_bindgen::JsCast::unchecked_into(target);
        let files = target.files();
        if let Some(files) = files {
            if files.length() > 0 {
                if let Some(file) = files.get(0) {
                    let setter = raw_json;
                    let reader = web_sys::FileReader::new().unwrap();
                    let reader_clone = reader.clone();
                    let closure =
                        wasm_bindgen::closure::Closure::once_into_js(move |_: ()| {
                            if let Ok(result) = reader_clone.result() {
                                if let Some(text) = result.as_string() {
                                    setter.set(text);
                                }
                            }
                        });
                    let _ = reader.read_as_text(&file);
                    std::mem::forget(closure);
                }
            }
        }
    };

    let format_json = move |_| {
        let json = raw_json.get();
        if let Ok(value) = json_parser::parse(&json) {
            if let Ok(formatted) = serde_json::to_string_pretty(&value) {
                raw_json.set(formatted);
            }
        }
    };

    let minify_json = move |_| {
        let json = raw_json.get();
        if let Ok(value) = json_parser::parse(&json) {
            if let Ok(minified) = serde_json::to_string(&value) {
                raw_json.set(minified);
            }
        }
    };

    let trigger_upload = move |_| {
        let doc = web_sys::window().unwrap().document().unwrap();
        if let Some(el) = doc.get_element_by_id(id_prefix) {
            let input: web_sys::HtmlInputElement =
                wasm_bindgen::JsCast::unchecked_into(el);
            input.click();
        }
    };

    let textarea_ref = NodeRef::<leptos::html::Textarea>::new();

    Effect::new(move |_| {
        if let Some(el) = textarea_ref.get() {
            let current = el.value();
            let signal_val = raw_json.get();
            if current != signal_val {
                el.set_value(&signal_val);
            }
        }
    });

    view! {
        <div class="input-pane">
            {if !label.is_empty() {
                view! { <div class="pane-header">{label}</div> }.into_any()
            } else {
                view! { <span style="display: none;"></span> }.into_any()
            }}
            <div class="input-toolbar">
                <button on:click=format_json>"Format"</button>
                <button on:click=minify_json>"Minify"</button>
                <button on:click=trigger_upload>"Upload File"</button>
                <input
                    id=id_prefix
                    type="file"
                    accept=".json"
                    style="display: none;"
                    on:change=on_file_change
                />
            </div>
            <textarea
                class="json-textarea"
                placeholder="Paste your JSON here..."
                on:input=on_input
                node_ref=textarea_ref
            />
        </div>
    }
}

fn error_view(e: json_parser::ParseError) -> AnyView {
    view! {
        <div class="error-message">
            <span class="error-line">"Error at line "</span>
            <span>{e.line}</span>
            <span>", column "</span>
            <span>{e.column}</span>
            <span>": "</span>
            <span>{e.message}</span>
        </div>
    }.into_any()
}

#[component]
fn ViewPanel(
    active_tab: RwSignal<ViewTab>,
    parsed_value: RwSignal<Option<Value>>,
    has_error: RwSignal<Option<json_parser::ParseError>>,
    parsed_value_b: RwSignal<Option<Value>>,
    has_error_b: RwSignal<Option<json_parser::ParseError>>,
    ignore_paths: RwSignal<String>,
    array_order_insensitive: RwSignal<bool>,
    current_diff_index: RwSignal<usize>,
) -> impl IntoView {
    // Memo: track which view state we're in to avoid recreating components
    let view_state = Memo::new(move |_| {
        let error = has_error.get();
        let value = parsed_value.get();
        let error_b = has_error_b.get();
        let value_b = parsed_value_b.get();
        let tab = active_tab.get();
        (error, value, error_b, value_b, tab)
    });

    view! {
        <div class="view-panel">
            <ViewTabs active_tab=active_tab />
            <div class="tab-content">
                {move || {
                    let (error, value, error_b, value_b, tab) = view_state.get();

                    if tab == ViewTab::Compare {
                        if let Some(e) = error {
                            error_view(e)
                        } else if let Some(e) = error_b {
                            error_view(e)
                        } else if let (Some(a), Some(b)) = (&value, &value_b) {
                            view! {
                                <CompareView
                                    left=a.clone()
                                    right=b.clone()
                                    ignore_paths=ignore_paths
                                    array_order_insensitive=array_order_insensitive
                                    current_index=current_diff_index
                                />
                            }.into_any()
                        } else {
                            view! {
                                <div class="empty-state">
                                    <div class="empty-state-icon">"A\u{2194}B"</div>
                                    <div class="empty-state-text">"Nothing to compare yet"</div>
                                    <div class="empty-state-hint">"Paste or upload JSON in both panes to see the differences"</div>
                                </div>
                            }.into_any()
                        }
                    } else if let Some(e) = error {
                        error_view(e)
                    } else if let Some(value) = value {
                        match tab {
                            ViewTab::Tree => view! { <TreeView value=value.clone() /> }.into_any(),
                            ViewTab::Graph => view! { <GraphView value=value.clone() /> }.into_any(),
                            ViewTab::Table => view! { <TableView value=value.clone() /> }.into_any(),
                            ViewTab::Schema => view! { <SchemaView value=value.clone() /> }.into_any(),
                            ViewTab::Entity => view! { <EntityView value=value.clone() /> }.into_any(),
                            ViewTab::Compare => view! { <span></span> }.into_any(),
                        }
                    } else {
                        view! {
                            <div class="empty-state">
                                <div class="empty-state-icon">"{ }"</div>
                                <div class="empty-state-text">"No JSON to display"</div>
                                <div class="empty-state-hint">"Paste or upload JSON to get started"</div>
                            </div>
                        }.into_any()
                    }
                }}
            </div>
        </div>
    }
}