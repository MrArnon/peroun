use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};
use simargl_index::{TranscriptItem, read_transcript};
use tempfile::TempDir;

fn write_lines(lines: &[String]) -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("s.jsonl");
    fs::write(&path, lines.join("\n") + "\n").unwrap();
    (dir, path)
}

fn line(v: Value) -> String {
    v.to_string()
}

fn assistant(ts: &str, blocks: Value) -> String {
    line(json!({"type":"assistant","timestamp":ts,"message":{"content":blocks}}))
}

fn tool_call_summary(name: &str, input: Value) -> String {
    let (_d, p) = write_lines(&[assistant(
        "2026-03-01T10:00:00Z",
        json!([{"type":"tool_use","id":"t1","name":name,"input":input}]),
    )]);
    match read_transcript(&p).unwrap().as_slice() {
        [
            TranscriptItem::ToolCall {
                name: n, summary, ..
            },
        ] => {
            assert_eq!(n, name);
            summary.clone()
        }
        other => panic!("unexpected items: {other:?}"),
    }
}

#[test]
fn maps_user_assistant_tool_items() {
    let (_d, p) = write_lines(&[
        line(
            json!({"type":"user","timestamp":"2026-03-01T10:00:00Z","message":{"content":"hello there"}}),
        ),
        assistant(
            "2026-03-01T10:00:05Z",
            json!([
                {"type":"text","text":"I will read it"},
                {"type":"tool_use","id":"t1","name":"Read","input":{"file_path":"/tmp/a.txt"}}
            ]),
        ),
        line(
            json!({"type":"user","timestamp":"2026-03-01T10:00:06Z","message":{"content":[
                {"type":"tool_result","tool_use_id":"t1","content":"file body","is_error":true}
            ]}}),
        ),
        assistant(
            "2026-03-01T10:00:09Z",
            json!([{"type":"text","text":"done"}]),
        ),
    ]);
    let items = read_transcript(&p).unwrap();
    assert_eq!(
        items,
        vec![
            TranscriptItem::User {
                text: "hello there".into(),
                ts: Some(1_772_359_200_000)
            },
            TranscriptItem::Assistant {
                text: "I will read it".into(),
                ts: Some(1_772_359_205_000)
            },
            TranscriptItem::ToolCall {
                name: "Read".into(),
                summary: "/tmp/a.txt".into(),
                ts: Some(1_772_359_205_000)
            },
            TranscriptItem::ToolResult {
                text: "file body".into(),
                is_error: true
            },
            TranscriptItem::Assistant {
                text: "done".into(),
                ts: Some(1_772_359_209_000)
            },
        ]
    );
}

#[test]
fn tool_summaries_by_tool() {
    for name in ["Read", "Edit", "Write"] {
        assert_eq!(
            tool_call_summary(name, json!({"content":"zzz","file_path":"/src/main.rs"})),
            "/src/main.rs"
        );
    }
    assert_eq!(
        tool_call_summary("Bash", json!({"command":"ls -la\necho second"})),
        "ls -la"
    );
    let long = "x".repeat(500);
    assert_eq!(
        tool_call_summary("Bash", json!({"command": long})),
        "x".repeat(200)
    );
    assert_eq!(
        tool_call_summary("Grep", json!({"limit": 5, "pattern":"needle","path":"/p"})),
        "needle"
    );
}

#[test]
fn tool_result_truncated_4000() {
    let big = "é".repeat(5000);
    let (_d, p) = write_lines(&[
        line(
            json!({"type":"user","timestamp":"2026-03-01T10:00:06Z","message":{"content":[
                {"type":"tool_result","tool_use_id":"t1","content":big}
            ]}}),
        ),
        line(
            json!({"type":"user","timestamp":"2026-03-01T10:00:07Z","message":{"content":[
                {"type":"tool_result","tool_use_id":"t2","content":[{"type":"text","text":"y".repeat(4000)}]}
            ]}}),
        ),
    ]);
    let items = read_transcript(&p).unwrap();
    assert_eq!(
        items,
        vec![
            TranscriptItem::ToolResult {
                text: "é".repeat(4000),
                is_error: false
            },
            TranscriptItem::ToolResult {
                text: "y".repeat(4000),
                is_error: false
            },
        ]
    );
}

#[test]
fn other_types_skipped() {
    let (_d, p) = write_lines(&[
        line(json!({"type":"summary","summary":"a summary"})),
        line(json!({"type":"system","timestamp":"2026-03-01T10:00:00Z","content":"sys"})),
        line(json!({"type":"file-history-snapshot","snapshot":{}})),
        line(
            json!({"type":"user","isMeta":true,"timestamp":"2026-03-01T10:00:01Z","message":{"content":"meta"}}),
        ),
        line(
            json!({"type":"user","timestamp":"2026-03-01T10:00:02Z","message":{"content":"<command-name>/clear</command-name>"}}),
        ),
        line(
            json!({"type":"user","timestamp":"2026-03-01T10:00:03Z","message":{"content":"<local-command-stdout>x</local-command-stdout>"}}),
        ),
        line(
            json!({"type":"user","timestamp":"2026-03-01T10:00:04Z","message":{"content":"kept"}}),
        ),
    ]);
    assert_eq!(
        read_transcript(&p).unwrap(),
        vec![TranscriptItem::User {
            text: "kept".into(),
            ts: Some(1_772_359_204_000)
        }]
    );
}

#[test]
fn malformed_line_item() {
    let (_d, p) = write_lines(&[
        line(
            json!({"type":"user","timestamp":"2026-03-01T10:00:00Z","message":{"content":"first"}}),
        ),
        "{not json".to_string(),
        line(
            json!({"type":"user","timestamp":"2026-03-01T10:00:01Z","message":{"content":"last"}}),
        ),
    ]);
    assert_eq!(
        read_transcript(&p).unwrap(),
        vec![
            TranscriptItem::User {
                text: "first".into(),
                ts: Some(1_772_359_200_000)
            },
            TranscriptItem::Malformed,
            TranscriptItem::User {
                text: "last".into(),
                ts: Some(1_772_359_201_000)
            },
        ]
    );
}
