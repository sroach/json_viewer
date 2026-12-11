use leptos::prelude::*;
use serde_json::Value;

use crate::components::diff_tree_view::DiffTreeView;
use crate::services::json_diff::{self, DiffEntry, DiffKind, DiffOptions};

/// How the differences are presented below the summary bar.
#[derive(Clone, Copy, PartialEq, Eq)]
enum DiffDisplay {
    /// Flat, color-coded change list.
    List,
    /// Side-by-side trees with diff-colored nodes.
    Trees,
}

/// Truncates a compact-JSON preview to at most `max` chars (plus ellipsis).
fn truncate_preview(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let cut: String = s.chars().take(max).collect();
        format!("{cut}\u{2026}")
    }
}

#[component]
pub fn CompareView(
    left: Value,
    right: Value,
    ignore_paths: RwSignal<String>,
    array_order_insensitive: RwSignal<bool>,
    current_index: RwSignal<usize>,
) -> impl IntoView {
    // Diff recomputes only when the documents or the options change.
    // Clones keep `left`/`right` available for the tree view below.
    let left_for_diff = left.clone();
    let right_for_diff = right.clone();
    let diff = Memo::new(move |_| {
        let patterns: Vec<String> = ignore_paths
            .get()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        let opts = DiffOptions {
            ignore_patterns: patterns,
            array_order_insensitive: array_order_insensitive.get(),
        };
        json_diff::diff(&left_for_diff, &right_for_diff, &opts)
    });

    // Reset navigation whenever the diff itself changes.
    Effect::new(move |_| {
        diff.get();
        current_index.set(0);
    });

    // Scroll the current entry into view on navigation.
    Effect::new(move |_| {
        let id = format!("diff-entry-{}", current_index.get());
        if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
            if let Some(el) = doc.get_element_by_id(&id) {
                let _ = el.scroll_into_view();
            }
        }
    });

    let prev_diff = move |_| {
        current_index.update(|i| *i = i.saturating_sub(1));
    };
    let next_diff = move |_| {
        let last = diff.get().len().saturating_sub(1);
        current_index.update(|i| *i = (*i + 1).min(last));
    };

    let on_ignore_input = move |ev: web_sys::Event| {
        let target = ev.target().unwrap();
        let target: web_sys::HtmlInputElement =
            wasm_bindgen::JsCast::unchecked_into(target);
        ignore_paths.set(target.value());
    };

    let on_order_toggle = move |ev: web_sys::Event| {
        let target = ev.target().unwrap();
        let target: web_sys::HtmlInputElement =
            wasm_bindgen::JsCast::unchecked_into(target);
        array_order_insensitive.set(target.checked());
    };

    // Presentation switch: change list vs. side-by-side diff trees.
    let display_mode = RwSignal::new(DiffDisplay::List);

    view! {
        <div class="compare-view">
            <div class="compare-options">
                <label class="compare-option">
                    <input
                        type="checkbox"
                        prop:checked=move || array_order_insensitive.get()
                        on:change=on_order_toggle
                    />
                    <span>"Ignore array order"</span>
                </label>
                <input
                    class="compare-ignore-input"
                    type="text"
                    placeholder="Ignore paths (e.g. $.items[*].updatedAt), comma-separated"
                    prop:value=move || ignore_paths.get()
                    on:input=on_ignore_input
                />
                <div class="compare-display-toggle" role="group" aria_label="Diff display">
                    <button
                        class=move || format!(
                            "compare-display-button{}",
                            if display_mode.get() == DiffDisplay::List { " active" } else { "" }
                        )
                        on:click=move |_| display_mode.set(DiffDisplay::List)
                        title="Show the change list"
                    >
                        "Changes"
                    </button>
                    <button
                        class=move || format!(
                            "compare-display-button{}",
                            if display_mode.get() == DiffDisplay::Trees { " active" } else { "" }
                        )
                        on:click=move |_| display_mode.set(DiffDisplay::Trees)
                        title="Show side-by-side diff trees"
                    >
                        "Trees"
                    </button>
                </div>
            </div>
            <div class="compare-summary-bar">
                {move || {
                    let entries = diff.get();
                    let summary = json_diff::summarize(&entries);
                    if summary.total() == 0 {
                        return view! {
                            <div class="diff-summary diff-summary--clean">
                                <span class="diff-clean-icon">"\u{2713}"</span>
                                <span>"Documents are identical"</span>
                            </div>
                        }.into_any();
                    }
                    let position = (current_index.get().min(entries.len().saturating_sub(1))) + 1;
                    view! {
                        <div class="diff-summary">
                            <span class="diff-count diff-count--added">{format!("+{}", summary.added)}</span>
                            <span class="diff-count diff-count--modified">{format!("~{}", summary.modified)}</span>
                            <span class="diff-count diff-count--removed">{format!("-{}", summary.removed)}</span>
                            <span class="diff-count diff-count--type-changed">{format!("T{}", summary.type_changed)}</span>
                            <span class="diff-nav">
                                <button on:click=prev_diff title="Previous difference" aria_label="Previous difference" disabled=entries.is_empty()>
                                    "\u{2191}"
                                </button>
                                <span class="diff-position">{format!("{} / {}", position, entries.len())}</span>
                                <button on:click=next_diff title="Next difference" aria_label="Next difference" disabled=entries.is_empty()>
                                    "\u{2193}"
                                </button>
                            </span>
                        </div>
                    }.into_any()
                }}
            </div>
            {move || match display_mode.get() {
                DiffDisplay::List => view! {
                    <div class="diff-list">
                        {diff.get().into_iter().enumerate().map(|(i, entry)| {
                            view! { <DiffEntryRow entry=entry index=i current_index=current_index /> }
                        }).collect_view()}
                    </div>
                }.into_any(),
                DiffDisplay::Trees => view! {
                    <DiffTreeView
                        left=left.clone()
                        right=right.clone()
                        diff=diff
                        current_index=current_index
                    />
                }.into_any(),
            }}
        </div>
    }
}

#[component]
fn DiffEntryRow(
    entry: DiffEntry,
    index: usize,
    current_index: RwSignal<usize>,
) -> impl IntoView {
    let id = format!("diff-entry-{}", index);
    let badge_class = format!("diff-badge diff-badge--{}", entry.kind.css_class());
    let kind_class = format!("diff-entry diff-entry--{}", entry.kind.css_class());
    // Reactive: the row the navigation points at gets the highlight class.
    let kind_class = move || {
        if current_index.get() == index {
            format!("{} diff-entry--current", kind_class)
        } else {
            kind_class.clone()
        }
    };
    let on_click = move |_| current_index.set(index);

    let values_view = match (&entry.old_value, &entry.new_value) {
        (Some(old), Some(new)) => view! {
            <span class="diff-values">
                <span class="diff-value diff-value--old">{truncate_preview(old, 80)}</span>
                <span class="diff-arrow">"\u{2192}"</span>
                <span class="diff-value diff-value--new">{truncate_preview(new, 80)}</span>
            </span>
        }.into_any(),
        (None, Some(new)) => view! {
            <span class="diff-values">
                <span class="diff-value diff-value--new">{truncate_preview(new, 80)}</span>
            </span>
        }.into_any(),
        (Some(old), None) => view! {
            <span class="diff-values">
                <span class="diff-value diff-value--old">{truncate_preview(old, 80)}</span>
            </span>
        }.into_any(),
        (None, None) => view! { <span/> }.into_any(),
    };

    view! {
        <div id=id class=kind_class on:click=on_click title=entry.kind_label()>
            <span class=badge_class>{entry.kind.symbol()}</span>
            <span class="diff-path">{entry.path.clone()}</span>
            {values_view}
        </div>
    }
}

impl DiffEntry {
    fn kind_label(&self) -> String {
        match self.kind {
            DiffKind::Added => "Added in B".to_string(),
            DiffKind::Removed => "Removed (only in A)".to_string(),
            DiffKind::Modified => "Modified".to_string(),
            DiffKind::TypeChanged => "Type changed".to_string(),
        }
    }
}