use dagre::graph::{Graph, GraphOptions};
use dagre::{layout as dagre_layout, LayoutOptions as DagreLayoutOptions, NodeLabel as DagreNodeLabel, EdgeLabel as DagreEdgeLabel, GraphLabel as DagreGraphLabel, RankDir as DagreRankDir};
use leptos::prelude::*;
use serde_json::Value;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{HtmlElement, PointerEvent, WheelEvent};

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

    let container_ref = NodeRef::<leptos::html::Div>::new();

    // Smooth zoom/pan animation (Apple-style easeInEaseOut, ~280ms)
    let anim_handle: Rc<RefCell<Option<i32>>> = Rc::new(RefCell::new(None));

    fn ease_in_out(t: f64) -> f64 {
        if t < 0.5 {
            4.0 * t * t * t
        } else {
            1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
        }
    }

    let cancel_animation: Rc<dyn Fn()> = {
        let anim_handle = anim_handle.clone();
        Rc::new(move || {
            if let Some(h) = anim_handle.borrow_mut().take() {
                if let Some(win) = web_sys::window() {
                    let _ = win.cancel_animation_frame(h);
                }
            }
        })
    };

    // Single persistent requestAnimationFrame loop drives the tween. Each new
    // target cancels the pending frame and retargets from the current
    // interpolated values, so rapid wheel input stays smooth without leaks.
    let tween = Rc::new(RefCell::new(ViewTween::default()));
    let tick_cell: Rc<RefCell<Option<Closure<dyn Fn(f64)>>>> = Rc::new(RefCell::new(None));
    let tick_weak = Rc::downgrade(&tick_cell);
    let anim_handle_for_tick = anim_handle.clone();
    let tween_for_tick = tween.clone();

    let tick_closure: Closure<dyn Fn(f64)> = Closure::wrap(Box::new(move |ts: f64| {
        let mut st = tween_for_tick.borrow_mut();
        if st.start_ts.is_none() {
            st.start_ts = Some(ts);
        }
        let t0 = st.start_ts.unwrap_or(ts);
        let progress = ((ts - t0) / 280.0).clamp(0.0, 1.0);
        let eased = ease_in_out(progress);
        zoom.set(st.from_zoom + (st.to_zoom - st.from_zoom) * eased);
        pan_x.set(st.from_pan_x + (st.to_pan_x - st.from_pan_x) * eased);
        pan_y.set(st.from_pan_y + (st.to_pan_y - st.from_pan_y) * eased);
        if progress < 1.0 {
            if let Some(cell) = tick_weak.upgrade() {
                if let Some(cb) = cell.borrow().as_ref() {
                    if let Some(win) = web_sys::window() {
                        let h = win
                            .request_animation_frame(cb.as_ref().unchecked_ref())
                            .unwrap();
                        *anim_handle_for_tick.borrow_mut() = Some(h);
                    }
                }
            }
        }
    }) as Box<dyn Fn(f64)>);
    *tick_cell.borrow_mut() = Some(tick_closure);

    // Tween zoom/pan toward a target with an eased requestAnimationFrame loop
    let animate_to: Rc<dyn Fn(f64, f64, f64)> = Rc::new({
        let tween = tween.clone();
        let anim_handle = anim_handle.clone();
        let tick_cell = tick_cell.clone();
        move |target_zoom: f64, target_pan_x: f64, target_pan_y: f64| {
            // Cancel the pending frame so only one loop is ever in flight
            if let Some(h) = anim_handle.borrow_mut().take() {
                if let Some(win) = web_sys::window() {
                    let _ = win.cancel_animation_frame(h);
                }
            }
            let mut st = tween.borrow_mut();
            st.from_zoom = zoom.get();
            st.from_pan_x = pan_x.get();
            st.from_pan_y = pan_y.get();
            st.to_zoom = target_zoom;
            st.to_pan_x = target_pan_x;
            st.to_pan_y = target_pan_y;
            st.start_ts = None;
            if let Some(cb) = tick_cell.borrow().as_ref() {
                if let Some(win) = web_sys::window() {
                    let h = win
                        .request_animation_frame(cb.as_ref().unchecked_ref())
                        .unwrap();
                    *anim_handle.borrow_mut() = Some(h);
                }
            }
        }
    });

    // Anchor a zoom change at a point (px, py) in container coordinates so the
    // content under that point stays fixed while zooming.
    let animate_for_anchor = animate_to.clone();
    let zoom_anchored_at: Rc<dyn Fn(f64, f64, f64)> = Rc::new({
        move |new_zoom: f64, px: f64, py: f64| {
            let old_zoom = zoom.get();
            if (new_zoom - old_zoom).abs() < f64::EPSILON {
                return;
            }
            let content_x = (px - pan_x.get()) / old_zoom;
            let content_y = (py - pan_y.get()) / old_zoom;
            let new_pan_x = px - content_x * new_zoom;
            let new_pan_y = py - content_y * new_zoom;
            animate_for_anchor(new_zoom, new_pan_x, new_pan_y);
        }
    });

    let za_for_in = zoom_anchored_at.clone();
    let zoom_in = move |_| {
        let new_zoom: f64 = (zoom.get() * 1.25_f64).min(5.0_f64);
        let cx = container_width.get() / 2.0;
        let cy = container_height.get() / 2.0;
        za_for_in(new_zoom, cx, cy);
    };

    let za_for_out = zoom_anchored_at.clone();
    let zoom_out = move |_| {
        let new_zoom: f64 = (zoom.get() / 1.25_f64).max(0.05_f64);
        let cx = container_width.get() / 2.0;
        let cy = container_height.get() / 2.0;
        za_for_out(new_zoom, cx, cy);
    };

    let animate_fit = animate_to.clone();
    let fit_to_view = move |_| {
        let (f_zoom, f_pan_x, f_pan_y) = compute_fit(
            container_width.get(),
            container_height.get(),
            graph_data.width,
            graph_data.height
        );
        animate_fit(f_zoom, f_pan_x, f_pan_y);
    };

    // Pointer pan (works for mouse and touch via Pointer Events)
    let cancel_on_down = cancel_animation.clone();
    let on_mousedown = move |ev: PointerEvent| {
        if ev.button() == 0 {
            // Stop any in-flight zoom animation before direct manipulation
            cancel_on_down();
            is_panning.set(true);
            pan_start.set((ev.client_x() as f64, ev.client_y() as f64));
            if let Some(el) = ev.current_target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) {
                let _ = el.set_pointer_capture(ev.pointer_id());
            }
        }
    };

    let on_mousemove = move |ev: PointerEvent| {
        if is_panning.get() {
            let (sx, sy) = pan_start.get();
            let dx = ev.client_x() as f64 - sx;
            let dy = ev.client_y() as f64 - sy;
            pan_x.set(pan_x.get() + dx);
            pan_y.set(pan_y.get() + dy);
            pan_start.set((ev.client_x() as f64, ev.client_y() as f64));
        }
    };

    let on_mouseup = move |ev: PointerEvent| {
        is_panning.set(false);
        if let Some(el) = ev.current_target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) {
            let _ = el.release_pointer_capture(ev.pointer_id());
        }
    };

    let on_wheel = move |ev: WheelEvent| {
        ev.prevent_default();
        let factor = if ev.delta_y() < 0.0 { 1.1 } else { 1.0 / 1.1 };
        let new_zoom: f64 = (zoom.get() * factor).min(5.0).max(0.05);
        // Anchor the zoom at the pointer position (relative to the SVG element)
        let pointer_x = ev.offset_x() as f64;
        let pointer_y = ev.offset_y() as f64;
        zoom_anchored_at(new_zoom, pointer_x, pointer_y);
    };

    // Memo for transform string
    let transform = Memo::new(move |_| {
        format!("translate({}, {}) scale({})", pan_x.get(), pan_y.get(), zoom.get())
    });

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

    // Measure the container with a ResizeObserver and animate the initial
    // fit; replaces the old one-shot timeout (which leaked its closure and
    // could flash un-fitted content).
    let measure_anim = animate_to.clone();
    let cref_for_observer = container_ref;
    // Keeps the JS callback alive for the component's lifetime; the effect
    // closure holding this cell is retained by the reactive graph until unmount,
    // at which point the cell (and the closure) is dropped.
    type MeasureCallback = Closure<dyn FnMut(js_sys::Array, web_sys::ResizeObserver)>;
    let observer_holder: Rc<RefCell<Option<(MeasureCallback, web_sys::ResizeObserver)>>> =
        Rc::new(RefCell::new(None));
    let holder_for_effect = observer_holder.clone();
    Effect::new(move |_| {
        let cw_signal = container_width;
        let ch_signal = container_height;
        let gd_width = graph_data.width;
        let gd_height = graph_data.height;

        if let Some(div) = cref_for_observer.get() {
            let div_cb = div.clone();
            let done = Rc::new(RefCell::new(false));
            let done_cb = done.clone();
            let anim = measure_anim.clone();

            let callback = Closure::wrap(Box::new(move |entries: js_sys::Array, observer: web_sys::ResizeObserver| {
                if *done_cb.borrow() {
                    return;
                }
                if let Some(entry) = entries.get(0).dyn_ref::<web_sys::ResizeObserverEntry>() {
                    let cw = entry.content_rect().width();
                    let ch = entry.content_rect().height();
                    if cw > 0.0 && ch > 0.0 {
                        *done_cb.borrow_mut() = true;
                        let _ = observer.unobserve(&div_cb);
                        cw_signal.set(cw);
                        ch_signal.set(ch);
                        let (f_zoom, f_pan_x, f_pan_y) = compute_fit(cw, ch, gd_width, gd_height);
                        // Eased initial fit instead of a snap
                        anim(f_zoom, f_pan_x, f_pan_y);
                    }
                }
            }) as Box<dyn FnMut(js_sys::Array, web_sys::ResizeObserver)>);

            if let Ok(obs) = web_sys::ResizeObserver::new(callback.as_ref().unchecked_ref()) {
                let _ = obs.observe(&div);
                // The callback unobserves itself after the first measurement;
                // storing it in the holder keeps the JS function alive until
                // the component is torn down.
                *holder_for_effect.borrow_mut() = Some((callback, obs));
            }
        }
    });

    view! {
        <div class="graph-container" node_ref=container_ref>
            <div class="graph-controls">
                <button class="graph-control-btn" on:click=zoom_in title="Zoom In" aria_label="Zoom in">"+"</button>
                <button class="graph-control-btn" on:click=zoom_out title="Zoom Out" aria_label="Zoom out">"−"</button>
                <button class="graph-control-btn" on:click=fit_to_view title="Fit to View" aria_label="Fit to view">"⊡"</button>
                <button class="graph-control-btn" on:click=download_svg title="Download SVG" aria_label="Download SVG">"⬇"</button>
                <span class="graph-zoom-level">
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

/// State for the active zoom/pan tween driven by requestAnimationFrame
#[derive(Default)]
struct ViewTween {
    from_zoom: f64,
    from_pan_x: f64,
    from_pan_y: f64,
    to_zoom: f64,
    to_pan_x: f64,
    to_pan_y: f64,
    start_ts: Option<f64>,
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

