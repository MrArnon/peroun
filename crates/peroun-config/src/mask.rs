//! Values that look like secrets, hidden before they reach the webview.

use serde_json::{Map, Value};

pub use peroun_cli::mcp::MASK;
use peroun_cli::mcp::{is_secret_name, is_secret_value, redact_args};

use crate::Doc;
use crate::document::{Kind, Node};

fn mask_string(text: &str) -> String {
    if is_secret_value(text) {
        MASK.to_string()
    } else {
        mask_words(text)
    }
}

pub fn mask(value: &Value) -> Value {
    masked(value, true)
}

/// `top` is true for the top level, whose `env` members are masked whole by a secret name.
fn masked(value: &Value, top: bool) -> Value {
    match value {
        Value::String(text) => Value::String(mask_string(text)),
        Value::Array(items) => Value::Array(items.iter().map(|v| masked(v, false)).collect()),
        Value::Object(map) => {
            let mut out = Map::new();
            for (k, v) in map {
                let shown = match v {
                    Value::Object(env) if top && k == "env" => {
                        let mut vars = Map::new();
                        for (name, v) in env {
                            let v = match is_secret_name(name) {
                                true => Value::from(MASK),
                                false => masked(v, false),
                            };
                            vars.insert(masked_key(name, &vars), v);
                        }
                        Value::Object(vars)
                    }
                    _ => masked(v, false),
                };
                out.insert(masked_key(k, &out), shown);
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}

/// A key that looks like a secret becomes `MASK`; any key is numbered when its name is taken.
fn masked_key(key: &str, taken: &Map<String, Value>) -> String {
    let base = if is_secret_value(key) { MASK } else { key };
    let mut n = 1;
    let mut shown = base.to_string();
    while taken.contains_key(&shown) {
        n += 1;
        shown = format!("{base} {n}");
    }
    shown
}

/// The text with every string that masking changes, and every secret-named `env` value, written
/// in its masked form.
pub fn masked_text(doc: &Doc) -> String {
    let text = doc.text();
    let mut changes = Vec::new();
    collect(text, doc.root(), true, &mut changes);
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (start, end, with) in changes {
        out.push_str(&text[at..start]);
        out.push_str(&with);
        at = end;
    }
    out.push_str(&text[at..]);
    out
}

fn collect(text: &str, node: &Node, top: bool, out: &mut Vec<(usize, usize, String)>) {
    let whole = || Value::from(MASK).to_string();
    match &node.kind {
        Kind::Text => {
            let Ok(value) = serde_json::from_str::<String>(&text[node.start..node.end]) else {
                out.push((node.start, node.end, whole()));
                return;
            };
            let shown = mask_string(&value);
            if shown != value {
                out.push((node.start, node.end, Value::String(shown).to_string()));
            }
        }
        Kind::Object(members) => {
            for m in members {
                if is_secret_value(&m.key) {
                    out.push((m.key_start, string_end(text, m.key_start), whole()));
                }
                match &m.value.kind {
                    Kind::Object(env) if top && m.key == "env" => {
                        for var in env {
                            if is_secret_value(&var.key) {
                                out.push((var.key_start, string_end(text, var.key_start), whole()));
                            }
                            if is_secret_name(&var.key) {
                                out.push((var.value.start, var.value.end, whole()));
                            } else {
                                collect(text, &var.value, false, out);
                            }
                        }
                    }
                    _ => collect(text, &m.value, false, out),
                }
            }
        }
        Kind::List(items) => {
            for item in items {
                collect(text, item, false, out);
            }
        }
        Kind::Other => {}
    }
}

/// The byte after the JSON string that starts at `start`.
fn string_end(text: &str, start: usize) -> usize {
    let bytes = text.as_bytes();
    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'"' => return i + 1,
            _ => i += 1,
        }
    }
    text.len()
}

/// Plan 3's word rule over the whitespace-separated words, the whitespace kept as it was.
pub fn mask_words(text: &str) -> String {
    let mut runs: Vec<(bool, &str)> = Vec::new();
    let mut start = 0;
    let mut space = None;
    for (i, c) in text.char_indices() {
        let now = c.is_whitespace();
        if space.is_some_and(|s| s != now) {
            runs.push((space == Some(true), &text[start..i]));
            start = i;
        }
        space = Some(now);
    }
    if let Some(s) = space {
        runs.push((s, &text[start..]));
    }
    let words: Vec<String> = runs
        .iter()
        .filter(|(space, _)| !space)
        .map(|(_, w)| w.to_string())
        .collect();
    let shown = redact_args(&words);
    if shown.len() != words.len() {
        return MASK.to_string();
    }
    let mut shown = shown.into_iter();
    runs.into_iter()
        .map(|(space, run)| match space {
            true => run.to_string(),
            false => shown.next().unwrap_or_else(|| MASK.to_string()),
        })
        .collect()
}

pub fn is_masked(value: &Value) -> bool {
    match value {
        Value::String(text) => text.contains(MASK),
        Value::Array(items) => items.iter().any(is_masked),
        Value::Object(map) => map.iter().any(|(k, v)| k.contains(MASK) || is_masked(v)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const USER_URL: &str = "https://sample-user:fake-pass-000@example.test/repo";

    #[test]
    fn secret_named_env_values_of_any_type_are_masked() {
        let text = r#"{ "env": { "API_TOKEN": 12345, "SECRET_LIST": ["fake-a"], "PATH": 7 } }"#;
        let value: Value = serde_json::from_str(text).unwrap();
        let shown = mask(&value);
        assert_eq!(shown["env"]["API_TOKEN"], json!(MASK));
        assert_eq!(shown["env"]["SECRET_LIST"], json!(MASK));
        assert_eq!(shown["env"]["PATH"], json!(7));
        let doc = crate::document::parse(text).unwrap();
        let masked = masked_text(&doc);
        assert!(
            !masked.contains("12345") && !masked.contains("fake-a"),
            "{masked}"
        );
        assert!(masked.contains("\"PATH\": 7"));
    }

    #[test]
    fn secret_looking_keys_are_masked() {
        let text =
            format!(r#"{{ "marketplaces": {{ "{USER_URL}": {{ "on": true }}, "plain": 1 }} }}"#);
        let value: Value = serde_json::from_str(&text).unwrap();
        let shown = mask(&value);
        assert!(!shown.to_string().contains("fake-pass-000"));
        assert!(is_masked(&shown));
        assert_eq!(shown["marketplaces"]["plain"], json!(1));
        let masked = masked_text(&crate::document::parse(&text).unwrap());
        assert!(!masked.contains("fake-pass-000"), "{masked}");
        assert!(
            masked.contains(r#""•••": { "on": true }, "plain": 1"#),
            "{masked}"
        );
    }

    #[test]
    fn a_plain_key_never_overwrites_a_masked_one() {
        let text = format!(r#"{{ "{USER_URL}": 1, "•••": 2, "••• 2": 3 }}"#);
        let value: Value = serde_json::from_str(&text).unwrap();
        let shown = mask(&value);
        let values: Vec<&Value> = shown.as_object().unwrap().values().collect();
        assert_eq!(values, [&json!(1), &json!(2), &json!(3)]);
        assert!(!shown.to_string().contains("fake-pass-000"));
    }
}
