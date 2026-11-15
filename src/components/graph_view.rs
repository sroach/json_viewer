use dagre::graph::{Graph, GraphOptions};
use dagre::{layout as dagre_layout, LayoutOptions as DagreLayoutOptions, NodeLabel as DagreNodeLabel, EdgeLabel as DagreEdgeLabel, GraphLabel as DagreGraphLabel, RankDir as DagreRankDir};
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

    // Collect nodes and edges, build graph with dagre
    let node_data = collect_nodes(&value);
    let edge_data = collect_edges(&value);
    let graph_data = build_graph(&node_data, &edge_data);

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
            graph_data.width,
            graph_data.height
        );
        zoom.set(f_zoom);
        pan_x.set(f_pan_x);
        pan_y.set(f_pan_y);
    };

    let reset_view = move |_| {
        let (f_zoom, f_pan_x, f_pan_y) = compute_fit(
            container_width.get(),
            container_height.get(),
            graph_data.width,
            graph_data.height
        );
        zoom.set(f_zoom);
        pan_x.set(f_pan_x);
        pan_y.set(f_pan_y);
    };

    // Mouse pan handlers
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

    // Memo for transform string
    let transform = Memo::new(move |_| {
        format!("translate({}, {}) scale({})", pan_x.get(), pan_y.get(), zoom.get())
    });

    // Measure container and set initial fit-to-view
    let container_ref = NodeRef::<leptos::html::Div>::new();
    
    // Download SVG handler
    let download_svg = move |_| {
        if let Some(container) = container_ref.get() {
            let svg_elem = container.query_selector("svg").ok().flatten()
                .and_then(|e| e.dyn_into::<web_sys::Element>().ok());
            if let Some(svg) = svg_elem {
                let svg_string = svg.outer_html();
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

    // Measure container once on mount — avoid repeated DOM reads
    Effect::new(move |_| {
        let cw_signal = container_width;
        let ch_signal = container_height;
        let z_signal = zoom;
        let px_signal = pan_x;
        let py_signal = pan_y;
        let cref = container_ref;
        let gd_width = graph_data.width;
        let gd_height = graph_data.height;
        
        let closure = Closure::once(move || {
            if let Some(div) = cref.get() {
                let cw = div.client_width() as f64;
                let ch = div.client_height() as f64;
                if cw > 0.0 && ch > 0.0 {
                    cw_signal.set(cw);
                    ch_signal.set(ch);
                    let (f_zoom, f_pan_x, f_pan_y) = compute_fit(cw, ch, gd_width, gd_height);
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
                50,
            );
        closure.forget();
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
            {
                let cards = graph_data.cards;
                let edges = graph_data.edges;
                let content_width = graph_data.width;
                let content_height = graph_data.height;

                view! {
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
                                    let d = if edge.points.is_empty() {
                                        String::new()
                                    } else {
                                        let mut path = format!("M {} {}", edge.points[0].0, edge.points[0].1);
                                        for point in edge.points.iter().skip(1) {
                                            path.push_str(&format!(" L {} {}", point.0, point.1));
                                        }
                                        path
                                    };
                                    let label_mid_x = edge.points.first().map(|p| p.0).unwrap_or(0.0);
                                    let label_mid_y = edge.points.first().map(|p| p.1).unwrap_or(0.0);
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
                                    let card_width = card.width;
                                    let card_height = card.height;
                                    let header_height = 24.0;
                                    let padding = 12.0;
                                    let field_height = 20.0;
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
                }.into_any()
            }
        </div>
    }.into_any()
}

/// Collected node data
struct NodeEntry {
    id: String,
    value: Value,
}

/// Collected edge data
struct EdgeEntry {
    from: String,
    to: String,
    label: String,
}

/// Graph data returned by the layout engine
#[derive(Clone)]
struct GraphData {
    cards: Vec<GraphCard>,
    edges: Vec<GraphEdge>,
    width: f64,
    height: f64,
}

fn count_nodes(value: &Value) -> usize {
    match value {
        Value::Object(map) => 1 + map.values().map(count_nodes).sum::<usize>(),
        Value::Array(arr) => 1 + arr.iter().map(count_nodes).sum::<usize>(),
        _ => 0,
    }
}

/// Collect all nodes from JSON
fn collect_nodes(value: &Value) -> Vec<NodeEntry> {
    let mut nodes = Vec::new();
    fn collect(v: &Value, node_id: &str, nodes: &mut Vec<NodeEntry>) {
        nodes.push(NodeEntry { id: node_id.to_string(), value: v.clone() });
        match v {
            Value::Object(map) => {
                for (k, val) in map {
                    if matches!(val, Value::Object(_) | Value::Array(_)) {
                        let child_id = format!("{}~{}", node_id, k);
                        collect(val, &child_id, nodes);
                    }
                }
            }
            Value::Array(arr) => {
                for (i, val) in arr.iter().enumerate() {
                    if matches!(val, Value::Object(_) | Value::Array(_)) {
                        let child_id = format!("{}~{}", node_id, i);
                        collect(val, &child_id, nodes);
                    }
                }
            }
            _ => {}
        }
    }
    collect(value, "root", &mut nodes);
    nodes
}

/// Collect all edges from JSON
fn collect_edges(value: &Value) -> Vec<EdgeEntry> {
    let mut edges = Vec::new();
    fn collect(v: &Value, node_id: &str, edges: &mut Vec<EdgeEntry>) {
        match v {
            Value::Object(map) => {
                for (k, val) in map {
                    if matches!(val, Value::Object(_) | Value::Array(_)) {
                        let child_id = format!("{}~{}", node_id, k);
                        edges.push(EdgeEntry {
                            from: node_id.to_string(),
                            to: child_id.clone(),
                            label: k.clone(),
                        });
                        collect(val, &child_id, edges);
                    }
                }
            }
            Value::Array(arr) => {
                for (i, val) in arr.iter().enumerate() {
                    if matches!(val, Value::Object(_) | Value::Array(_)) {
                        let child_id = format!("{}~{}", node_id, i);
                        edges.push(EdgeEntry {
                            from: node_id.to_string(),
                            to: child_id.clone(),
                            label: i.to_string(),
                        });
                        collect(val, &child_id, edges);
                    }
                }
            }
            _ => {}
        }
    }
    collect(value, "root", &mut edges);
    edges
}

/// A card node in the graph, showing title and list of fields
#[derive(Clone)]
struct GraphCard {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    title: String,
    fields: Vec<(String, String, String)>, // (key, value_text, value_color)
}

#[derive(Clone)]
struct GraphEdge {
    points: Vec<(f64, f64)>, // waypoints from layout engine
    label: String,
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

/// Compute the card height for a given JSON value
fn card_height(v: &Value) -> f64 {
    let field_count = match v {
        Value::Object(map) => map.len(),
        Value::Array(arr) => {
            if arr.is_empty() { 1 } else { arr.len() }
        }
        _ => 1,
    };
    let fields = if field_count == 0 { 1 } else { field_count };
    24.0 + 24.0 + fields as f64 * 20.0 + 8.0
}

/// Build card fields and title from a JSON value
fn build_card_fields_and_title(id: &str, val: &Value) -> (String, Vec<(String, String, String)>) {
    let mut fields = Vec::new();
    let title = match val {
        Value::Object(map) => {
            for (k, v) in map {
                let (val_text, val_color) = value_display(v);
                fields.push((k.clone(), val_text, val_color));
            }
            let key = id.trim_start_matches("root~").split('~').next().unwrap_or("root");
            format!("{}: {{{} keys}}", key, map.len())
        }
        Value::Array(arr) => {
            if arr.is_empty() {
                fields.push(("empty".to_string(), "[]".to_string(), "#9ca3af".to_string()));
            }
            let key = id.trim_start_matches("root~").split('~').last().unwrap_or("root");
            format!("{}: [{} items]", key, arr.len())
        }
        Value::String(s) => {
            let truncated: String = s.chars().take(20).collect();
            fields.push((id.to_string(), format!("\"{}\"", truncated), "#ec4899".to_string()));
            id.to_string()
        }
        Value::Number(n) => {
            fields.push((id.to_string(), n.to_string(), "#ec4899".to_string()));
            id.to_string()
        }
        Value::Bool(b) => {
            fields.push((id.to_string(), b.to_string(), "#8b5cf6".to_string()));
            id.to_string()
        }
        Value::Null => {
            fields.push((id.to_string(), "null".to_string(), "#9ca3af".to_string()));
            id.to_string()
        }
    };
    (title, fields)
}

/// Compute bounding box and shift cards/edges to positive coordinates
fn normalize_layout(cards: &mut Vec<GraphCard>, edges: &mut Vec<GraphEdge>) -> (f64, f64) {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    for card in cards.iter() {
        min_x = min_x.min(card.x);
        min_y = min_y.min(card.y);
        max_x = max_x.max(card.x + card.width);
        max_y = max_y.max(card.y + card.height);
    }

    let padding = 30.0;
    let width = (max_x - min_x + padding * 2.0).max(400.0);
    let height = (max_y - min_y + padding * 2.0).max(300.0);

    let offset_x = -min_x + padding;
    let offset_y = -min_y + padding;
    for card in cards.iter_mut() {
        card.x += offset_x;
        card.y += offset_y;
    }
    for edge in edges {
        for (px, py) in &mut edge.points {
            *px += offset_x;
            *py += offset_y;
        }
    }

    (width, height)
}

/// Build graph using dagre layout engine
fn build_graph(node_data: &[NodeEntry], edge_data: &[EdgeEntry]) -> GraphData {
    const CARD_WIDTH: f64 = 180.0;

    let mut g = Graph::with_options(GraphOptions {
        directed: true,
        multigraph: false,
        compound: false,
    });

    g.set_graph_label(DagreGraphLabel {
        rankdir: DagreRankDir::LR,
        nodesep: 10.0,
        ranksep: 50.0,
        edgesep: 10.0,
        marginx: 30.0,
        marginy: 30.0,
        ..Default::default()
    });

    for entry in node_data {
        let h = card_height(&entry.value);
        let mut label = DagreNodeLabel::default();
        label.width = CARD_WIDTH;
        label.height = h;
        g.set_node(entry.id.clone(), Some(label));
    }

    for edge in edge_data {
        g.set_edge(edge.from.clone(), edge.to.clone(), Some(DagreEdgeLabel::default()), None);
    }

    let opts = DagreLayoutOptions {
        rankdir: DagreRankDir::LR,
        ..Default::default()
    };
    dagre_layout(&mut g, Some(opts));

    let mut cards = Vec::new();
    for entry in node_data {
        if let Some(node) = g.node(entry.id.as_str()) {
            let x = node.x.unwrap_or(0.0) - CARD_WIDTH / 2.0;
            let y = node.y.unwrap_or(0.0) - node.height / 2.0;
            let (title, fields) = build_card_fields_and_title(&entry.id, &entry.value);
            cards.push(GraphCard {
                x,
                y,
                width: CARD_WIDTH,
                height: node.height,
                title,
                fields,
            });
        }
    }

    let mut edges = Vec::new();
    for edge in edge_data {
        if let Some(dagre_edge) = g.edge(edge.from.as_str(), edge.to.as_str(), None) {
            let points = dagre_edge
                .points
                .iter()
                .map(|p| (p.x, p.y))
                .collect();
            edges.push(GraphEdge { points, label: edge.label.clone() });
        }
    }

    let (width, height) = normalize_layout(&mut cards, &mut edges);
    GraphData { cards, edges, width, height }
}

