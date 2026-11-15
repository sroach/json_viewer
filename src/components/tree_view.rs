use leptos::prelude::*;
use serde_json::Value;

#[component]
pub fn TreeView(value: Value) -> impl IntoView {
    let collapsed = RwSignal::new(false);

    let on_expand_all = move |_| {
        collapsed.set(false);
    };
    let on_collapse_all = move |_| {
        collapsed.set(true);
    };

    view! {
        <div class="tree-view">
            <div class="tree-toolbar">
                <button on:click=on_expand_all>"Expand All"</button>
                <button on:click=on_collapse_all>"Collapse All"</button>
            </div>
            {render_tree_node(value, None, 0, collapsed)}
        </div>
    }
}

fn render_tree_node(value: Value, key_name: Option<String>, depth: usize, collapsed: RwSignal<bool>) -> AnyView {
    match value {
        Value::Object(map) => {
            let expanded = RwSignal::new(true);
            let len = map.len();

            let is_expanded = move || expanded.get() && !collapsed.get();

            let on_click = move |_| {
                collapsed.set(false);
                expanded.update(|v| *v = !*v);
            };

            view! {
                <div class="tree-node">
                    <div class="tree-node-content" on:click=on_click>
                        <span class="tree-toggle">{move || if is_expanded() { "▼" } else { "▶" }}</span>
                        {key_name.as_ref().map(|k| view! { <span class="tree-key">{k.clone()}: </span> }.into_view())}
                        <span class="tree-type-badge type-object">"object"</span>
                        <span>"{" </span>
                        <span>{len} items</span>
                        <span>" }"</span>
                    </div>
                    {move || {
                        if is_expanded() {
                            Some(view! {
                                <div class="tree-children">
                                    {map.iter().map(|(k, v)| {
                                        view! { {render_tree_node(v.clone(), Some(k.clone()), depth + 1, collapsed)} }
                                    }).collect_view()}
                                </div>
                            }.into_view())
                        } else {
                            None
                        }
                    }}
                </div>
            }.into_any()
        }
        Value::Array(arr) => {
            let expanded = RwSignal::new(true);
            let len = arr.len();

            let is_expanded = move || expanded.get() && !collapsed.get();

            let on_click = move |_| {
                collapsed.set(false);
                expanded.update(|v| *v = !*v);
            };

            view! {
                <div class="tree-node">
                    <div class="tree-node-content" on:click=on_click>
                        <span class="tree-toggle">{move || if is_expanded() { "▼" } else { "▶" }}</span>
                        {key_name.as_ref().map(|k| view! { <span class="tree-key">{k.clone()}: </span> }.into_view())}
                        <span class="tree-type-badge type-array">"array"</span>
                        <span>"[" </span>
                        <span>{len} items</span>
                        <span>" ]"</span>
                    </div>
                    {move || {
                        if is_expanded() {
                            Some(view! {
                                <div class="tree-children">
                                    {arr.iter().enumerate().map(|(i, v)| {
                                        view! { {render_tree_node(v.clone(), Some(i.to_string()), depth + 1, collapsed)} }
                                    }).collect_view()}
                                </div>
                            }.into_view())
                        } else {
                            None
                        }
                    }}
                </div>
            }.into_any()
        }
        Value::String(_s) => {
            view! {
                <div class="tree-node">
                    <div class="tree-node-content">
                        <span class="tree-toggle"></span>
                        {key_name.as_ref().map(|k| view! { <span class="tree-key">{k.clone()}: </span> }.into_view())}
                        <span class="tree-type-badge type-string">"string"</span>
                        <span class="tree-value-string">"{_s}"</span>
                    </div>
                </div>
            }.into_any()
        }
        Value::Number(n) => {
            view! {
                <div class="tree-node">
                    <div class="tree-node-content">
                        <span class="tree-toggle"></span>
                        {key_name.as_ref().map(|k| view! { <span class="tree-key">{k.clone()}: </span> }.into_view())}
                        <span class="tree-type-badge type-number">"number"</span>
                        <span class="tree-value-number">{n.to_string()}</span>
                    </div>
                </div>
            }.into_any()
        }
        Value::Bool(b) => {
            view! {
                <div class="tree-node">
                    <div class="tree-node-content">
                        <span class="tree-toggle"></span>
                        {key_name.as_ref().map(|k| view! { <span class="tree-key">{k.clone()}: </span> }.into_view())}
                        <span class="tree-type-badge type-boolean">"boolean"</span>
                        <span class="tree-value-boolean">{b.to_string()}</span>
                    </div>
                </div>
            }.into_any()
        }
        Value::Null => {
            view! {
                <div class="tree-node">
                    <div class="tree-node-content">
                        <span class="tree-toggle"></span>
                        {key_name.as_ref().map(|k| view! { <span class="tree-key">{k.clone()}: </span> }.into_view())}
                        <span class="tree-type-badge type-null">"null"</span>
                        <span class="tree-value-null">"null"</span>
                    </div>
                </div>
            }.into_any()
        }
    }
}
