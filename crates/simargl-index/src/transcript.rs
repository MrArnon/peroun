use std::fs;
use std::io;
use std::path::Path;

use serde::Serialize;
use serde_json::Value;

use crate::parse::{timestamp_ms, user_text};

const RESULT_MAX_CHARS: usize = 4000;
const COMMAND_MAX_CHARS: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TranscriptItem {
    User {
        text: String,
        ts: Option<i64>,
    },
    Assistant {
        text: String,
        ts: Option<i64>,
    },
    ToolCall {
        name: String,
        summary: String,
        ts: Option<i64>,
    },
    #[serde(rename_all = "camelCase")]
    ToolResult {
        text: String,
        is_error: bool,
    },
    Malformed,
}

fn truncate(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

fn first_line(s: &str) -> Option<String> {
    s.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(|l| truncate(l, COMMAND_MAX_CHARS))
}

fn summarize(name: &str, input: &Value) -> String {
    let str_of = |k: &str| input.get(k).and_then(Value::as_str);
    match name {
        "Read" | "Edit" | "Write" => str_of("file_path").map(str::to_owned),
        "Bash" => str_of("command").and_then(first_line),
        _ => None,
    }
    .or_else(|| {
        input
            .as_object()
            .and_then(|o| o.values().filter_map(Value::as_str).find_map(first_line))
    })
    .unwrap_or_default()
}

fn result_text(content: Option<&Value>) -> String {
    match content {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(blocks)) => blocks
            .iter()
            .filter_map(|b| b.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

fn blocks(v: &Value) -> &[Value] {
    v.get("message")
        .and_then(|m| m.get("content"))
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn push_line(v: &Value, out: &mut Vec<TranscriptItem>) {
    let ts = timestamp_ms(v);
    match v.get("type").and_then(Value::as_str) {
        Some("user") => {
            if let Some(text) = user_text(v) {
                out.push(TranscriptItem::User { text, ts });
            }
            for b in blocks(v) {
                if b.get("type").and_then(Value::as_str) == Some("tool_result") {
                    out.push(TranscriptItem::ToolResult {
                        text: truncate(&result_text(b.get("content")), RESULT_MAX_CHARS),
                        is_error: b.get("is_error").and_then(Value::as_bool) == Some(true),
                    });
                }
            }
        }
        Some("assistant") => {
            for b in blocks(v) {
                match b.get("type").and_then(Value::as_str) {
                    Some("text") => {
                        if let Some(text) = b.get("text").and_then(Value::as_str) {
                            out.push(TranscriptItem::Assistant {
                                text: text.to_owned(),
                                ts,
                            });
                        }
                    }
                    Some("tool_use") => {
                        let name = b.get("name").and_then(Value::as_str).unwrap_or_default();
                        let summary = b
                            .get("input")
                            .map_or_else(String::new, |i| summarize(name, i));
                        out.push(TranscriptItem::ToolCall {
                            name: name.to_owned(),
                            summary,
                            ts,
                        });
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

pub fn read_transcript(path: &Path) -> io::Result<Vec<TranscriptItem>> {
    let bytes = fs::read(path)?;
    let mut out = Vec::new();
    for raw in bytes.split(|b| *b == b'\n') {
        let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
        if raw.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        match serde_json::from_slice::<Value>(raw) {
            Ok(v) if v.is_object() => push_line(&v, &mut out),
            _ => out.push(TranscriptItem::Malformed),
        }
    }
    Ok(out)
}
