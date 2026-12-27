//! Values that look like secrets, hidden before they reach the webview.

use serde_json::Value;

pub use peroun_cli::mcp::MASK;

use crate::Doc;

pub fn mask(value: &Value) -> Value {
    match value {
        Value::String(_) => Value::String(MASK.to_string()),
        Value::Array(items) => Value::Array(items.iter().map(mask).collect()),
        Value::Object(map) => {
            Value::Object(map.iter().map(|(k, v)| (k.clone(), mask(v))).collect())
        }
        other => other.clone(),
    }
}

pub fn masked_text(_doc: &Doc) -> String {
    MASK.to_string()
}

pub fn mask_words(_text: &str) -> String {
    MASK.to_string()
}

pub fn is_masked(_value: &Value) -> bool {
    true
}
