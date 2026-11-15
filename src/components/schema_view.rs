use leptos::prelude::*;
use serde_json::Value;

#[component]
pub fn SchemaView(value: Value) -> impl IntoView {
    let schema = infer_schema(&value);
    
    view! {
        <div class="schema-view">
            <SchemaNode schema=schema depth=0 />
        </div>
    }
}

#[derive(Clone)]
enum SchemaType {
    Object(Vec<(String, SchemaType)>),
    Array(Box<SchemaType>),
    String,
    Number,
    Boolean,
    Null,
}

fn infer_schema(value: &Value) -> SchemaType {
    match value {
        Value::Object(map) => {
            let fields: Vec<(String, SchemaType)> = map
                .iter()
                .map(|(k, v)| (k.clone(), infer_schema(v)))
                .collect();
            SchemaType::Object(fields)
        }
        Value::Array(arr) => {
            if arr.is_empty() {
                SchemaType::Array(Box::new(SchemaType::Null))
            } else {
                let elem_schema = infer_schema(&arr[0]);
                SchemaType::Array(Box::new(elem_schema))
            }
        }
        Value::String(_) => SchemaType::String,
        Value::Number(_) => SchemaType::Number,
        Value::Bool(_) => SchemaType::Boolean,
        Value::Null => SchemaType::Null,
    }
}

#[component]
fn SchemaNode(schema: SchemaType, depth: usize) -> AnyView {
    match schema {
        SchemaType::Object(fields) => {
            view! {
                <div>
                    <div class="schema-node">
                        <span class="schema-type type-object">"object"</span>
                        <span>"{" </span>
                        <span>{fields.len()} fields</span>
                        <span>" }"</span>
                    </div>
                    {fields.into_iter().map(|(name, field_type)| {
                        view! {
                            <div class="schema-node">
                                <span class="schema-key">{name}</span>
                                <span>":"</span>
                                <SchemaNode schema=field_type depth=depth + 1 />
                            </div>
                        }
                    }).collect_view()}
                </div>
            }.into_any()
        }
        SchemaType::Array(elem_type) => {
            view! {
                <div>
                    <div class="schema-node">
                        <span class="schema-type type-array">"array"</span>
                        <span>"["</span>
                        <SchemaNode schema=*elem_type depth=depth + 1 />
                        <span>"]"</span>
                    </div>
                </div>
            }.into_any()
        }
        SchemaType::String => {
            view! {
                <span class="schema-type type-string">"string"</span>
            }.into_any()
        }
        SchemaType::Number => {
            view! {
                <span class="schema-type type-number">"number"</span>
            }.into_any()
        }
        SchemaType::Boolean => {
            view! {
                <span class="schema-type type-boolean">"boolean"</span>
            }.into_any()
        }
        SchemaType::Null => {
            view! {
                <span class="schema-type type-null">"null"</span>
            }.into_any()
        }
    }
}
