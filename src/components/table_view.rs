use leptos::prelude::*;
use serde_json::Value;

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortDir {
    Asc,
    Desc,
}

#[component]
pub fn TableView(value: Value) -> AnyView {
    // Try to find an array of objects in the JSON
    let (arr, context) = find_table_array(&value);
    match arr {
        Some(arr) => {
            // Filter to only object elements (skip strings, numbers, etc.)
            let obj_arr: Vec<Value> = arr.iter()
                .filter_map(|v| {
                    if let Value::Object(m) = v {
                        Some(Value::Object(m.clone()))
                    } else {
                        None
                    }
                })
                .collect();

            if obj_arr.is_empty() {
                return view! {
                    <div class="empty-state">
                        <div class="empty-state-icon">"📋"</div>
                        <div class="empty-state-text">"Table view requires an array of objects"</div>
                        <div class="empty-state-hint">"The JSON array contains no object elements"</div>
                    </div>
                }.into_any();
            }

            let columns = extract_columns(&obj_arr);
            let sort_col = RwSignal::new(String::new());
            let sort_dir = RwSignal::new(SortDir::Asc);

            let sorted_rows = move || {
                let mut rows = obj_arr.clone();
                let col = sort_col.get();
                if !col.is_empty() {
                    let dir = sort_dir.get();
                    rows.sort_by(|a, b| {
                        let a_val = a.get(&col);
                        let b_val = b.get(&col);
                        match (a_val, b_val) {
                            (Some(Value::Number(n1)), Some(Value::Number(n2))) => {
                                let ord = n1.as_f64().unwrap().partial_cmp(&n2.as_f64().unwrap()).unwrap_or(std::cmp::Ordering::Equal);
                                if dir == SortDir::Desc { ord.reverse() } else { ord }
                            }
                            (Some(Value::String(s1)), Some(Value::String(s2))) => {
                                let ord = s1.cmp(s2);
                                if dir == SortDir::Desc { ord.reverse() } else { ord }
                            }
                            _ => std::cmp::Ordering::Equal,
                        }
                    });
                }
                rows
            };

            let on_header_click = move |col: String| {
                move |_| {
                    let current = sort_col.get();
                    if current == col {
                        sort_dir.set(if sort_dir.get() == SortDir::Asc { SortDir::Desc } else { SortDir::Asc });
                    } else {
                        sort_col.set(col.clone());
                        sort_dir.set(SortDir::Asc);
                    }
                }
            };

            let context_label = if !context.is_empty() {
                Some(context)
            } else {
                None
            };

            view! {
                <div class="table-view-wrapper">
                    {context_label.map(|label| {
                        view! {
                            <div class="table-context">"Showing: " {label}</div>
                        }
                    })}
                    <div style="overflow: auto;">
                        <table class="json-table">
                            <thead>
                                <tr>
                                    {columns.iter().map(|col| {
                                        let col1 = col.clone();
                                        let col2 = col.clone();
                                        let col3 = col.clone();
                                        view! {
                                            <th on:click=on_header_click(col1)>
                                                {col2}
                                                {move || {
                                                    if sort_col.get() == col3 {
                                                        if sort_dir.get() == SortDir::Asc { " ↑" } else { " ↓" }
                                                    } else { "" }
                                                }}
                                            </th>
                                        }
                                    }).collect_view()}
                                </tr>
                            </thead>
                            <tbody>
                                {move || {
                                    sorted_rows().iter().map(|row| {
                                        view! {
                                            <tr>
                                                {columns.iter().map(|col| {
                                                    let cell = row.get(col);
                                                    let (display, title) = match cell {
                                                        Some(Value::String(s)) => (s.clone(), s.clone()),
                                                        Some(Value::Number(n)) => (n.to_string(), n.to_string()),
                                                        Some(Value::Bool(b)) => (b.to_string(), b.to_string()),
                                                        Some(Value::Null) => ("null".to_string(), "null".to_string()),
                                                        Some(Value::Object(m)) => {
                                                            let keys = m.len();
                                                            let label = format!("[Object: {} {}]", keys, if keys == 1 { "key" } else { "keys" });
                                                            let detail = serde_json::to_string(m).unwrap_or_default();
                                                            (label.clone(), detail)
                                                        }
                                                        Some(Value::Array(a)) => {
                                                            let len = a.len();
                                                            let label = format!("[Array: {} {}]", len, if len == 1 { "item" } else { "items" });
                                                            let detail = serde_json::to_string(a).unwrap_or_default();
                                                            (label.clone(), detail)
                                                        }
                                                        None => ("".to_string(), "".to_string()),
                                                    };
                                                    view! {
                                                        <td title=title>{display}</td>
                                                    }
                                                }).collect_view()}
                                            </tr>
                                        }
                                    }).collect_view()
                                }}
                            </tbody>
                        </table>
                    </div>
                </div>
            }.into_any()
        }
        None => {
            view! {
                <div class="empty-state">
                    <div class="empty-state-icon">"📋"</div>
                    <div class="empty-state-text">"Table view requires an array of objects"</div>
                    <div class="empty-state-hint">"Paste JSON that is an array of objects, or an object containing an array of objects"</div>
                </div>
            }.into_any()
        }
    }
}

/// Find the best array for table rendering and return it with a context path.
/// Priority: root array > first object value that is an array.
fn find_table_array(value: &Value) -> (Option<&[Value]>, String) {
    match value {
        Value::Array(arr) => (Some(arr.as_slice()), String::new()),
        Value::Object(map) => {
            // Look for the first value that is an array
            for (key, val) in map {
                if let Value::Array(arr) = val {
                    let item_desc = if arr.len() == 1 { "1 item" } else { &format!("{} items", arr.len()) };
                    return (Some(arr.as_slice()), format!("{}.{}", key, item_desc));
                }
            }
            (None, String::new())
        }
        _ => (None, String::new()),
    }
}

fn extract_columns(arr: &[Value]) -> Vec<String> {
    let mut columns = Vec::new();
    for item in arr {
        if let Value::Object(map) = item {
            for key in map.keys() {
                if !columns.contains(key) {
                    columns.push(key.clone());
                }
            }
        }
    }
    columns
}
