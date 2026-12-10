use leptos::prelude::*;
use serde_json::Value;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

/// One segment of a JSON path: an object key or an array index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathSegment {
    Key(String),
    Index(usize),
}

impl PathSegment {
    /// Canonical string form used in `data-path` attributes and display.
    pub fn to_canonical(&self) -> String {
        match self {
            PathSegment::Key(k) => k.clone(),
            PathSegment::Index(i) => i.to_string(),
        }
    }
}

/// Parses a JSON path in dot/bracket notation: `$.store.book[0].title`,
/// `store.book.0.title`, or `$."my.key"`. A leading `$` is optional.
/// Returns the parsed segments, or a human-readable error message.
pub fn parse_json_path(input: &str) -> Result<Vec<PathSegment>, String> {
    let s = input.trim();
    let bytes = s.as_bytes();
    let mut pos = 0;

    // Optional leading `$` root marker.
    if pos < bytes.len() && bytes[pos] == b'$' {
        pos += 1;
    }

    let mut segments: Vec<PathSegment> = Vec::new();
    while pos < bytes.len() {
        match bytes[pos] {
            b'.' => {
                pos += 1;
                // A quoted key may contain dots and brackets: `."my.key"`.
                if pos < bytes.len() && bytes[pos] == b'"' {
                    pos += 1;
                    let start = pos;
                    while pos < bytes.len() && bytes[pos] != b'"' {
                        pos += 1;
                    }
                    if pos >= bytes.len() {
                        return Err("Unterminated quote in path".to_string());
                    }
                    let key = &s[start..pos];
                    pos += 1; // closing quote
                    if key.is_empty() {
                        return Err("Empty quoted key in path".to_string());
                    }
                    segments.push(PathSegment::Key(key.to_string()));
                } else {
                    let start = pos;
                    while pos < bytes.len() && bytes[pos] != b'.' && bytes[pos] != b'[' {
                        pos += 1;
                    }
                    let key = &s[start..pos];
                    if key.is_empty() {
                        return Err(format!("Empty path segment at position {}", start));
                    }
                    segments.push(PathSegment::Key(key.to_string()));
                }
            }
            b'[' => {
                pos += 1;
                let start = pos;
                while pos < bytes.len() && bytes[pos] != b']' {
                    pos += 1;
                }
                if pos >= bytes.len() {
                    return Err("Unmatched '[' in path".to_string());
                }
                let inner = &s[start..pos];
                pos += 1; // closing bracket
                let index = inner
                    .trim()
                    .parse::<usize>()
                    .map_err(|_| format!("Invalid array index '{}' in path", inner.trim()))?;
                segments.push(PathSegment::Index(index));
            }
            c => {
                // Bare notation without a leading dot: `store.book[0]`.
                if !segments.is_empty() {
                    return Err(format!(
                        "Unexpected character '{}' at position {}",
                        c as char, pos
                    ));
                }
                let start = pos;
                while pos < bytes.len() && bytes[pos] != b'.' && bytes[pos] != b'[' {
                    pos += 1;
                }
                segments.push(PathSegment::Key(s[start..pos].to_string()));
            }
        }
    }

    Ok(segments)
}

/// Resolves parsed path segments against a JSON value.
/// Numeric keys index into arrays (`a.0` ≡ `a[0]`) and indices look up
/// stringified keys in objects, so mixed notation works either way.
pub fn resolve_path<'a>(root: &'a Value, segments: &[PathSegment]) -> Option<&'a Value> {
    let mut current = root;
    for segment in segments {
        current = match (current, segment) {
            (Value::Object(map), PathSegment::Key(key)) => map.get(key)?,
            (Value::Array(arr), PathSegment::Index(i)) => arr.get(*i)?,
            (Value::Array(arr), PathSegment::Key(key)) => {
                let i: usize = key.parse().ok()?;
                arr.get(i)?
            }
            (Value::Object(map), PathSegment::Index(i)) => map.get(&i.to_string())?,
            _ => return None,
        };
    }
    Some(current)
}

/// Scrolls the highlighted tree node into view on the next animation frame,
/// after Leptos has re-rendered the DOM. One-shot closure: `forget()` hands
/// ownership to the browser and `Closure::once` frees it after the call.
fn scroll_highlight_into_view() {
    let document = web_sys::window().and_then(|w| w.document());
    let callback = Closure::once(Box::new(move || {
        if let Some(el) = document
            .as_ref()
            .and_then(|d| d.query_selector(".tree-node--highlight").ok())
            .flatten()
        {
            let _ = el.scroll_into_view();
        }
    }) as Box<dyn FnMut()>);
    if let Some(window) = web_sys::window() {
        let _ = window.request_animation_frame(callback.as_ref().unchecked_ref());
    }
    callback.forget();
}

#[component]
pub fn TreeView(value: Value) -> impl IntoView {
    let collapsed = RwSignal::new(false);

    // Canonical path of the node targeted by the last successful search.
    let highlight_path: RwSignal<Option<Vec<String>>> = RwSignal::new(None);
    let search_input = RwSignal::new(String::new());
    let search_error: RwSignal<Option<String>> = RwSignal::new(None);

    let search_value = value.clone();
    // Rc so the click and keydown handlers can each own a share of the
    // search logic (Leptos event closures must be 'static).
    let run_search = std::rc::Rc::new(move |raw: &str| {
        let query = raw.trim();
        if query.is_empty() {
            // Empty query clears any previous highlight and error.
            highlight_path.set(None);
            search_error.set(None);
            return;
        }
        match parse_json_path(query) {
            Err(msg) => {
                search_error.set(Some(msg));
            }
            Ok(segments) => {
                if resolve_path(&search_value, &segments).is_none() {
                    search_error.set(Some(format!("No value at path {}", query)));
                    return;
                }
                search_error.set(None);
                let canonical: Vec<String> =
                    segments.iter().map(PathSegment::to_canonical).collect();
                highlight_path.set(Some(canonical));
                scroll_highlight_into_view();
            }
        }
    });

    let on_search = {
        let run_search = std::rc::Rc::clone(&run_search);
        move |_| run_search(&search_input.get_untracked())
    };
    let on_input = move |ev: web_sys::Event| {
        let target = ev.target().unwrap();
        let input: web_sys::HtmlInputElement = wasm_bindgen::JsCast::unchecked_into(target);
        search_input.set(input.value());
    };
    let on_keydown = {
        let run_search = std::rc::Rc::clone(&run_search);
        move |ev: web_sys::KeyboardEvent| {
            if ev.key() == "Enter" {
                run_search(&search_input.get_untracked());
            }
        }
    };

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
                <div class="tree-search">
                    <input
                        class="tree-search-input"
                        type="text"
                        placeholder="Go to path: $.store.book[0]"
                        aria_label="JSON path"
                        prop:value=move || search_input.get()
                        on:input=on_input
                        on:keydown=on_keydown
                    />
                    <button on:click=on_search aria_label="Go to path">"Go"</button>
                </div>
            </div>
            {move || search_error.get().map(|msg| view! {
                <div class="tree-search-error" role="alert">{msg}</div>
            })}
            {render_tree_node(value, None, Vec::new(), 0, collapsed, highlight_path)}
        </div>
    }
}

fn render_tree_node(
    value: Value,
    key_name: Option<String>,
    path: Vec<String>,
    depth: usize,
    collapsed: RwSignal<bool>,
    highlight_path: RwSignal<Option<Vec<String>>>,
) -> AnyView {
    // The node's path lives in a signal so the shared closures below capture
    // only `Copy` handles (RwSignal is Copy for any T) and can be reused in
    // multiple reactive contexts — the same pattern the toggle/children use.
    let node_path = RwSignal::new(path);

    // Reactive row class; the highlight variant gets an accent ring + pulse.
    let content_class = move || {
        let is_target = highlight_path
            .get()
            .as_ref()
            .map(|t| &**t == &*node_path.get())
            .unwrap_or(false);
        if is_target {
            "tree-node-content tree-node--highlight"
        } else {
            "tree-node-content"
        }
    };

    match value {
        Value::Object(map) => {
            let expanded = RwSignal::new(true);
            let len = map.len();

            // Expanded by its own toggle, or forced open as an ancestor of
            // the current search target.
            let is_expanded = move || {
                if expanded.get() && !collapsed.get() {
                    return true;
                }
                let p = node_path.get();
                highlight_path
                    .get()
                    .as_ref()
                    .map(|t| p.len() < t.len() && t.starts_with(&*p))
                    .unwrap_or(false)
            };

            let on_click = move |_| {
                collapsed.set(false);
                expanded.update(|v| *v = !*v);
            };

            view! {
                <div class="tree-node">
                    <div class=content_class on:click=on_click>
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
                                        let mut child_path = node_path.get_untracked();
                                        child_path.push(k.clone());
                                        view! { {render_tree_node(v.clone(), Some(k.clone()), child_path, depth + 1, collapsed, highlight_path)} }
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

            let is_expanded = move || {
                if expanded.get() && !collapsed.get() {
                    return true;
                }
                let p = node_path.get();
                highlight_path
                    .get()
                    .as_ref()
                    .map(|t| p.len() < t.len() && t.starts_with(&*p))
                    .unwrap_or(false)
            };

            let on_click = move |_| {
                collapsed.set(false);
                expanded.update(|v| *v = !*v);
            };

            view! {
                <div class="tree-node">
                    <div class=content_class on:click=on_click>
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
                                        let mut child_path = node_path.get_untracked();
                                        child_path.push(i.to_string());
                                        view! { {render_tree_node(v.clone(), Some(i.to_string()), child_path, depth + 1, collapsed, highlight_path)} }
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
                    <div class=content_class>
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
                    <div class=content_class>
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
                    <div class=content_class>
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
                    <div class=content_class>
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Value {
        json!({
            "store": {
                "book": [
                    { "title": "Sayings of the Century", "price": 8.95 },
                    { "title": "Moby Dick", "price": 22.99 }
                ],
                "bicycle": { "color": "red" }
            },
            "expensive": 10,
            "my.key": "quoted",
            "flag": true,
            "nothing": null
        })
    }

    fn parse_ok(input: &str) -> Vec<PathSegment> {
        parse_json_path(input).unwrap_or_else(|e| panic!("{} should parse: {}", input, e))
    }

    #[test]
    fn given_root_marker_when_parsed_then_no_segments() {
        assert_eq!(parse_ok("$"), vec![]);
        assert_eq!(parse_ok("$  "), vec![]);
    }

    #[test]
    fn given_dotted_path_when_parsed_then_key_segments() {
        assert_eq!(
            parse_ok("$.store.book.title"),
            vec![
                PathSegment::Key("store".into()),
                PathSegment::Key("book".into()),
                PathSegment::Key("title".into())
            ]
        );
    }

    #[test]
    fn given_bare_path_without_dollar_when_parsed_then_key_segments() {
        assert_eq!(
            parse_ok("store.bicycle.color"),
            vec![
                PathSegment::Key("store".into()),
                PathSegment::Key("bicycle".into()),
                PathSegment::Key("color".into())
            ]
        );
    }

    #[test]
    fn given_bracket_indices_when_parsed_then_index_segments() {
        assert_eq!(
            parse_ok("$.store.book[0].title"),
            vec![
                PathSegment::Key("store".into()),
                PathSegment::Key("book".into()),
                PathSegment::Index(0),
                PathSegment::Key("title".into())
            ]
        );
        assert_eq!(parse_ok("items[42]"), vec![PathSegment::Key("items".into()), PathSegment::Index(42)]);
    }

    #[test]
    fn given_quoted_key_when_parsed_then_dots_and_brackets_are_literal() {
        assert_eq!(parse_ok("$.\"my.key\""), vec![PathSegment::Key("my.key".into())]);
        assert_eq!(
            parse_ok("$.\"weird [0] key\""),
            vec![PathSegment::Key("weird [0] key".into())]
        );
    }

    #[test]
    fn given_malformed_paths_when_parsed_then_errors() {
        assert!(parse_json_path("$.a[").is_err()); // unmatched bracket
        assert!(parse_json_path("$.a[x]").is_err()); // non-numeric index
        assert!(parse_json_path("$[-1]").is_err()); // negative index
        assert!(parse_json_path("$.a[1").is_err()); // unmatched bracket
        assert!(parse_json_path("$.\"unterminated").is_err());
        assert!(parse_json_path("$.a..b").is_err()); // empty segment
        assert!(parse_json_path("$.a[0]b").is_err()); // trailing garbage after bracket
        assert!(parse_json_path("$.\"\"").is_err()); // empty quoted key
    }

    #[test]
    fn given_valid_path_when_resolved_then_value_found() {
        let v = sample();
        let got = resolve_path(&v, &parse_ok("$.store.book[1].title"));
        assert_eq!(got, Some(&json!("Moby Dick")));
        assert_eq!(
            resolve_path(&v, &parse_ok("$.store.bicycle.color")),
            Some(&json!("red"))
        );
        assert_eq!(resolve_path(&v, &parse_ok("$")), Some(&v));
    }

    #[test]
    fn given_numeric_key_when_resolved_against_array_then_indexes() {
        let v = sample();
        // Dot notation with numeric segments must reach array elements.
        assert_eq!(
            resolve_path(&v, &parse_ok("$.store.book.0.title")),
            Some(&json!("Sayings of the Century"))
        );
    }

    #[test]
    fn given_missing_or_out_of_bounds_when_resolved_then_none() {
        let v = sample();
        assert_eq!(resolve_path(&v, &parse_ok("$.store.nope")), None);
        assert_eq!(resolve_path(&v, &parse_ok("$.store.book[9]")), None);
        assert_eq!(resolve_path(&v, &parse_ok("$.expensive.deep")), None); // scalar has no children
        assert_eq!(resolve_path(&v, &parse_ok("$.store[3].color")), None); // object indexed out of string-map range
    }

    #[test]
    fn given_index_segment_when_resolved_against_object_then_string_key_lookup() {
        let v = json!({ "0": "zeroth", "1": "first" });
        assert_eq!(resolve_path(&v, &[PathSegment::Index(1)]), Some(&json!("first")));
        assert_eq!(resolve_path(&v, &[PathSegment::Index(5)]), None);
    }
}