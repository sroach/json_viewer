use leptos::prelude::*;
use serde_json::Value;

use crate::services::json_parser;
use crate::components::{TreeView, GraphView, TableView, SchemaView, EntityView, ViewTabs, AboutDialog};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ViewTab {
    Tree,
    Graph,
    Table,
    Schema,
    Entity,
}

impl ViewTab {
    pub fn label(&self) -> &'static str {
        match self {
            ViewTab::Tree => "Tree",
            ViewTab::Graph => "Graph",
            ViewTab::Table => "Table",
            ViewTab::Schema => "Schema",
            ViewTab::Entity => "Entity",
        }
    }

    pub fn all() -> &'static [ViewTab] {
        &[ViewTab::Tree, ViewTab::Graph, ViewTab::Table, ViewTab::Schema, ViewTab::Entity]
    }
}

#[component]
pub fn App() -> impl IntoView {
    let raw_json = RwSignal::new(String::new());
    let active_tab = RwSignal::new(ViewTab::Tree);
    let about_open = RwSignal::new(false);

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
                <JsonInput raw_json=raw_json />
                <ViewPanel 
                    active_tab=active_tab 
                    parsed_value=parsed_value
                    has_error=has_error
                />
            </div>
            <AboutDialog open=about_open />
        </div>
    }
}

#[component]
fn JsonInput(raw_json: RwSignal<String>) -> impl IntoView {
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
        if let Some(el) = doc.get_element_by_id("file-upload") {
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
        <div class="input-panel">
            <div class="input-toolbar">
                <button on:click=format_json>"Format"</button>
                <button on:click=minify_json>"Minify"</button>
                <button on:click=trigger_upload>"Upload File"</button>
                <input
                    id="file-upload"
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

#[component]
fn ViewPanel(
    active_tab: RwSignal<ViewTab>,
    parsed_value: RwSignal<Option<Value>>,
    has_error: RwSignal<Option<json_parser::ParseError>>,
) -> impl IntoView {
    // Memo: track which view state we're in to avoid recreating components
    let view_state = Memo::new(move |_| {
        let error = has_error.get();
        let value = parsed_value.get();
        let tab = active_tab.get();
        (error, value, tab)
    });

    view! {
        <div class="view-panel">
            <ViewTabs active_tab=active_tab />
            <div class="tab-content">
                {move || {
                    let (error, value, tab) = view_state.get();
                    
                    if let Some(e) = error {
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
                    } else if let Some(value) = value {
                        match tab {
                            ViewTab::Tree => view! { <TreeView value=value.clone() /> }.into_any(),
                            ViewTab::Graph => view! { <GraphView value=value.clone() /> }.into_any(),
                            ViewTab::Table => view! { <TableView value=value.clone() /> }.into_any(),
                            ViewTab::Schema => view! { <SchemaView value=value.clone() /> }.into_any(),
                            ViewTab::Entity => view! { <EntityView value=value.clone() /> }.into_any(),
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
