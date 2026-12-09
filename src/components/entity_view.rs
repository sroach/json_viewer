use leptos::prelude::*;
use serde_json::Value;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::HtmlElement;

#[component]
pub fn EntityView(value: Value) -> impl IntoView {
    let (cards, connections, width, height) = build_entities(&value);
    
    // Clone data for download handler
    let cards_for_download = cards.clone();
    let connections_for_download = connections.clone();
    let width_for_download = width;
    let height_for_download = height;
    
    // Download SVG handler - generates a pure SVG representation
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
        
        // Background
        svg.push_str("<rect width=\"100%\" height=\"100%\" fill=\"#1e1e2e\"/>");
        
        // Connections
        for conn in connections {
            let mid_x = (conn.x1 + conn.x2) / 2.0;
            let mid_y = (conn.y1 + conn.y2) / 2.0 - 5.0;
            svg.push_str(&format!(
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"#585b70\" stroke-width=\"2\" stroke-dasharray=\"5,5\"/>",
                conn.x1, conn.y1, conn.x2, conn.y2
            ));
            svg.push_str(&format!(
                "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" fill=\"#6c7086\" font-size=\"11\" font-family=\"monospace\">{}</text>",
                mid_x, mid_y, escape_xml(&conn.label)
            ));
        }
        
        // Cards
        for card in cards {
            let card_w = CARD_WIDTH_CONST;
            let field_count = card.fields.len().max(1);
            let card_h = entity_card_height(field_count as f64);
            
            // Card background
            svg.push_str(&format!(
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"#181825\" stroke=\"#585b70\" stroke-width=\"1\"/>",
                card.x, card.y, card_w, card_h
            ));
            
            // Header
            svg.push_str(&format!(
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"36\" rx=\"6\" fill=\"#3a2256\"/>",
                card.x, card.y, card_w
            ));
            svg.push_str(&format!(
                "<text x=\"{}\" y=\"{}\" fill=\"#cba6f7\" font-size=\"12\" font-family=\"monospace\" font-weight=\"600\">{}</text>",
                card.x + 12.0, card.y + 23.0, escape_xml(&card.title)
            ));
            
            // Fields
            for (i, (key, val)) in card.fields.iter().enumerate() {
                let fy = card.y + 12.0 + CARD_HEADER_HEIGHT_CONST + i as f64 * FIELD_HEIGHT_CONST + 17.0;
                svg.push_str(&format!(
                    "<text x=\"{}\" y=\"{}\" font-size=\"11\" font-family=\"monospace\"><tspan fill=\"#fab387\">{}</tspan><tspan fill=\"#cdd6f4\">{}</tspan></text>",
                    card.x + 12.0, fy, escape_xml(&key), escape_xml(&val)
                ));
            }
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
    
    // Compute actual bounding box from all cards and connections
    let card_w = CARD_WIDTH_CONST;
    let mut max_x = 0.0;
    let mut max_y = 0.0;
    for card in &cards {
        let card_right = card.x + card_w;
        let card_bottom = card.y + card_height_from_fields(&card.fields);
        if card_right > max_x { max_x = card_right; }
        if card_bottom > max_y { max_y = card_bottom; }
    }
    for conn in &connections {
        if conn.x2 > max_x { max_x = conn.x2; }
        if conn.y2 > max_y { max_y = conn.y2; }
    }
    let content_width = (max_x + PADDING_VAL * 2.0) as i64;
    let content_height = (max_y + PADDING_VAL * 2.0) as i64;

    view! {
        <div class="entity-container">
            <div class="entity-controls">
                <button class="entity-control-btn" on:click=download_svg title="Download SVG">"⬇ Download SVG"</button>
            </div>
            <div class="entity-content-wrapper" style=format!("position: relative; width: {}px; height: {}px;", content_width.max(600), content_height.max(400))>
            <svg xmlns="http://www.w3.org/2000/svg" style=format!("position: absolute; top: 0; left: 0; width: {}px; height: {}px; pointer-events: none; z-index: 0;", content_width.max(600), content_height.max(400))>
                {connections.iter().map(|conn| {
                    let mid_x = (conn.x1 + conn.x2) / 2.0;
                    let mid_y = (conn.y1 + conn.y2) / 2.0 - 5.0;
                    view! {
                        <line
                            x1=conn.x1
                            y1=conn.y1
                            x2=conn.x2
                            y2=conn.y2
                            stroke="#585b70"
                            stroke_width="2"
                            stroke_dasharray="5,5"
                        />
                        <text
                            x=mid_x
                            y=mid_y
                            text_anchor="middle"
                            fill="#6c7086"
                            font_size="11"
                            font_family="monospace"
                        >
                            {conn.label.clone()}
                        </text>
                    }
                }).collect_view()}
            </svg>
            {cards.into_iter().map(|card| {
                let style = format!(
                    "position: absolute; left: {}px; top: {}px; width: {}px; z-index: 1;",
                    card.x as i64, card.y as i64, 280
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
                                    <span class="entity-field-key">{key}</span>
                                    <span class="entity-field-value">{value}</span>
                                </div>
                            }
                        }).collect_view()}
                    </div>
                }
            }).collect_view()}
            </div> <!-- entity-content-wrapper -->
        </div>
    }
}

#[derive(Clone)]
struct EntityCard {
    x: f64,
    y: f64,
    title: String,
    fields: Vec<(String, String)>,
}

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

const PADDING_VAL: f64 = 40.0;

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
    
    // Second pass: position cards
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
    
    let root_width = subtree_width(value);
    traverse(value, "root", root_width / 2.0, PADDING, &mut cards, &mut connections);
    
    // Compute actual bounding box from all card positions
    let mut max_x = 0.0;
    let mut max_y = 0.0;
    for card in &cards {
        let card_h = card_height_from_fields(&card.fields);
        let card_right = card.x + CARD_WIDTH;
        let card_bottom = card.y + card_h;
        if card_right > max_x { max_x = card_right; }
        if card_bottom > max_y { max_y = card_bottom; }
    }
    for conn in &connections {
        if conn.x2 + CARD_WIDTH / 2.0 > max_x { max_x = conn.x2 + CARD_WIDTH / 2.0; }
        if conn.y2 > max_y { max_y = conn.y2; }
    }
    let total_width = max_x + PADDING * 2.0;
    let total_height = max_y + PADDING * 2.0;
    
    (cards, connections, total_width.max(400.0), total_height.max(300.0))
}

/// Rendered card geometry — must stay in sync with the .entity-card* rules in
/// src/styles/app.css: 36px header + 8px header margin, 44px per field,
/// 28px card chrome (12px padding * 2 + 2px border * 2), 280px width.
pub const CARD_WIDTH_CONST: f64 = 280.0;
const CARD_HEADER_HEIGHT_CONST: f64 = 36.0 + 8.0;
const FIELD_HEIGHT_CONST: f64 = 44.0;
const CARD_CHROME_CONST: f64 = 28.0;

/// Height of a rendered entity card with the given number of field rows
fn entity_card_height(field_count: f64) -> f64 {
    let fields = if field_count < 1.0 { 1.0 } else { field_count };
    CARD_CHROME_CONST + CARD_HEADER_HEIGHT_CONST + fields * FIELD_HEIGHT_CONST
}

fn card_height_from_fields(fields: &[(String, String)]) -> f64 {
    entity_card_height(fields.len() as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Cards rendered as absolutely-positioned 280px-wide boxes must never
    /// overlap: layout heights have to match the CSS-rendered card heights
    /// (36px header + 8px margin, 44px per field, 28px chrome).
    fn assert_no_overlap(cards: &[EntityCard]) {
        let eps = 0.5;
        for i in 0..cards.len() {
            for j in (i + 1)..cards.len() {
                let a = &cards[i];
                let b = &cards[j];
                let a_h = card_height_from_fields(&a.fields);
                let b_h = card_height_from_fields(&b.fields);
                let overlap_x = a.x + CARD_WIDTH_CONST - eps > b.x && b.x + CARD_WIDTH_CONST - eps > a.x;
                let overlap_y = a.y + a_h - eps > b.y && b.y + b_h - eps > a.y;
                assert!(
                    !(overlap_x && overlap_y),
                    "cards '{}' [{}..{} x {}..{}] and '{}' [{}..{} x {}..{}] overlap",
                    a.title, a.x, a.x + CARD_WIDTH_CONST, a.y, a.y + a_h,
                    b.title, b.x, b.x + CARD_WIDTH_CONST, b.y, b.y + b_h,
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
        // 28 chrome + 44 header(+margin) + n * 44 fields
        let fields = vec![("k1".to_string(), "v1".to_string())];
        assert_eq!(card_height_from_fields(&fields), 28.0 + 44.0 + 44.0);
        assert_eq!(entity_card_height(0.0), 28.0 + 44.0 + 44.0);
        assert_eq!(entity_card_height(3.0), 28.0 + 44.0 + 3.0 * 44.0);
    }
}

