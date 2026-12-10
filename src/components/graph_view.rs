use dagre::graph::{Graph, GraphOptions};
use dagre::{layout as dagre_layout, LayoutOptions as DagreLayoutOptions, NodeLabel as DagreNodeLabel, EdgeLabel as DagreEdgeLabel, GraphLabel as DagreGraphLabel, RankDir as DagreRankDir};
use crate::components::diagram_viewport::DiagramViewport;
use leptos::prelude::*;
use serde_json::Value;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::HtmlElement;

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

    // Shared zoom/pan/fit viewport — pointer-anchored wheel zoom, eased
    // tweens, pointer-capture panning, and a ResizeObserver-driven initial
    // fit (same machinery for both diagram views)
    let viewport = DiagramViewport::new();
    let container_ref = viewport.container_ref();
    let zoom = viewport.zoom;
    let transform = viewport.transform_svg();

    let vp_for_zoom_in = viewport.clone();
    let zoom_in = move |_| vp_for_zoom_in.zoom_in();

    let vp_for_zoom_out = viewport.clone();
    let zoom_out = move |_| vp_for_zoom_out.zoom_out();

    let vp_for_fit = viewport.clone();
    let fit_to_view = move |_| vp_for_fit.fit_to_view(graph_data.width, graph_data.height);

    let on_mousedown = viewport.on_pointerdown();
    let on_mousemove = viewport.on_pointermove();
    let on_mouseup = viewport.on_pointerup();
    let on_wheel = viewport.on_wheel();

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

    // Measure the container with a ResizeObserver and animate the initial fit
    viewport.fit_on_mount(graph_data.width, graph_data.height);

    view! {
        <div class="graph-container" node_ref=container_ref>
            <div class="diagram-controls">
                <button class="diagram-control-btn" on:click=zoom_in title="Zoom In" aria_label="Zoom in">"+"</button>
                <button class="diagram-control-btn" on:click=zoom_out title="Zoom Out" aria_label="Zoom out">"−"</button>
                <button class="diagram-control-btn" on:click=fit_to_view title="Fit to View" aria_label="Fit to view">"⊡"</button>
                <button class="diagram-control-btn" on:click=download_svg title="Download SVG" aria_label="Download SVG">"⬇"</button>
                <span class="diagram-zoom-level">
                    {move || format!("{}%", (zoom.get() * 100.0) as i32)}
                </span>
            </div>
            {
                let cards = graph_data.cards;
                let edges = graph_data.edges;

                view! {
                    <svg
                        xmlns="http://www.w3.org/2000/svg"
                        role="img"
                        style="width: 100%; height: 100%;"
                        on:pointerdown=on_mousedown
                        on:pointermove=on_mousemove
                        on:pointerup=on_mouseup
                        on:pointerleave=on_mouseup
                        on:wheel=on_wheel
                    >
                        <title>{"JSON structure graph"}</title>
                        <defs>
                            <marker id="graph-arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto">
                                <path class="graph-edge-arrow" d="M 0 1 L 9 5 L 0 9 z"/>
                            </marker>
                            // Presentation rules embedded in the SVG so the
                            // downloaded file keeps its colors; var() fallbacks
                            // apply when the SVG is viewed standalone.
                            <style>
                                {".graph-edge{stroke:var(--graph-edge,#636366);stroke-width:1.5;fill:none;stroke-linejoin:round;stroke-linecap:round;}.graph-edge-arrow{fill:var(--graph-edge,#636366);}.graph-edge-label{font-family:var(--font-mono,monospace);font-size:11px;font-weight:500;fill:var(--graph-edge-label,#98989D);paint-order:stroke;stroke:var(--graph-canvas-bg,#1C1C1E);stroke-width:3px;stroke-linejoin:round;}.graph-card-rect{fill:var(--graph-card-fill,#2C2C2E);stroke:var(--graph-card-hairline,rgba(84,84,88,0.65));stroke-width:0.5;}.graph-card-header{fill:var(--graph-card-header-bg,#3A3A3C);}.graph-card-separator{stroke:var(--graph-card-hairline,rgba(84,84,88,0.65));stroke-width:0.5;}.graph-card-title{font-family:var(--font-mono,monospace);font-size:12px;font-weight:600;fill:var(--graph-title,#BF5AF2);}.graph-field-text{font-family:var(--font-mono,monospace);font-size:11px;}.graph-field-key{fill:var(--graph-key,#BF5AF2);font-weight:500;}.graph-val-string{fill:var(--graph-string,#FF453A);}.graph-val-number{fill:var(--graph-number,#0A84FF);}.graph-val-boolean{fill:var(--graph-boolean,#BF5AF2);}.graph-val-null{fill:var(--graph-null,#8E8E93);}.graph-val-container{fill:var(--graph-key,#BF5AF2);}"}
                                {crate::components::diagram_viewport::SVG_LIGHT_THEME}
                            </style>
                        </defs>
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
                                    let (label_mid_x, label_mid_y) = polyline_midpoint(&edge.points);
                                    view! {
                                        <path
                                            class="graph-edge"
                                            d=d
                                            marker_end="url(#graph-arrow)"
                                        />
                                        <text
                                            class="graph-edge-label"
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
                                    let rx = 10.0;
                                    // Header band with rounded top corners only
                                    let header_path = format!(
                                        "M 0 {r} Q 0 0 {r} 0 L {w1} 0 Q {w} 0 {w} {r} L {w} {h} L 0 {h} Z",
                                        r = rx,
                                        w1 = card_width - rx,
                                        w = card_width,
                                        h = header_height
                                    );

                                    view! {
                                        <g class="graph-node" transform=format!("translate({}, {})", card.x, card.y)>
                                            <rect
                                                class="graph-card-rect"
                                                x=0
                                                y=0
                                                width=card_width
                                                height=card_height
                                                rx=rx
                                            />
                                            <path
                                                class="graph-card-header"
                                                d=header_path
                                            />
                                            <line
                                                class="graph-card-separator"
                                                x1=0
                                                y1=header_height
                                                x2=card_width
                                                y2=header_height
                                            />
                                            <text
                                                class="graph-card-title"
                                                x=padding
                                                y=header_height - 6.0
                                            >
                                                {card.title.clone()}
                                            </text>
                                            {card.fields.iter().enumerate().map(|(i, field)| {
                                                let text_y = header_height + padding + i as f64 * field_height + 14.0;
                                                let truncated = field.display != field.full;
                                                let tooltip = format!("{} {}", field.key, field.full);
                                                let value_class = field.value_class;
                                                view! {
                                                    <text
                                                        class="graph-field-text"
                                                        x=padding
                                                        y=text_y
                                                    >
                                                        {truncated.then(|| view! { <title>{tooltip}</title> })}
                                                        <tspan class="graph-field-key">{field.key.clone()}</tspan>
                                                        <tspan class=value_class dx="4">{field.display.clone()}</tspan>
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

/// A single field row inside a card
#[derive(Clone)]
struct GraphField {
    key: String,
    display: String, // may be ellipsized when it exceeds the card width
    full: String,    // complete value, shown in a tooltip when truncated
    value_class: &'static str, // CSS class driving the value color (themed via CSS variables)
}

/// A card node in the graph, showing title and list of fields
#[derive(Clone)]
struct GraphCard {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    title: String,
    fields: Vec<GraphField>,
}

#[derive(Clone)]
struct GraphEdge {
    points: Vec<(f64, f64)>, // waypoints from layout engine
    label: String,
}

/// Convert a primitive value to display text and its CSS color class
fn value_display(v: &Value) -> (String, &'static str) {
    match v {
        Value::String(s) => (format!("\"{}\"", s), "graph-val-string"),
        Value::Number(n) => (n.to_string(), "graph-val-number"),
        Value::Bool(b) => (b.to_string(), "graph-val-boolean"),
        Value::Null => ("null".to_string(), "graph-val-null"),
        Value::Object(map) => (format!("{{{} keys}}", map.len()), "graph-val-container"),
        Value::Array(arr) => (format!("{{{} items}}", arr.len()), "graph-val-container"),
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

/// Build card fields (as full text) and title from a JSON value
fn build_card_fields_and_title(id: &str, val: &Value) -> (String, Vec<(String, String, &'static str)>) {
    let mut fields = Vec::new();
    let title = match val {
        Value::Object(map) => {
            for (k, v) in map {
                let (val_text, val_class) = value_display(v);
                fields.push((k.clone(), val_text, val_class));
            }
            let key = id.trim_start_matches("root~").split('~').next().unwrap_or("root");
            format!("{}: {{{} keys}}", key, map.len())
        }
        Value::Array(arr) => {
            if arr.is_empty() {
                fields.push(("empty".to_string(), "[]".to_string(), "graph-val-null"));
            }
            let key = id.trim_start_matches("root~").split('~').last().unwrap_or("root");
            format!("{}: [{} items]", key, arr.len())
        }
        Value::String(s) => {
            fields.push((id.to_string(), format!("\"{}\"", s), "graph-val-string"));
            id.to_string()
        }
        Value::Number(n) => {
            fields.push((id.to_string(), n.to_string(), "graph-val-number"));
            id.to_string()
        }
        Value::Bool(b) => {
            fields.push((id.to_string(), b.to_string(), "graph-val-boolean"));
            id.to_string()
        }
        Value::Null => {
            fields.push((id.to_string(), "null".to_string(), "graph-val-null"));
            id.to_string()
        }
    };
    (title, fields)
}

// Card sizing constants (monospace fonts: header 12px, fields 11px)
const CARD_MIN_WIDTH: f64 = 180.0;
const CARD_MAX_WIDTH: f64 = 560.0;
const CARD_PADDING: f64 = 12.0;
const HEADER_FONT_SIZE: f64 = 12.0;
const FIELD_FONT_SIZE: f64 = 11.0;
const KEY_VALUE_GAP: f64 = 4.0; // dx between key and value tspans

/// Estimated width of text rendered in a monospace font
fn est_text_width(text: &str, font_size: f64) -> f64 {
    text.chars().count() as f64 * font_size * 0.6
}

/// Ellipsize text so it fits within max_width; returns the display form
fn fit_text(text: &str, max_width: f64, font_size: f64) -> String {
    if est_text_width(text, font_size) <= max_width {
        return text.to_string();
    }
    let char_w = font_size * 0.6;
    let avail = ((max_width / char_w).floor() as usize).saturating_sub(1);
    let mut s: String = text.chars().take(avail).collect();
    s.push('\u{2026}');
    s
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
    // First pass: compute title, fields and per-node width from content
    let prepared: Vec<(String, f64, f64, String, Vec<(String, String, &'static str)>)> = node_data
        .iter()
        .map(|entry| {
            let h = card_height(&entry.value);
            let (title, fields) = build_card_fields_and_title(&entry.id, &entry.value);
            let mut needed = est_text_width(&title, HEADER_FONT_SIZE) + CARD_PADDING * 2.0;
            for (key, val_text, _) in &fields {
                let row_w = est_text_width(key, FIELD_FONT_SIZE)
                    + KEY_VALUE_GAP
                    + est_text_width(val_text, FIELD_FONT_SIZE)
                    + CARD_PADDING * 2.0;
                needed = needed.max(row_w);
            }
            let width = needed.clamp(CARD_MIN_WIDTH, CARD_MAX_WIDTH);
            (entry.id.clone(), h, width, title, fields)
        })
        .collect();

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

    for (id, h, width, _, _) in &prepared {
        let mut label = DagreNodeLabel::default();
        label.width = *width;
        label.height = *h;
        g.set_node(id.clone(), Some(label));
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
    for (id, _, width, title, raw_fields) in &prepared {
        if let Some(node) = g.node(id.as_str()) {
            let x = node.x.unwrap_or(0.0) - width / 2.0;
            let y = node.y.unwrap_or(0.0) - node.height / 2.0;
            let avail = width - CARD_PADDING * 2.0;
            let fields = raw_fields
                .iter()
                .map(|(key, full, value_class)| GraphField {
                    key: key.clone(),
                    display: fit_text(full, avail - KEY_VALUE_GAP - est_text_width(key, FIELD_FONT_SIZE), FIELD_FONT_SIZE),
                    full: full.clone(),
                    value_class,
                })
                .collect();
            cards.push(GraphCard {
                x,
                y,
                width: *width,
                height: node.height,
                title: fit_text(title, avail, HEADER_FONT_SIZE),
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

/// Point at half the total length of a polyline — used to place edge labels
/// at the visual midpoint of the connection rather than its first waypoint
fn polyline_midpoint(points: &[(f64, f64)]) -> (f64, f64) {
    if points.is_empty() {
        return (0.0, 0.0);
    }
    if points.len() == 1 {
        return points[0];
    }
    let seg_len = |a: &(f64, f64), b: &(f64, f64)| ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    let total: f64 = points.windows(2).map(|w| seg_len(&w[0], &w[1])).sum();
    let mut acc = 0.0;
    for w in points.windows(2) {
        let d = seg_len(&w[0], &w[1]);
        if acc + d >= total / 2.0 && d > 0.0 {
            let t = (total / 2.0 - acc) / d;
            return (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t);
        }
        acc += d;
    }
    *points.last().unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn value_display_keeps_full_string() {
        let v = json!("sk-omlx-RUwZ2JpSLKCdLVtexLEWOxHC");
        let (text, _) = value_display(&v);
        assert_eq!(text, "\"sk-omlx-RUwZ2JpSLKCdLVtexLEWOxHC\"");
    }

    #[test]
    fn fit_text_ellipsizes_only_when_over_max_width() {
        let short = "\"http://localhost:9090/v1/chat/completions\"";
        assert_eq!(fit_text(short, 400.0, FIELD_FONT_SIZE), short);

        let long = "\"x\"".repeat(500);
        let fitted = fit_text(&long, 100.0, FIELD_FONT_SIZE);
        assert!(fitted.chars().last() == Some('\u{2026}'));
        assert!(est_text_width(&fitted, FIELD_FONT_SIZE) <= 100.0);
    }

    #[test]
    fn polyline_midpoint_returns_point_at_half_length() {
        // Straight line: midpoint is the center
        let pts = vec![(0.0, 0.0), (10.0, 0.0)];
        assert_eq!(polyline_midpoint(&pts), (5.0, 0.0));

        // L-shaped path: midpoint lies on the second segment
        let pts = vec![(0.0, 0.0), (10.0, 0.0), (10.0, 20.0)];
        let (x, y) = polyline_midpoint(&pts);
        assert!((x - 10.0).abs() < 1e-9 && (y - 5.0).abs() < 1e-9);

        // Degenerate inputs
        assert_eq!(polyline_midpoint(&[]), (0.0, 0.0));
        assert_eq!(polyline_midpoint(&[(3.0, 4.0)]), (3.0, 4.0));
    }

    #[test]
    fn graph_card_width_grows_for_long_values() {
        let value = json!({
            "baseUrl": "http://localhost:9090/v1/chat/completions",
            "id": "Qwen4-35B-A3B-oQ4e-mtp",
            "apiType": "OpenAICompletion",
            "apiKey": "sk-omlx-RUwZ2JpSLKCdLVtexLEWOxHC"
        });
        let nodes = collect_nodes(&value);
        let edges = collect_edges(&value);
        let data = build_graph(&nodes, &edges);
        let root = data.cards.iter().find(|c| c.title.starts_with("root")).unwrap();
        // Full values must be rendered, not cut at 20 characters
        for field in &root.fields {
            assert_eq!(field.display, field.full, "field '{}' was truncated", field.key);
        }
        // Card must be wide enough for the longest row without ellipsizing
        let widest = root
            .fields
            .iter()
            .map(|f| est_text_width(&f.key, FIELD_FONT_SIZE) + KEY_VALUE_GAP + est_text_width(&f.full, FIELD_FONT_SIZE) + CARD_PADDING * 2.0)
            .fold(0.0_f64, f64::max);
        assert!(root.width >= widest, "card width {} too small for {}", root.width, widest);
    }
}

