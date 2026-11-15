use leptos::prelude::*;
use serde_json::Value;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{HtmlElement, MouseEvent, WheelEvent};

#[component]
pub fn GraphView(value: Value) -> AnyView {
    let node_count = count_nodes(&value);
    
    if node_count > 100 {
        return view! {
            <div class="empty-state">
                <div class="empty-state-icon">"📊"</div>
                <div class="empty-state-text">"JSON too large for graph view"</div>
                <div class="empty-state-hint">
                    {format!("Graph view is limited to 100 nodes. Your JSON has {} nodes.", node_count)}
                </div>
            </div>
        }.into_any();
    }

    let (cards, edges, content_width, content_height) = build_graph(&value);

    // Container dimensions - measure dynamically
    let container_width = RwSignal::new(800.0);
    let container_height = RwSignal::new(600.0);

    // Zoom state
    let zoom = RwSignal::new(1.0);
    let pan_x = RwSignal::new(0.0);
    let pan_y = RwSignal::new(0.0);
    let is_panning = RwSignal::new(false);
    let pan_start = RwSignal::new((0.0, 0.0));

    // Compute fit-to-view values
    // Returns (zoom, pan_x, pan_y) where pan values are in screen space
    // The transform uses: translate(pan) scale(zoom) so pan is in screen pixels
    fn compute_fit(cw: f64, ch: f64, content_w: f64, content_h: f64) -> (f64, f64, f64) {
        let zoom = (cw / content_w).min(ch / content_h).min(1.0).max(0.05);
        let scaled_w = content_w * zoom;
        let scaled_h = content_h * zoom;
        let pan_x = (cw - scaled_w) / 2.0;
        let pan_y = (ch - scaled_h) / 2.0;
        (zoom, pan_x, pan_y)
    }

    let zoom_in = move |_| {
        let new_zoom: f64 = (zoom.get() * 1.25_f64).min(5.0_f64);
        zoom.set(new_zoom);
    };

    let zoom_out = move |_| {
        let new_zoom: f64 = (zoom.get() / 1.25_f64).max(0.05_f64);
        zoom.set(new_zoom);
    };

    let fit_to_view = move |_| {
        let (f_zoom, f_pan_x, f_pan_y) = compute_fit(
            container_width.get(),
            container_height.get(),
            content_width,
            content_height
        );
        zoom.set(f_zoom);
        pan_x.set(f_pan_x);
        pan_y.set(f_pan_y);
    };

    let reset_view = move |_| {
        let (f_zoom, f_pan_x, f_pan_y) = compute_fit(
            container_width.get(),
            container_height.get(),
            content_width,
            content_height
        );
        zoom.set(f_zoom);
        pan_x.set(f_pan_x);
        pan_y.set(f_pan_y);
    };

    // Mouse pan handlers - pan in content coordinates (account for zoom)
    let on_mousedown = move |ev: MouseEvent| {
        if ev.button() == 0 {
            is_panning.set(true);
            pan_start.set((ev.client_x() as f64, ev.client_y() as f64));
        }
    };

    let on_mousemove = move |ev: MouseEvent| {
        if is_panning.get() {
            let (sx, sy) = pan_start.get();
            let dx = ev.client_x() as f64 - sx;
            let dy = ev.client_y() as f64 - sy;
            pan_x.set(pan_x.get() + dx);
            pan_y.set(pan_y.get() + dy);
            pan_start.set((ev.client_x() as f64, ev.client_y() as f64));
        }
    };

    let on_mouseup = move |_| {
        is_panning.set(false);
    };

    let on_wheel = move |ev: WheelEvent| {
        ev.prevent_default();
        let factor = if ev.delta_y() < 0.0 { 1.1 } else { 1.0 / 1.1 };
        let new_zoom: f64 = (zoom.get() * factor).min(5.0).max(0.05);
        zoom.set(new_zoom);
    };

    // Memo for transform string - translate first, then scale
    // translate is in screen pixels, scale zooms from the origin
    let transform = Memo::new(move |_| {
        format!("translate({}, {}) scale({})", pan_x.get(), pan_y.get(), zoom.get())
    });

    // Measure container and set initial fit-to-view
    let container_ref = NodeRef::<leptos::html::Div>::new();
    
    // Download SVG handler - find SVG inside container
    let download_svg = move |_| {
        if let Some(container) = container_ref.get() {
            let svg_elem = container.query_selector("svg").ok().flatten()
                .and_then(|e| e.dyn_into::<web_sys::Element>().ok());
            if let Some(svg) = svg_elem {
                let svg_string = svg.outer_html();
                // Prepend XML declaration for valid standalone SVG
                let svg_with_xml_decl = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}", svg_string);
                let window = web_sys::window().unwrap();
                let doc = window.document().unwrap();
                let blob_parts: js_sys::Array = js_sys::Array::of1(&JsValue::from_str(&svg_with_xml_decl));
                let blob = web_sys::Blob::new_with_str_sequence(&blob_parts).unwrap();
                let url = web_sys::Url::create_object_url_with_blob(&blob).unwrap();
                let url_str = url.to_string();
                let a: HtmlElement = doc.create_element("a").unwrap().dyn_into().unwrap();
                let _ = a.set_attribute("href", &url_str);
                let _ = a.set_attribute("download", "graph.svg");
                let _ = a.set_attribute("style", "display:none");
                if let Some(body) = doc.body() {
                    let _ = body.append_child(&a);
                    a.click();
                    let _ = body.remove_child(&a);
                }
                web_sys::Url::revoke_object_url(&url).unwrap();
            }
        }
    };

    Effect::new(move |_| {
        if let Some(div) = container_ref.get() {
            let cw = div.client_width() as f64;
            let ch = div.client_height() as f64;
            if cw > 0.0 && ch > 0.0 {
                container_width.set(cw);
                container_height.set(ch);
                let (f_zoom, f_pan_x, f_pan_y) = compute_fit(cw, ch, content_width, content_height);
                zoom.set(f_zoom);
                pan_x.set(f_pan_x);
                pan_y.set(f_pan_y);
            }
        }
    });

    // Retry measurement after a short delay for cases where the container isn't ready immediately
    Effect::new(move |_| {
        let cw_signal = container_width;
        let ch_signal = container_height;
        let z_signal = zoom;
        let px_signal = pan_x;
        let py_signal = pan_y;
        let cref = container_ref;
        let c_w = content_width;
        let c_h = content_height;
        
        let closure = Closure::once(move || {
            if let Some(div) = cref.get() {
                let cw = div.client_width() as f64;
                let ch = div.client_height() as f64;
                if cw > 0.0 && ch > 0.0 {
                    cw_signal.set(cw);
                    ch_signal.set(ch);
                    let (f_zoom, f_pan_x, f_pan_y) = compute_fit(cw, ch, c_w, c_h);
                    z_signal.set(f_zoom);
                    px_signal.set(f_pan_x);
                    py_signal.set(f_pan_y);
                }
            }
        });
        
        let _ = web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(
                closure.as_ref().unchecked_ref(),
                100,
            );
        closure.forget(); // Keep the closure alive for the setTimeout callback
    });

    view! {
        <div class="graph-container graph-container-light" node_ref=container_ref>
            <div class="graph-controls">
                <button class="graph-control-btn" on:click=zoom_in title="Zoom In">"+"</button>
                <button class="graph-control-btn" on:click=zoom_out title="Zoom Out">"−"</button>
                <button class="graph-control-btn" on:click=fit_to_view title="Fit to View">"⊡"</button>
                <button class="graph-control-btn" on:click=reset_view title="Reset View">"↺"</button>
                <button class="graph-control-btn" on:click=download_svg title="Download SVG">"⬇"</button>
                <span class="graph-zoom-level">
                    {move || format!("{}%", (zoom.get() * 100.0) as i32)}
                </span>
            </div>
            <svg 
                xmlns="http://www.w3.org/2000/svg"
                style="width: 100%; height: 100%;"
                on:mousedown=on_mousedown
                on:mousemove=on_mousemove
                on:mouseup=on_mouseup
                on:mouseleave=on_mouseup
                on:wheel=on_wheel
            >
                <defs>
                    <pattern id="graph-grid" width="20" height="20" patternUnits="userSpaceOnUse">
                        <path d="M 20 0 L 0 0 0 20" fill="none" stroke="#e5e7eb" stroke-width="0.5"/>
                    </pattern>
                </defs>
                <rect width={content_width as i64} height={content_height as i64} fill="url(#graph-grid)"/>
                <g>
                    <g transform=move || transform.get()>
                        {edges.iter().map(|edge| {
                            let d = format!("M {} {} C {} {}, {} {}, {} {}", 
                                edge.x1, edge.y1,
                                (edge.x1 + edge.x2) / 2.0, edge.y1,
                                (edge.x1 + edge.x2) / 2.0, edge.y2,
                                edge.x2, edge.y2);
                            let label_mid_x = (edge.x1 + edge.x2) / 2.0;
                            let label_mid_y = (edge.y1 + edge.y2) / 2.0;
                            view! {
                                <path
                                    class="graph-edge-light"
                                    d=d
                                />
                                <text
                                    class="graph-edge-label-light"
                                    x=label_mid_x
                                    y=label_mid_y - 6.0
                                    text_anchor="middle"
                                >
                                    {edge.label.clone()}
                                </text>
                            }
                        }).collect_view()}
                        {cards.iter().map(|card| {
                            let card_width = 180.0;
                            let field_height = 20.0;
                            let header_height = 24.0;
                            let padding = 12.0;
                            let card_height = header_height + padding * 2.0 + card.fields.len() as f64 * field_height + 8.0;
                            let rx = 6.0;
                            
                            view! {
                                <g transform=format!("translate({}, {})", card.x, card.y)>
                                    <rect
                                        x=0
                                        y=0
                                        width=card_width
                                        height=card_height
                                        rx=rx
                                        fill="#ffffff"
                                        stroke="#d1d5db"
                                        stroke_width="1"
                                    />
                                    <rect
                                        x=0
                                        y=0
                                        width=card_width
                                        height=header_height
                                        fill="none"
                                    />
                                    <line
                                        x1=0
                                        y1=header_height
                                        x2=card_width
                                        y2=header_height
                                        stroke="#e5e7eb"
                                        stroke_width="1"
                                    />
                                    <text
                                        x=padding
                                        y=header_height - 6.0
                                        fill="#7c3aed"
                                        style="font-family: monospace; font-size: 12px; font-weight: 600;"
                                    >
                                        {card.title.clone()}
                                    </text>
                                    {card.fields.iter().enumerate().map(|(i, (key, val_text, val_color))| {
                                        let text_y = header_height + padding + i as f64 * field_height + 14.0;
                                        view! {
                                            <text
                                                x=padding
                                                y=text_y
                                                style="font-family: monospace; font-size: 11px;"
                                            >
                                                <tspan fill="#7c3aed" style="font-weight: 500;">{key.clone()}</tspan>
                                                <tspan fill=val_color.clone() dx="4">{val_text.clone()}</tspan>
                                            </text>
                                        }
                                    }).collect_view()}
                                </g>
                            }
                        }).collect_view()}
                    </g>
                </g>
            </svg>
        </div>
    }.into_any()
}

fn count_nodes(value: &Value) -> usize {
    match value {
        Value::Object(map) => 1 + map.values().map(count_nodes).sum::<usize>(),
        Value::Array(arr) => 1 + arr.iter().map(count_nodes).sum::<usize>(),
        _ => 0,
    }
}

/// A card node in the graph, showing title and list of fields
struct GraphCard {
    x: f64,
    y: f64,
    title: String,
    fields: Vec<(String, String, String)>, // (key, value_text, value_color)
}

struct GraphEdge {
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    label: String,
}

struct BoundingBox {
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
}

impl BoundingBox {
    fn new() -> Self {
        Self {
            min_x: f64::INFINITY,
            min_y: f64::INFINITY,
            max_x: f64::NEG_INFINITY,
            max_y: f64::NEG_INFINITY,
        }
    }

    fn expand(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.min_x = self.min_x.min(x);
        self.min_y = self.min_y.min(y);
        self.max_x = self.max_x.max(x + w);
        self.max_y = self.max_y.max(y + h);
    }
}

/// Convert a primitive value to display text and color
fn value_display(v: &Value) -> (String, String) {
    match v {
        Value::String(s) => {
            let truncated: String = s.chars().take(20).collect();
            (format!("\"{}\"", truncated), "#ec4899".to_string())
        }
        Value::Number(n) => (n.to_string(), "#ec4899".to_string()),
        Value::Bool(b) => (b.to_string(), "#8b5cf6".to_string()),
        Value::Null => ("null".to_string(), "#9ca3af".to_string()),
        Value::Object(map) => (format!("{{{} keys}}", map.len()), "#7c3aed".to_string()),
        Value::Array(arr) => (format!("{{{} items}}", arr.len()), "#7c3aed".to_string()),
    }
}

/// Horizontal left-to-right tree layout
fn build_graph(value: &Value) -> (Vec<GraphCard>, Vec<GraphEdge>, f64, f64) {
    let mut cards = Vec::new();
    let mut edges = Vec::new();

    const CARD_WIDTH: f64 = 180.0;
    const H_GAP: f64 = 50.0; // horizontal gap between parent and children columns
    const V_GAP: f64 = 10.0; // vertical gap between sibling cards
    const PADDING: f64 = 30.0;

    // Compute card height based on field count
    fn card_height(v: &Value) -> f64 {
        let field_count = match v {
            Value::Object(map) => {
                // Count primitive fields + nested summaries
                map.len()
            }
            Value::Array(arr) => {
                if arr.is_empty() { 1 } else { arr.len() }
            }
            _ => 1,
        };
        let fields = if field_count == 0 { 1 } else { field_count };
        24.0 + 24.0 + fields as f64 * 20.0 + 8.0 // header + padding + fields + bottom
    }

    // First pass: compute subtree height (vertical space needed)
    // Only count nested objects/arrays since those are the only ones that branch to child cards
    fn subtree_height(v: &Value) -> f64 {
        match v {
            Value::Object(map) => {
                if map.is_empty() {
                    return card_height(v);
                }
                let nested: Vec<&Value> = map.values()
                    .filter(|val| matches!(val, Value::Object(_) | Value::Array(_)))
                    .collect();
                if nested.is_empty() {
                    return card_height(v);
                }
                let children_h: f64 = nested.iter()
                    .map(|child| subtree_height(child) + V_GAP)
                    .sum::<f64>() - V_GAP;
                children_h.max(card_height(v))
            }
            Value::Array(arr) => {
                if arr.is_empty() {
                    return card_height(v);
                }
                let children_h: f64 = arr.iter()
                    .map(|child| subtree_height(child) + V_GAP)
                    .sum::<f64>() - V_GAP;
                children_h.max(card_height(v))
            }
            _ => card_height(v),
        }
    }

    // Second pass: position cards (horizontal layout, left-to-right)
    fn traverse(
        v: &Value,
        key: &str,
        x: f64,
        y: f64,
        cards: &mut Vec<GraphCard>,
        edges: &mut Vec<GraphEdge>,
        bounds: &mut BoundingBox,
    ) {
        // Build fields list for this card
        let mut fields = Vec::new();
        let title = match v {
            Value::Object(map) => {
                for (k, val) in map {
                    let (val_text, val_color) = value_display(val);
                    fields.push((k.clone(), val_text, val_color));
                }
                format!("{}: {{{} keys}}", key, map.len())
            }
            Value::Array(arr) => {
                if arr.is_empty() {
                    fields.push(("empty".to_string(), "[]".to_string(), "#9ca3af".to_string()));
                }
                format!("{}: [{} items]", key, arr.len())
            }
            Value::String(s) => {
                let truncated: String = s.chars().take(20).collect();
                fields.push((key.to_string(), format!("\"{}\"", truncated), "#ec4899".to_string()));
                key.to_string()
            }
            Value::Number(n) => {
                fields.push((key.to_string(), n.to_string(), "#ec4899".to_string()));
                key.to_string()
            }
            Value::Bool(b) => {
                fields.push((key.to_string(), b.to_string(), "#8b5cf6".to_string()));
                key.to_string()
            }
            Value::Null => {
                fields.push((key.to_string(), "null".to_string(), "#9ca3af".to_string()));
                key.to_string()
            }
        };

        let ch = card_height(v);
        cards.push(GraphCard { x, y, title, fields });
        bounds.expand(x, y, CARD_WIDTH, ch);

        let child_x = x + CARD_WIDTH + H_GAP;

        match v {
            Value::Object(map) => {
                // Only branch to nested objects/arrays
                let nested: Vec<(&String, &Value)> = map.iter()
                    .filter(|(_, val)| matches!(val, Value::Object(_) | Value::Array(_)))
                    .collect();
                
                if nested.is_empty() {
                    return;
                }

                let total_h: f64 = nested.iter()
                    .map(|(_, v)| subtree_height(v) + V_GAP)
                    .sum::<f64>() - V_GAP;
                let start_y = y + ch / 2.0 - total_h / 2.0;
                let mut cy = start_y;

                for (k, val) in nested {
                    let edge_y1 = y + ch / 2.0;
                    let edge_y2 = cy + card_height(val) / 2.0;
                    edges.push(GraphEdge {
                        x1: x + CARD_WIDTH,
                        y1: edge_y1,
                        x2: child_x,
                        y2: edge_y2,
                        label: k.clone(),
                    });
                    traverse(val, k.as_str(), child_x, cy, cards, edges, bounds);
                    cy += subtree_height(val) + V_GAP;
                }
            }
            Value::Array(arr) => {
                if arr.is_empty() {
                    return;
                }

                let total_h: f64 = arr.iter()
                    .map(|v| subtree_height(v) + V_GAP)
                    .sum::<f64>() - V_GAP;
                let start_y = y + ch / 2.0 - total_h / 2.0;
                let mut cy = start_y;

                for (i, val) in arr.iter().enumerate() {
                    let edge_y1 = y + ch / 2.0;
                    let edge_y2 = cy + card_height(val) / 2.0;
                    edges.push(GraphEdge {
                        x1: x + CARD_WIDTH,
                        y1: edge_y1,
                        x2: child_x,
                        y2: edge_y2,
                        label: i.to_string(),
                    });
                    traverse(val, &i.to_string(), child_x, cy, cards, edges, bounds);
                    cy += subtree_height(val) + V_GAP;
                }
            }
            _ => {}
        }
    }

    let mut bounds = BoundingBox::new();
    traverse(value, "root", PADDING, PADDING, &mut cards, &mut edges, &mut bounds);

    // Compute total dimensions from actual bounding box
    let width = bounds.max_x - bounds.min_x + PADDING * 2.0;
    let height = bounds.max_y - bounds.min_y + PADDING * 2.0;

    // Shift all cards so the bounding box starts at PADDING
    let offset_x = -bounds.min_x + PADDING;
    let offset_y = -bounds.min_y + PADDING;
    for card in &mut cards {
        card.x += offset_x;
        card.y += offset_y;
    }
    for edge in &mut edges {
        edge.x1 += offset_x;
        edge.y1 += offset_y;
        edge.x2 += offset_x;
        edge.y2 += offset_y;
    }

    (cards, edges, width.max(400.0), height.max(300.0))
}

