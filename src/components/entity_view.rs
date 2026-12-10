use crate::components::diagram_viewport::DiagramViewport;
use leptos::prelude::*;
use serde_json::Value;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::HtmlElement;

#[component]
pub fn EntityView(value: Value) -> AnyView {
    // Empty state: the entity view visualizes objects and arrays as related
    // cards; a scalar or an empty container has no structure to relate.
    let has_structure = match &value {
        Value::Object(map) => !map.is_empty(),
        Value::Array(arr) => !arr.is_empty(),
        _ => false,
    };
    if !has_structure {
        return view! {
            <div class="empty-state">
                <div class="empty-state-icon">"🗂"</div>
                <div class="empty-state-text">"No entities to display"</div>
                <div class="empty-state-hint">
                    "The entity view maps objects and arrays to connected cards. Load a JSON object or array with nested content to see the entity tree."
                </div>
            </div>
        }.into_any();
    }

    let (cards, connections, width, height) = build_entities(&value);
    
    // Clone data for download handler
    let cards_for_download = cards.clone();
    let connections_for_download = connections.clone();
    let content_width = width.max(600.0);
    let content_height = height.max(400.0);
    let content_width_px = content_width as i64;
    let content_height_px = content_height as i64;
    let width_for_download = width;
    let height_for_download = height;

    // Shared zoom/pan/fit viewport — pointer-anchored wheel zoom, eased
    // tweens, pointer-capture panning, and a ResizeObserver-driven initial
    // fit (same machinery as the graph view)
    let viewport = DiagramViewport::new();
    let container_ref = viewport.container_ref();
    let zoom = viewport.zoom;
    let wrapper_transform = viewport.transform_css();

    let vp_for_zoom_in = viewport.clone();
    let zoom_in = move |_| vp_for_zoom_in.zoom_in();

    let vp_for_zoom_out = viewport.clone();
    let zoom_out = move |_| vp_for_zoom_out.zoom_out();

    let vp_for_fit = viewport.clone();
    let fit_to_view = move |_| vp_for_fit.fit_to_view(content_width, content_height);

    let on_mousedown = viewport.on_pointerdown();
    let on_mousemove = viewport.on_pointermove();
    let on_mouseup = viewport.on_pointerup();
    let on_wheel = viewport.on_wheel();

    // Measure the container with a ResizeObserver and animate the initial fit
    viewport.fit_on_mount(content_width, content_height);
    
    // Download SVG handler - generates a pure SVG representation using the
    // same CSS classes as the live view, with the presentation rules embedded
    // so the file keeps the app palette when opened standalone.
    let download_svg = move |_| {
        let cards = &cards_for_download;
        let connections = &connections_for_download;
        let w = width_for_download as i64;
        let h = height_for_download as i64;
        
        // Build SVG string manually with XML declaration
        let mut svg = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">",
            w, h, w, h
        );
        
        // Presentation rules embedded in the SVG so the downloaded file keeps
        // its colors; var() fallbacks apply when viewed standalone.
        svg.push_str("<defs>");
        svg.push_str("<marker id=\"entity-arrow\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto\"><path class=\"entity-connection-arrow\" d=\"M 0 1 L 9 5 L 0 9 z\"/></marker>");
        svg.push_str("<style>");
        svg.push_str(EMBEDDED_STYLE);
        svg.push_str(crate::components::diagram_viewport::SVG_LIGHT_THEME);
        svg.push_str("</style></defs>");
        
        // Background
        svg.push_str("<rect class=\"entity-svg-canvas\" width=\"100%\" height=\"100%\"/>");
        
        // Connections — orthogonal elbows with rounded corners and arrowheads;
        // labels sit above the midpoint of the horizontal run
        for conn in connections {
            let d = elbow_path(conn.x1, conn.y1, conn.x2, conn.y2);
            let mid_x = (conn.x1 + conn.x2) / 2.0;
            let mid_y = (conn.y1 + conn.y2) / 2.0 - 5.0;
            svg.push_str(&format!(
                "<path class=\"entity-connection\" d=\"{}\" marker-end=\"url(#entity-arrow)\"/>",
                d
            ));
            svg.push_str(&format!(
                "<text class=\"entity-connection-label\" x=\"{}\" y=\"{}\" text-anchor=\"middle\">{}</text>",
                mid_x, mid_y, escape_xml(&conn.label)
            ));
        }
        
        // Cards — card.x is the card's horizontal CENTER (same coordinate
        // model as the live view), so each card group translates to its
        // top-left corner.
        let rx = 10.0;
        for card in cards {
            let card_w = CARD_WIDTH_CONST;
            let field_count = card.fields.len().max(1);
            let card_h = entity_card_height(field_count as f64);
            let left = card.x - card_w / 2.0;
            
            svg.push_str(&format!("<g transform=\"translate({} {})\">", left, card.y));
            
            // Card body
            svg.push_str(&format!(
                "<rect class=\"entity-svg-card\" width=\"{}\" height=\"{}\" rx=\"{}\"/>",
                card_w, card_h, rx
            ));
            
            // Header band with rounded top corners only
            let header_path = format!(
                "M 0 {r} Q 0 0 {r} 0 L {w1} 0 Q {w} 0 {w} {r} L {w} {h} L 0 {h} Z",
                r = rx,
                w1 = card_w - rx,
                w = card_w,
                h = CARD_HEADER_BAND_CONST
            );
            svg.push_str(&format!("<path class=\"entity-svg-header\" d=\"{}\"/>", header_path));
            svg.push_str(&format!(
                "<text class=\"entity-svg-title\" x=\"12\" y=\"23\">{}</text>",
                escape_xml(&card.title)
            ));
            
            // Fields — key above value, matching the rendered card rows
            for (i, (key, val)) in card.fields.iter().enumerate() {
                let row_top = CARD_HEADER_BAND_CONST + i as f64 * FIELD_HEIGHT_CONST;
                svg.push_str(&format!(
                    "<text class=\"entity-svg-key\" x=\"12\" y=\"{}\">{}</text>",
                    row_top + 17.0, escape_xml(key)
                ));
                svg.push_str(&format!(
                    "<text class=\"entity-svg-value\" x=\"12\" y=\"{}\">{}</text>",
                    row_top + 35.0, escape_xml(val)
                ));
                if i + 1 < card.fields.len() {
                    let sep_y = row_top + FIELD_HEIGHT_CONST;
                    svg.push_str(&format!(
                        "<line class=\"entity-svg-separator\" x1=\"0\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/>",
                        sep_y, card_w, sep_y
                    ));
                }
            }
            
            svg.push_str("</g>");
        }
        
        svg.push_str("</svg>");
        
        // Download using Blob API
        let blob_parts: js_sys::Array = js_sys::Array::of1(&JsValue::from_str(&svg));
        let blob = web_sys::Blob::new_with_str_sequence(&blob_parts).unwrap();
        let url = web_sys::Url::create_object_url_with_blob(&blob).unwrap();
        let url_str = url.to_string();
        let window = web_sys::window().unwrap();
        let doc = window.document().unwrap();
        let a: HtmlElement = doc.create_element("a").unwrap().dyn_into().unwrap();
        let _ = a.set_attribute("href", &url_str);
        let _ = a.set_attribute("download", "entity.svg");
        let _ = a.set_attribute("style", "display:none");
        if let Some(body) = doc.body() {
            let _ = body.append_child(&a);
            a.click();
            let _ = body.remove_child(&a);
        }
        web_sys::Url::revoke_object_url(&url).unwrap();
    };
    
    view! {
        <div class="entity-container" node_ref=container_ref
            on:pointerdown=on_mousedown
            on:pointermove=on_mousemove
            on:pointerup=on_mouseup
            on:pointerleave=on_mouseup
            on:wheel=on_wheel
        >
            <div class="diagram-controls">
                <button class="diagram-control-btn" on:click=zoom_in title="Zoom In" aria_label="Zoom in">"+"</button>
                <button class="diagram-control-btn" on:click=zoom_out title="Zoom Out" aria_label="Zoom out">"−"</button>
                <button class="diagram-control-btn" on:click=fit_to_view title="Fit to View" aria_label="Fit to view">"⊡"</button>
                <button class="diagram-control-btn" on:click=download_svg title="Download SVG" aria_label="Download SVG">"⬇"</button>
                <span class="diagram-zoom-level">
                    {move || format!("{}%", (zoom.get() * 100.0) as i32)}
                </span>
            </div>
            <div class="entity-content-wrapper" style=move || format!(
                "position: relative; width: {}px; height: {}px; transform: {}",
                content_width_px, content_height_px, wrapper_transform.get()
            )>
            <svg xmlns="http://www.w3.org/2000/svg" role="img" aria_label="Entity relationship diagram" style=format!("position: absolute; top: 0; left: 0; width: {}px; height: {}px; pointer-events: none; z-index: 0;", content_width_px, content_height_px)>
                <title>{"Entity relationship diagram"}</title>
                <defs>
                    <marker id="entity-arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto">
                        <path class="entity-connection-arrow" d="M 0 1 L 9 5 L 0 9 z"/>
                    </marker>
                </defs>
                {connections.iter().map(|conn| {
                    let d = elbow_path(conn.x1, conn.y1, conn.x2, conn.y2);
                    let mid_x = (conn.x1 + conn.x2) / 2.0;
                    let mid_y = (conn.y1 + conn.y2) / 2.0 - 5.0;
                    view! {
                        <path
                            class="entity-connection"
                            d=d
                            marker_end="url(#entity-arrow)"
                        />
                        <text
                            class="entity-connection-label"
                            x=mid_x
                            y=mid_y
                            text_anchor="middle"
                        >
                            {conn.label.clone()}
                        </text>
                    }
                }).collect_view()}
            </svg>
            {cards.into_iter().map(|card| {
                // card.x is the card's horizontal CENTER; CSS positions by the
                // left edge, so shift by half the card width
                let style = format!(
                    "position: absolute; left: {}px; top: {}px; width: {}px; z-index: 1;",
                    (card.x - CARD_WIDTH_CONST / 2.0) as i64, card.y as i64, CARD_WIDTH_CONST as i64
                );
                let title = card.title.clone();
                let fields = card.fields;
                view! {
                    <div
                        class="entity-card"
                        style=style
                    >
                        <div class="entity-card-header">
                            {title}
                        </div>
                        {fields.into_iter().map(|(key, value)| {
                            view! {
                                <div class="entity-card-field">
                                    <span class="entity-field-key" title=key.clone()>{key.clone()}</span>
                                    // Native tooltip carries the full value for
                                    // fields truncated by the CSS ellipsis
                                    <span class="entity-field-value" title=value.clone()>{value.clone()}</span>
                                </div>
                            }
                        }).collect_view()}
                    </div>
                }
            }).collect_view()}
            </div> <!-- entity-content-wrapper -->
        </div>
    }.into_any()
}

/// A rendered entity card. `x` is the card's horizontal CENTER and `y` is its
/// top edge; renderers must position the box at `x - CARD_WIDTH / 2`.
#[derive(Clone)]
struct EntityCard {
    x: f64,
    y: f64,
    title: String,
    fields: Vec<(String, String)>,
}

/// A parent→child connector. `(x1, y1)` is the parent card's bottom-center
/// and `(x2, y2)` is the child card's top-center.
#[derive(Clone)]
struct EntityConnection {
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    label: String,
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\"', "&quot;")
}

/// Presentation rules for the downloaded SVG. Mirrors the entity rules in
/// src/styles/app.css using the shared graph tokens; var() fallbacks keep the
/// file styled when it is opened outside the app.
const EMBEDDED_STYLE: &str = ".entity-svg-canvas{fill:var(--graph-canvas-bg,#1C1C1E);}.entity-connection{stroke:var(--graph-edge,#636366);stroke-width:1.5;fill:none;stroke-linecap:round;stroke-linejoin:round;}.entity-connection-arrow{fill:var(--graph-edge,#636366);}.entity-connection-label{font-family:var(--font-mono,monospace);font-size:11px;font-weight:500;fill:var(--graph-edge-label,#98989D);paint-order:stroke;stroke:var(--graph-canvas-bg,#1C1C1E);stroke-width:3px;stroke-linejoin:round;}.entity-svg-card{fill:var(--graph-card-fill,#2C2C2E);stroke:var(--graph-card-hairline,rgba(84,84,88,0.65));stroke-width:0.5;}.entity-svg-header{fill:var(--graph-card-header-bg,#3A3A3C);}.entity-svg-title{font-family:var(--font-mono,monospace);font-size:13px;font-weight:600;fill:var(--graph-title,#BF5AF2);}.entity-svg-key{font-family:var(--font-mono,monospace);font-size:12px;font-weight:500;fill:var(--graph-key,#BF5AF2);}.entity-svg-value{font-family:var(--font-mono,monospace);font-size:12px;fill:var(--text-primary,#EBEBF5);}.entity-svg-separator{stroke:var(--graph-card-hairline,rgba(84,84,88,0.65));stroke-width:0.5;}";

// Two-pass tree layout for entity cards
fn build_entities(value: &Value) -> (Vec<EntityCard>, Vec<EntityConnection>, f64, f64) {
    let mut cards = Vec::new();
    let mut connections = Vec::new();
    
    const CARD_WIDTH: f64 = 280.0;
    const H_GAP: f64 = 40.0;
    const V_GAP: f64 = 20.0;
    const PADDING: f64 = 40.0;
    
    // Compute card height based on field count
    fn card_height(value: &Value) -> f64 {
        let field_count = match value {
            Value::Object(map) => map.values().filter(|v| matches!(v, Value::String(_) | Value::Number(_) | Value::Bool(_) | Value::Null)).count() as f64,
            Value::Array(_) => 0.0,
            _ => 1.0,
        };
        let fields = if field_count == 0.0 { 1.0 } else { field_count };
        entity_card_height(fields)
    }
    
    // First pass: compute subtree width
    fn subtree_width(value: &Value) -> f64 {
        match value {
            Value::Object(map) => {
                let nested: Vec<&Value> = map.values().filter(|v| matches!(v, Value::Object(_) | Value::Array(_))).collect();
                if nested.is_empty() {
                    return CARD_WIDTH;
                }
                let children_width: f64 = nested.iter()
                    .map(|v| subtree_width(v) + H_GAP)
                    .sum::<f64>() - H_GAP;
                children_width.max(CARD_WIDTH)
            }
            Value::Array(arr) => {
                if arr.is_empty() {
                    return CARD_WIDTH;
                }
                let children_width: f64 = arr.iter()
                    .map(|v| subtree_width(v) + H_GAP)
                    .sum::<f64>() - H_GAP;
                children_width.max(CARD_WIDTH)
            }
            _ => CARD_WIDTH,
        }
    }
    
    // Second pass: position cards. `x` is the horizontal CENTER of the card
    // being placed; children are centered under it within their subtree widths.
    fn traverse(
        value: &Value,
        key: &str,
        x: f64,
        y: f64,
        cards: &mut Vec<EntityCard>,
        connections: &mut Vec<EntityConnection>,
    ) {
        let mut fields = Vec::new();
        let title = match value {
            Value::Object(map) => {
                for (k, v) in map {
                    match v {
                        Value::String(s) => fields.push((k.clone(), s.clone())),
                        Value::Number(n) => fields.push((k.clone(), n.to_string())),
                        Value::Bool(b) => fields.push((k.clone(), b.to_string())),
                        Value::Null => fields.push((k.clone(), "null".to_string())),
                        Value::Object(_) | Value::Array(_) => {
                            // Will be positioned below
                        }
                    }
                }
                format!("{} (object)", key)
            }
            Value::Array(arr) => {
                format!("{} (array, {} items)", key, arr.len())
            }
            Value::String(s) => {
                fields.push(("value".to_string(), s.clone()));
                format!("{} (string)", key)
            }
            Value::Number(n) => {
                fields.push(("value".to_string(), n.to_string()));
                format!("{} (number)", key)
            }
            Value::Bool(b) => {
                fields.push(("value".to_string(), b.to_string()));
                format!("{} (boolean)", key)
            }
            Value::Null => {
                fields.push(("value".to_string(), "null".to_string()));
                format!("{} (null)", key)
            }
        };

        cards.push(EntityCard {
            x,
            y,
            title,
            fields,
        });

        let this_height = card_height(value);
        let child_y = y + this_height + V_GAP;
        
        match value {
            Value::Object(map) => {
                let nested: Vec<(&String, &Value)> = map.iter().filter(|(_, v)| matches!(v, Value::Object(_) | Value::Array(_))).collect();
                if nested.is_empty() {
                    return;
                }
                let total_width: f64 = nested.iter()
                    .map(|(_, v)| subtree_width(v) + H_GAP)
                    .sum::<f64>() - H_GAP;
                let start_x = x - total_width / 2.0;
                let mut cx = start_x;
                
                for (k, v) in nested {
                    let child_x = cx + subtree_width(v) / 2.0;
                    connections.push(EntityConnection {
                        x1: x,
                        y1: y + this_height,
                        x2: child_x,
                        y2: child_y,
                        label: k.clone(),
                    });
                    traverse(v, k.as_str(), child_x, child_y, cards, connections);
                    cx += subtree_width(v) + H_GAP;
                }
            }
            Value::Array(arr) => {
                if arr.is_empty() {
                    return;
                }
                let total_width: f64 = arr.iter()
                    .map(|v| subtree_width(v) + H_GAP)
                    .sum::<f64>() - H_GAP;
                let start_x = x - total_width / 2.0;
                let mut cx = start_x;
                
                for (i, v) in arr.iter().enumerate() {
                    let child_x = cx + subtree_width(v) / 2.0;
                    connections.push(EntityConnection {
                        x1: x,
                        y1: y + this_height,
                        x2: child_x,
                        y2: child_y,
                        label: i.to_string(),
                    });
                    traverse(v, &i.to_string(), child_x, child_y, cards, connections);
                    cx += subtree_width(v) + H_GAP;
                }
            }
            _ => {}
        }
    }
    
    // Root offset bakes PADDING into the left/top so no card edge goes
    // negative in the center model (cards stay within [PADDING, PADDING + root_width]).
    let root_width = subtree_width(value);
    traverse(value, "root", PADDING + root_width / 2.0, PADDING, &mut cards, &mut connections);
    
    // Bounding box in the center model: card edges are card.x ± CARD_WIDTH/2.
    // Connection endpoints always coincide with card centers/edges, so the
    // cards alone determine the bounds; only right/bottom padding is added here.
    let mut max_x = 0.0;
    let mut max_y = 0.0;
    for card in &cards {
        let card_h = card_height_from_fields(&card.fields);
        let card_right = card.x + CARD_WIDTH / 2.0;
        let card_bottom = card.y + card_h;
        if card_right > max_x { max_x = card_right; }
        if card_bottom > max_y { max_y = card_bottom; }
    }
    let total_width = max_x + PADDING;
    let total_height = max_y + PADDING;
    
    (cards, connections, total_width.max(400.0), total_height.max(300.0))
}

/// Rendered card geometry — must stay in sync with the .entity-card* rules in
/// src/styles/app.css: 36px header band, 44px per field, 1px card chrome
/// (0.5px border * 2), 280px width.
pub const CARD_WIDTH_CONST: f64 = 280.0;
const CARD_HEADER_BAND_CONST: f64 = 36.0;
const FIELD_HEIGHT_CONST: f64 = 44.0;
const CARD_CHROME_CONST: f64 = 1.0;

/// Height of a rendered entity card with the given number of field rows
fn entity_card_height(field_count: f64) -> f64 {
    let fields = if field_count < 1.0 { 1.0 } else { field_count };
    CARD_CHROME_CONST + CARD_HEADER_BAND_CONST + fields * FIELD_HEIGHT_CONST
}

fn card_height_from_fields(fields: &[(String, String)]) -> f64 {
    entity_card_height(fields.len() as f64)
}

/// Orthogonal elbow path from the parent card's bottom-center `(x1, y1)` to
/// the child card's top-center `(x2, y2)`: straight down, across, straight
/// down, with rounded corners at the two bends. Renders as a plain line when
/// the cards are vertically aligned. Shared by the live SVG layer and the
/// download so both stay in sync.
fn elbow_path(x1: f64, y1: f64, x2: f64, y2: f64) -> String {
    const RADIUS: f64 = 8.0;
    let dx = x2 - x1;
    let mid_y = (y1 + y2) / 2.0;
    if dx.abs() < 1.0 {
        return format!("M {} {} L {} {}", x1, y1, x2, y2);
    }
    // Keep the corner radius within the horizontal run and both vertical legs
    let r = RADIUS
        .min(dx.abs() / 2.0)
        .min((mid_y - y1).abs())
        .min((y2 - mid_y).abs());
    // Sweep 1 bends right (clockwise in screen coords), 0 bends left
    let dir = if dx > 0.0 { 1.0 } else { -1.0 };
    let sweep = if dir > 0.0 { 1 } else { 0 };
    format!(
        "M {} {} L {} {} A {} {} 0 0 {} {} {} L {} {} A {} {} 0 0 {} {} {} L {} {}",
        x1, y1,
        x1, mid_y - r,
        r, r, sweep, x1 + dir * r, mid_y,
        x2 - dir * r, mid_y,
        r, r, sweep, x2, mid_y + r,
        x2, y2
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Cards rendered as absolutely-positioned 280px-wide boxes (centered on
    /// card.x) must never overlap: layout heights have to match the
    /// CSS-rendered card heights (36px header band, 44px per field, 1px chrome).
    fn assert_no_overlap(cards: &[EntityCard]) {
        let eps = 0.5;
        for i in 0..cards.len() {
            for j in (i + 1)..cards.len() {
                let a = &cards[i];
                let b = &cards[j];
                let a_h = card_height_from_fields(&a.fields);
                let b_h = card_height_from_fields(&b.fields);
                let overlap_x = (a.x - b.x).abs() < CARD_WIDTH_CONST - eps;
                let overlap_y = a.y + a_h - eps > b.y && b.y + b_h - eps > a.y;
                assert!(
                    !(overlap_x && overlap_y),
                    "cards '{}' [{}..{} x {}..{}] and '{}' [{}..{} x {}..{}] overlap",
                    a.title, a.x - CARD_WIDTH_CONST / 2.0, a.x + CARD_WIDTH_CONST / 2.0, a.y, a.y + a_h,
                    b.title, b.x - CARD_WIDTH_CONST / 2.0, b.x + CARD_WIDTH_CONST / 2.0, b.y, b.y + b_h,
                );
            }
        }
    }

    #[test]
    fn given_nested_customer_json_when_laid_out_then_cards_do_not_overlap() {
        let value = json!({
            "customer": {
                "customerId": "CUST-9012",
                "name": "Elena Rostova",
                "contact": {
                    "email": "elena.rostova@example.com",
                    "marketingOptIn": false,
                    "phone": "+1-555-019-2834"
                },
                "shippingAddress": {
                    "apartment": "Apt 4B",
                    "city": "West Hartford",
                    "country": "USA",
                    "postalCode": "06107",
                    "coordinates": { "lat": 41.7621, "lng": -72.742 }
                }
            },
            "specifications": { "backlit": true, "layout": "ANSI", "switchType": "Tactile Brown" },
            "tags": [ "electronics" ]
        });
        let (cards, _, _, _) = build_entities(&value);
        assert_no_overlap(&cards);
    }

    #[test]
    fn given_deep_chain_of_objects_when_laid_out_then_cards_do_not_overlap() {
        let value = json!({
            "a": { "x": 1, "b": { "y": 2, "c": { "z": 3, "d": { "w": 4 } } } },
            "list": [
                { "first": { "nested": { "value": "deep" } } },
                { "second": { "nested": { "other": 5 } } }
            ]
        });
        let (cards, _, _, _) = build_entities(&value);
        assert_no_overlap(&cards);
    }

    #[test]
    fn layout_height_matches_rendered_card_height() {
        // 1 chrome (0.5px border * 2) + 36 header band + n * 44 fields
        let fields = vec![("k1".to_string(), "v1".to_string())];
        assert_eq!(card_height_from_fields(&fields), 1.0 + 36.0 + 44.0);
        assert_eq!(entity_card_height(0.0), 1.0 + 36.0 + 44.0);
        assert_eq!(entity_card_height(3.0), 1.0 + 36.0 + 3.0 * 44.0);
    }

    /// Regression test for the connector/card alignment bug: connection
    /// endpoints must coincide with card centers/edges under the center
    /// coordinate model, so renderers positioning cards at x - CARD_WIDTH/2
    /// make every line meet the card it connects.
    #[test]
    fn given_nested_json_when_laid_out_then_connections_meet_card_centers() {
        let value = json!({
            "customer": {
                "name": "Elena",
                "contact": { "email": "elena@example.com" },
                "address": { "city": "Hartford" }
            },
            "tags": [ { "name": "electronics" }, { "name": "sale" } ]
        });
        let (cards, connections, _, _) = build_entities(&value);
        assert!(!connections.is_empty());
        let eps = 0.01;
        for conn in &connections {
            let parent = cards.iter().find(|c| {
                (c.x - conn.x1).abs() < eps
                    && (c.y + card_height_from_fields(&c.fields) - conn.y1).abs() < eps
            });
            assert!(
                parent.is_some(),
                "no parent card with bottom-center at ({}, {})",
                conn.x1, conn.y1
            );
            let child = cards.iter().find(|c| {
                (c.x - conn.x2).abs() < eps && (c.y - conn.y2).abs() < eps
            });
            assert!(
                child.is_some(),
                "no child card with top-center at ({}, {})",
                conn.x2, conn.y2
            );
        }
    }

    /// The returned bounding box must cover every card box (edges at
    /// card.x ± CARD_WIDTH/2) and no card may extend past the left/top edge.
    #[test]
    fn given_nested_json_when_laid_out_then_bounds_cover_all_cards() {
        let value = json!({
            "a": { "b": { "c": { "z": 3, "d": { "w": 4 } } }, "y": 2 },
            "list": [
                { "first": { "nested": { "value": "deep" } } },
                { "second": { "nested": { "other": 5 } } }
            ]
        });
        let (cards, _, width, height) = build_entities(&value);
        for card in &cards {
            assert!(
                card.x - CARD_WIDTH_CONST / 2.0 >= 0.0,
                "card '{}' extends past the left edge", card.title
            );
            assert!(
                card.y >= 0.0,
                "card '{}' extends past the top edge", card.title
            );
            assert!(
                card.x + CARD_WIDTH_CONST / 2.0 <= width,
                "card '{}' extends past the right edge of the bounds", card.title
            );
            assert!(
                card.y + card_height_from_fields(&card.fields) <= height,
                "card '{}' extends past the bottom edge of the bounds", card.title
            );
        }
    }

    #[test]
    fn given_vertically_aligned_cards_when_elbow_path_built_then_it_is_a_straight_line() {
        let d = elbow_path(100.0, 50.0, 100.0, 250.0);
        assert_eq!(d, "M 100 50 L 100 250");
    }

    #[test]
    fn given_offset_cards_when_elbow_path_built_then_it_routes_through_the_midpoint_with_rounded_corners() {
        // Parent bottom-center (100, 50) → child top-center (300, 250)
        let d = elbow_path(100.0, 50.0, 300.0, 250.0);
        assert!(d.starts_with("M 100 50 "), "path must start at the parent center");
        assert!(d.ends_with("L 300 250"), "path must end at the child center");
        // Two rounded corners, one at each bend
        assert_eq!(d.matches('A').count(), 2, "expected two rounded corners");
        // The horizontal run sits at the vertical midpoint (y = 150)
        assert!(d.contains(" 150 "), "horizontal run must cross the midpoint");
        // Bending right uses sweep flag 1
        assert!(d.contains("0 0 1 "), "right bend must use sweep 1");
    }

    #[test]
    fn given_leftward_offset_when_elbow_path_built_then_it_uses_the_opposite_sweep() {
        let d = elbow_path(300.0, 50.0, 100.0, 250.0);
        assert!(d.starts_with("M 300 50 "));
        assert!(d.ends_with("L 100 250"));
        assert_eq!(d.matches('A').count(), 2);
        // Bending left uses sweep flag 0
        assert!(d.contains("0 0 0 "), "left bend must use sweep 0");
    }

    #[test]
    fn given_tiny_vertical_gap_when_elbow_path_built_then_corner_radius_stays_within_the_legs() {
        // Legs of only 5px each: the radius must clamp so the arcs fit
        let d = elbow_path(100.0, 50.0, 200.0, 60.0);
        assert_eq!(d.matches('A').count(), 2);
        // mid_y = 55, legs are 5px → radius clamps to 5, arcs stay inside
        assert!(d.contains("M 100 50 L 100 50 "), "first leg collapses to the bend start");
        assert!(d.contains(" 55 "), "horizontal run at the midpoint");
    }
}

