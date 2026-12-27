//! Values that look like secrets, hidden before they reach the webview.

use serde_json::Value;

pub use peroun_cli::mcp::MASK;
use peroun_cli::mcp::{is_secret_name, is_secret_value, redact_args};

use crate::Doc;
use crate::document::{Kind, Node};

/// One string's masked form; `env_name` is the name when it is a member of the top-level `env`.
fn mask_string(text: &str, env_name: Option<&str>) -> String {
    if env_name.is_some_and(is_secret_name) || is_secret_value(text) {
        MASK.to_string()
    } else {
        mask_words(text)
    }
}

pub fn mask(value: &Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, v)| match (key.as_str(), v) {
                    ("env", Value::Object(env)) => {
                        let env = env
                            .iter()
                            .map(|(name, v)| (name.clone(), masked(v, Some(name))))
                            .collect();
                        (key.clone(), Value::Object(env))
                    }
                    _ => (key.clone(), masked(v, None)),
                })
                .collect(),
        ),
        other => masked(other, None),
    }
}

fn masked(value: &Value, env_name: Option<&str>) -> Value {
    match value {
        Value::String(text) => Value::String(mask_string(text, env_name)),
        Value::Array(items) => Value::Array(items.iter().map(|v| masked(v, None)).collect()),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), masked(v, None)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The text with every string value that masking changes written in its masked form.
pub fn masked_text(doc: &Doc) -> String {
    let text = doc.text();
    let mut changes = Vec::new();
    if let Kind::Object(members) = &doc.root().kind {
        for member in members {
            match &member.value.kind {
                Kind::Object(env) if member.key == "env" => {
                    for var in env {
                        collect(text, &var.value, Some(&var.key), &mut changes);
                    }
                }
                _ => collect(text, &member.value, None, &mut changes),
            }
        }
    }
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

fn collect(text: &str, node: &Node, env_name: Option<&str>, out: &mut Vec<(usize, usize, String)>) {
    match &node.kind {
        Kind::Text => {
            let Ok(value) = serde_json::from_str::<String>(&text[node.start..node.end]) else {
                out.push((node.start, node.end, Value::from(MASK).to_string()));
                return;
            };
            let shown = mask_string(&value, env_name);
            if shown != value {
                out.push((node.start, node.end, Value::String(shown).to_string()));
            }
        }
        Kind::Object(members) => {
            for m in members {
                collect(text, &m.value, None, out);
            }
        }
        Kind::List(items) => {
            for item in items {
                collect(text, item, None, out);
            }
        }
        Kind::Other => {}
    }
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
        Value::Object(map) => map.values().any(is_masked),
        _ => false,
    }
}
