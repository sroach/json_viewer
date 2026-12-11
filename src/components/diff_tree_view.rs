use leptos::prelude::*;
use serde_json::Value;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

use crate::components::tree_view::{parse_json_path, resolve_path, PathSegment};
use crate::services::json_diff::{DiffEntry, DiffKind};

/// A diff entry keyed by its canonical path segments, as used by the tree
/// nodes (`["store", "book", "0"]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffPath {
    pub path: Vec<String>,
    pub kind: DiffKind,
}

/// Converts a diff entry's JSONPath (`$.store.book[0]`) into canonical
/// tree-path segments. `None` for paths the parser rejects.
pub fn to_canonical_path(json_path: &str) -> Option<Vec<String>> {
    parse_json_path(json_path)
        .ok()
        .map(|segs| segs.iter().map(PathSegment::to_canonical).collect())
}

/// Maps every diff entry to its canonical path, skipping unparseable ones.
pub fn build_diff_paths(entries: &[DiffEntry]) -> Vec<DiffPath> {
    entries
        .iter()
        .filter_map(|e| {
            to_canonical_path(&e.path).map(|path| DiffPath {
                path,
                kind: e.kind,
            })
        })
        .collect()
}

/// The diff kind that applies to the node at `node_path` in a tree.
/// Exact path matches win; otherwise the longest `Added`/`Removed` subtree
/// match applies, so whole added/removed objects get colored, not just the
/// entry's own row.
pub fn lookup_node_kind(paths: &[DiffPath], node_path: &[String]) -> Option<DiffKind> {
    let mut best: Option<(usize, DiffKind)> = None;
    for p in paths {
        if p.path == node_path {
            return Some(p.kind);
        }
        let is_subtree = matches!(p.kind, DiffKind::Added | DiffKind::Removed)
            && node_path.len() > p.path.len()
            && node_path.starts_with(&p.path);
        if is_subtree && best.map(|(len, _)| len < p.path.len()).unwrap_or(true) {
            best = Some((p.path.len(), p.kind));
        }
    }
    best.map(|(_, kind)| kind)
}

/// The node to highlight in `root` for a diff entry: the entry's full path
/// when it resolves in this tree, otherwise the nearest resolvable ancestor
/// (excluding the root itself), so navigating to a removed entry scrolls
/// tree A to the value and tree B to its parent container. `None` when the
/// tree has nothing meaningful to target.
pub fn highlight_target(root: &Value, entry: &DiffEntry) -> Option<Vec<String>> {
    let segs = parse_json_path(&entry.path).ok()?;
    if segs.is_empty() {
        return None;
    }
    let canonical: Vec<String> = segs.iter().map(PathSegment::to_canonical).collect();
    if resolve_path(root, &segs).is_some() {
        return Some(canonical);
    }
    for n in (1..segs.len()).rev() {
        if resolve_path(root, &segs[..n]).is_some() {
            return Some(canonical[..n].to_vec());
        }
    }
    None
}

/// Scrolls the pane's current-node ring into view on the next animation
/// frame, after Leptos has re-rendered the DOM (same one-shot pattern as
/// the tree view's search highlight).
fn schedule_scroll_to_current(container_id: &'static str) {
    let document = web_sys::window().and_then(|w| w.document());
    let callback = Closure::once(Box::new(move || {
        let Some(doc) = document.as_ref() else { return };
        let Some(container) = doc.get_element_by_id(container_id) else { return };
        if let Ok(Some(el)) = container.query_selector(".diff-tree-node--current") {
            let _ = el.scroll_into_view();
        }
    }) as Box<dyn FnMut()>);
    if let Some(window) = web_sys::window() {
        let _ = window.request_animation_frame(callback.as_ref().unchecked_ref());
    }
    callback.forget();
}

/// Read-only, side-by-side rendering of the two compared documents. Nodes
/// involved in a difference get a kind-colored background (green added,
/// red removed, yellow modified, purple type-changed) and the navigation
/// target gets an accent ring + is scrolled into view in both panes.
#[component]
pub fn DiffTreeView(
    left: Value,
    right: Value,
    diff: Memo<Vec<DiffEntry>>,
    current_index: RwSignal<usize>,
) -> impl IntoView {
    // Diff entries keyed by canonical tree paths, recomputed with the diff.
    let paths = Memo::new(move |_| build_diff_paths(&diff.get()));

    let current_entry = Memo::new(move |_| diff.get().into_iter().nth(current_index.get()));

    let left_for_target = left.clone();
    let target_a =
        Memo::new(move |_| current_entry.get().and_then(|e| highlight_target(&left_for_target, &e)));
    let right_for_target = right.clone();
    let target_b =
        Memo::new(move |_| current_entry.get().and_then(|e| highlight_target(&right_for_target, &e)));

    // Scroll each pane to the current target whenever navigation moves.
    Effect::new(move |_| {
        let a = target_a.get();
        let b = target_b.get();
        if a.is_none() && b.is_none() {
            return;
        }
        schedule_scroll_to_current("diff-tree-pane-a");
        schedule_scroll_to_current("diff-tree-pane-b");
    });

    view! {
        <div class="diff-tree-container">
            <div class="diff-tree-pane" id="diff-tree-pane-a">
                <div class="diff-tree-pane-header">
                    <span class="diff-tree-pane-label">"A"</span>
                    <span class="diff-tree-legend">
                        <span class="diff-legend-item">
                            <span class="diff-legend-dot diff-legend-dot--removed"/>"removed"
                        </span>
                        <span class="diff-legend-item">
                            <span class="diff-legend-dot diff-legend-dot--modified"/>"modified"
                        </span>
                    </span>
                </div>
                <div class="diff-tree-pane-body">
                    {render_diff_node(left, None, Vec::new(), paths, target_a)}
                </div>
            </div>
            <div class="diff-tree-pane" id="diff-tree-pane-b">
                <div class="diff-tree-pane-header">
                    <span class="diff-tree-pane-label">"B"</span>
                    <span class="diff-tree-legend">
                        <span class="diff-legend-item">
                            <span class="diff-legend-dot diff-legend-dot--added"/>"added"
                        </span>
                        <span class="diff-legend-item">
                            <span class="diff-legend-dot diff-legend-dot--modified"/>"modified"
                        </span>
                    </span>
                </div>
                <div class="diff-tree-pane-body">
                    {render_diff_node(right, None, Vec::new(), paths, target_b)}
                </div>
            </div>
        </div>
    }
}

/// Expanded by its own toggle, or forced open as an ancestor of the current
/// navigation target so scrolling can reach it.
fn is_expanded_fn(
    expanded: RwSignal<bool>,
    node_path: RwSignal<Vec<String>>,
    target: Memo<Option<Vec<String>>>,
) -> impl Fn() -> bool + Copy + 'static {
    move || {
        if expanded.get() {
            return true;
        }
        let p = node_path.get();
        target
            .get()
            .as_ref()
            .map(|t| p.len() < t.len() && t.starts_with(p.as_slice()))
            .unwrap_or(false)
    }
}

fn render_diff_node(
    value: Value,
    key_name: Option<String>,
    path: Vec<String>,
    paths: Memo<Vec<DiffPath>>,
    target: Memo<Option<Vec<String>>>,
) -> AnyView {
    // The node's path lives in a signal so the shared closures below capture
    // only `Copy` handles — the same pattern the plain tree view uses.
    let node_path = RwSignal::new(path);

    // Reactive row class: base tree styling + diff kind color + current ring.
    // `diff-tree-node` is always present so the double-class CSS selectors
    // (which outrank `.tree-node-content:hover`) can match.
    let content_class = move || {
        let node_path = node_path.get();
        let mut classes = String::from("tree-node-content diff-tree-node");
        if let Some(kind) = lookup_node_kind(&paths.get(), &node_path) {
            classes.push_str(" diff-tree-node--");
            classes.push_str(kind.css_class());
        }
        let is_current = target
            .get()
            .as_ref()
            .map(|t| t == &node_path)
            .unwrap_or(false);
        if is_current {
            classes.push_str(" diff-tree-node--current");
        }
        classes
    };

    match value {
        Value::Object(map) => {
            let expanded = RwSignal::new(true);
            let is_expanded = is_expanded_fn(expanded, node_path, target);
            let len = map.len();

            let on_click = move |_| {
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
                                        view! { {render_diff_node(v.clone(), Some(k.clone()), child_path, paths, target)} }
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
            let is_expanded = is_expanded_fn(expanded, node_path, target);
            let len = arr.len();

            let on_click = move |_| {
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
                                        view! { {render_diff_node(v.clone(), Some(i.to_string()), child_path, paths, target)} }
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
        Value::String(s) => leaf_node(key_name, "string", "type-string", "tree-value-string", s, content_class),
        Value::Number(n) => leaf_node(key_name, "number", "type-number", "tree-value-number", n.to_string(), content_class),
        Value::Bool(b) => leaf_node(key_name, "boolean", "type-boolean", "tree-value-boolean", b.to_string(), content_class),
        Value::Null => leaf_node(key_name, "null", "type-null", "tree-value-null", "null".to_string(), content_class),
    }
}

/// Shared renderer for the scalar leaf rows (string/number/boolean/null).
fn leaf_node(
    key_name: Option<String>,
    type_name: &'static str,
    type_class: &'static str,
    value_class: &'static str,
    display: String,
    content_class: impl Fn() -> String + Send + 'static,
) -> AnyView {
    let badge_class = format!("tree-type-badge {}", type_class);
    view! {
        <div class="tree-node">
            <div class=content_class>
                <span class="tree-toggle"></span>
                {key_name.as_ref().map(|k| view! { <span class="tree-key">{k.clone()}: </span> }.into_view())}
                <span class=badge_class>{type_name}</span>
                <span class=value_class>{display}</span>
            </div>
        </div>
    }.into_any()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn entry(kind: DiffKind, path: &str) -> DiffEntry {
        DiffEntry {
            kind,
            path: path.to_string(),
            old_value: None,
            new_value: None,
        }
    }

    #[test]
    fn given_canonical_path_when_built_then_segments_are_flat_strings() {
        let paths = build_diff_paths(&[entry(DiffKind::Modified, "$.items[2].name")]);
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0].path, vec!["items", "2", "name"]);
        assert_eq!(paths[0].kind, DiffKind::Modified);
    }

    #[test]
    fn given_modified_entry_when_looking_up_node_then_only_exact_path_matches() {
        let paths = build_diff_paths(&[entry(DiffKind::Modified, "$.user.age")]);
        assert_eq!(
            lookup_node_kind(&paths, &["user".to_string(), "age".to_string()]),
            Some(DiffKind::Modified)
        );
        assert_eq!(lookup_node_kind(&paths, &["user".to_string()]), None);
    }

    #[test]
    fn given_added_object_entry_when_looking_up_node_then_subtree_is_added() {
        let paths = build_diff_paths(&[entry(DiffKind::Added, "$.meta")]);
        assert_eq!(
            lookup_node_kind(&paths, &["meta".to_string()]),
            Some(DiffKind::Added)
        );
        assert_eq!(
            lookup_node_kind(&paths, &["meta".to_string(), "tags".to_string()]),
            Some(DiffKind::Added)
        );
    }

    #[test]
    fn given_removed_entry_when_looking_up_node_then_subtree_is_removed() {
        let paths = build_diff_paths(&[entry(DiffKind::Removed, "$.legacy[0]")]);
        assert_eq!(
            lookup_node_kind(&paths, &["legacy".to_string(), "0".to_string()]),
            Some(DiffKind::Removed)
        );
        assert_eq!(
            lookup_node_kind(&paths, &["legacy".to_string(), "0".to_string(), "x".to_string()]),
            Some(DiffKind::Removed)
        );
    }

    #[test]
    fn given_type_changed_entry_when_looking_up_node_then_no_subtree_spread() {
        let paths = build_diff_paths(&[entry(DiffKind::TypeChanged, "$.x")]);
        assert_eq!(
            lookup_node_kind(&paths, &["x".to_string()]),
            Some(DiffKind::TypeChanged)
        );
        assert_eq!(lookup_node_kind(&paths, &["x".to_string(), "y".to_string()]), None);
    }

    #[test]
    fn given_exact_match_among_subtrees_when_looking_up_node_then_exact_wins() {
        let paths = build_diff_paths(&[
            entry(DiffKind::Added, "$.a"),
            entry(DiffKind::Modified, "$.a.b"),
        ]);
        assert_eq!(
            lookup_node_kind(&paths, &["a".to_string(), "b".to_string()]),
            Some(DiffKind::Modified)
        );
    }

    #[test]
    fn given_removed_entry_when_highlighting_then_a_gets_full_path_b_gets_parent() {
        let a = json!({"user": {"age": 30, "city": "NYC"}});
        let b = json!({"user": {}});
        let e = entry(DiffKind::Removed, "$.user.city");
        assert_eq!(
            highlight_target(&a, &e),
            Some(vec!["user".to_string(), "city".to_string()])
        );
        assert_eq!(highlight_target(&b, &e), Some(vec!["user".to_string()]));
    }

    #[test]
    fn given_added_entry_when_highlighting_then_b_gets_full_path_a_gets_parent() {
        let a = json!({"user": {}});
        let b = json!({"user": {"age": 30}});
        let e = entry(DiffKind::Added, "$.user.age");
        assert_eq!(
            highlight_target(&b, &e),
            Some(vec!["user".to_string(), "age".to_string()])
        );
        assert_eq!(highlight_target(&a, &e), Some(vec!["user".to_string()]));
    }

    #[test]
    fn given_top_level_added_entry_when_highlighting_then_missing_side_has_no_target() {
        let a = json!({});
        let b = json!({"fresh": 1});
        let e = entry(DiffKind::Added, "$.fresh");
        assert_eq!(highlight_target(&b, &e), Some(vec!["fresh".to_string()]));
        // Only the root would resolve on side A, and the root is excluded.
        assert_eq!(highlight_target(&a, &e), None);
    }

    #[test]
    fn given_modified_entry_when_highlighting_then_both_sides_get_full_path() {
        let a = json!({"user": {"age": 30}});
        let b = json!({"user": {"age": 31}});
        let e = entry(DiffKind::Modified, "$.user.age");
        assert_eq!(
            highlight_target(&a, &e),
            Some(vec!["user".to_string(), "age".to_string()])
        );
        assert_eq!(
            highlight_target(&b, &e),
            Some(vec!["user".to_string(), "age".to_string()])
        );
    }
}