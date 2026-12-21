use std::collections::{HashMap, HashSet};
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

// A tool call or result keeps the id that links them, so results can be placed after their call.
struct Item {
    item: TranscriptItem,
    call_id: Option<String>,
    result_for: Option<String>,
}

impl From<TranscriptItem> for Item {
    fn from(item: TranscriptItem) -> Item {
        Item {
            item,
            call_id: None,
            result_for: None,
        }
    }
}

fn id_of(b: &Value, key: &str) -> Option<String> {
    b.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn push_line(v: &Value, out: &mut Vec<Item>) {
    let ts = timestamp_ms(v);
    match v.get("type").and_then(Value::as_str) {
        Some("user") => {
            if let Some(text) = user_text(v) {
                out.push(TranscriptItem::User { text, ts }.into());
            }
            for b in blocks(v) {
                if b.get("type").and_then(Value::as_str) == Some("tool_result") {
                    out.push(Item {
                        item: TranscriptItem::ToolResult {
                            text: truncate(&result_text(b.get("content")), RESULT_MAX_CHARS),
                            is_error: b.get("is_error").and_then(Value::as_bool) == Some(true),
                        },
                        call_id: None,
                        result_for: id_of(b, "tool_use_id"),
                    });
                }
            }
        }
        Some("assistant") => {
            for b in blocks(v) {
                match b.get("type").and_then(Value::as_str) {
                    Some("text") => {
                        if let Some(text) = b.get("text").and_then(Value::as_str) {
                            out.push(
                                TranscriptItem::Assistant {
                                    text: text.to_owned(),
                                    ts,
                                }
                                .into(),
                            );
                        }
                    }
                    Some("tool_use") => {
                        let name = b.get("name").and_then(Value::as_str).unwrap_or_default();
                        let summary = b
                            .get("input")
                            .map_or_else(String::new, |i| summarize(name, i));
                        out.push(Item {
                            item: TranscriptItem::ToolCall {
                                name: name.to_owned(),
                                summary,
                                ts,
                            },
                            call_id: id_of(b, "id"),
                            result_for: None,
                        });
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

// Parallel tool calls are followed by their results in completion order, so each result is moved
// to directly after the call it answers. Results without a matching call stay where they were.
fn pair_results(items: Vec<Item>) -> Vec<TranscriptItem> {
    let call_ids: HashSet<&str> = items.iter().filter_map(|i| i.call_id.as_deref()).collect();
    let mut paired: HashMap<String, usize> = HashMap::new();
    for (pos, it) in items.iter().enumerate() {
        if let Some(id) = it.result_for.as_deref()
            && call_ids.contains(id)
        {
            paired.entry(id.to_owned()).or_insert(pos);
        }
    }
    let moved: HashSet<usize> = paired.values().copied().collect();
    let mut slots: Vec<Option<TranscriptItem>> = items.iter().map(|_| None).collect();
    let mut order = Vec::with_capacity(items.len());
    for (pos, it) in items.into_iter().enumerate() {
        let follower = it.call_id.as_deref().and_then(|id| paired.remove(id));
        slots[pos] = Some(it.item);
        if !moved.contains(&pos) {
            order.push(pos);
        }
        if let Some(result) = follower {
            order.push(result);
        }
    }
    order
        .into_iter()
        .filter_map(|pos| slots[pos].take())
        .collect()
}

pub fn read_transcript(path: &Path) -> io::Result<Vec<TranscriptItem>> {
    let bytes = fs::read(path)?;
    // A last line without a newline may still be being written.
    let complete = match bytes.iter().rposition(|b| *b == b'\n') {
        Some(end) => &bytes[..end],
        None => &[][..],
    };
    let mut out = Vec::new();
    for raw in complete.split(|b| *b == b'\n') {
        let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
        if raw.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        match serde_json::from_slice::<Value>(raw) {
            Ok(v) if v.is_object() => push_line(&v, &mut out),
            _ => out.push(TranscriptItem::Malformed.into()),
        }
    }
    Ok(pair_results(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read(lines: &[Value], tail: &str) -> Vec<TranscriptItem> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.jsonl");
        let mut text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        text.push_str(tail);
        fs::write(&path, text).unwrap();
        read_transcript(&path).unwrap()
    }

    fn call(id: &str, cmd: &str) -> Value {
        json!({"type":"tool_use","id":id,"name":"Bash","input":{"command":cmd}})
    }

    fn result(id: &str, text: &str) -> Value {
        json!({"type":"user","message":{"content":[
            {"type":"tool_result","tool_use_id":id,"content":text}
        ]}})
    }

    fn called(cmd: &str) -> TranscriptItem {
        TranscriptItem::ToolCall {
            name: "Bash".into(),
            summary: cmd.into(),
            ts: None,
        }
    }

    fn output(text: &str) -> TranscriptItem {
        TranscriptItem::ToolResult {
            text: text.into(),
            is_error: false,
        }
    }

    #[test]
    fn parallel_results_follow_their_own_calls() {
        let items = read(
            &[
                json!({"type":"assistant","message":{"content":[call("a", "ls a"), call("b", "ls b")]}}),
                result("b", "out b"),
                result("a", "out a"),
            ],
            "",
        );
        assert_eq!(
            items,
            [
                called("ls a"),
                output("out a"),
                called("ls b"),
                output("out b")
            ]
        );
    }

    #[test]
    fn unmatched_results_stay_in_place() {
        let items = read(
            &[
                result("orphan", "lost"),
                json!({"type":"assistant","message":{"content":[call("a", "ls a")]}}),
                json!({"type":"user","message":{"content":[
                    {"type":"tool_result","content":"no id"},
                    {"type":"tool_result","tool_use_id":"a","content":"out a"},
                    {"type":"tool_result","tool_use_id":"a","content":"again"}
                ]}}),
            ],
            "",
        );
        assert_eq!(
            items,
            [
                output("lost"),
                called("ls a"),
                output("out a"),
                output("no id"),
                output("again"),
            ]
        );
    }

    #[test]
    fn trailing_partial_line_is_skipped() {
        let first = json!({"type":"user","message":{"content":"first"}});
        let items = read(std::slice::from_ref(&first), "{\"type\":\"user\",\"mess");
        assert_eq!(
            items,
            [TranscriptItem::User {
                text: "first".into(),
                ts: None
            }]
        );
        assert!(read(&[], &first.to_string()).is_empty());
    }
}
