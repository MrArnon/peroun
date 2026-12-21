use simargl_index::{Entry, EntryKind, ParsedLine, parse_line};

fn entry(line: &str) -> Entry {
    match parse_line(line.as_bytes()) {
        ParsedLine::Entry(e) => e,
        other => panic!("expected Entry, got {other:?}"),
    }
}

#[test]
fn user_string_content() {
    let e = entry(
        r#"{"type":"user","sessionId":"s1","cwd":"/work/proj","gitBranch":"feat/x","message":{"role":"user","content":"hello there"}}"#,
    );
    assert_eq!(e.kind, EntryKind::User);
    assert_eq!(e.user_text.as_deref(), Some("hello there"));
    assert_eq!(e.session_id.as_deref(), Some("s1"));
    assert_eq!(e.cwd.as_deref(), Some("/work/proj"));
    assert_eq!(e.git_branch.as_deref(), Some("feat/x"));
    assert_eq!(e.ai_title, None);
    assert_eq!(e.model, None);
    assert_eq!(e.input_tokens, 0);
    assert_eq!(e.output_tokens, 0);
    assert!(e.tool_files.is_empty());
}

#[test]
fn user_text_blocks_joined() {
    let e = entry(
        r#"{"type":"user","message":{"content":[{"type":"text","text":"first"},{"type":"image","source":{}},{"type":"text","text":"second"}]}}"#,
    );
    assert_eq!(e.user_text.as_deref(), Some("first\nsecond"));
}

#[test]
fn tool_result_only_user_has_no_text() {
    let e = entry(
        r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":"output"}]}}"#,
    );
    assert_eq!(e.kind, EntryKind::User);
    assert_eq!(e.user_text, None);
}

#[test]
fn meta_and_command_prompts_have_no_text() {
    let meta = entry(r#"{"type":"user","isMeta":true,"message":{"content":"caveat text"}}"#);
    assert_eq!(meta.user_text, None);

    let cmd =
        entry(r#"{"type":"user","message":{"content":"<command-name>/clear</command-name>"}}"#);
    assert_eq!(cmd.user_text, None);

    let local = entry(
        r#"{"type":"user","message":{"content":"<local-command-stdout>ok</local-command-stdout>"}}"#,
    );
    assert_eq!(local.user_text, None);

    let blocks = entry(
        r#"{"type":"user","message":{"content":[{"type":"text","text":"<command-message>x</command-message>"}]}}"#,
    );
    assert_eq!(blocks.user_text, None);
}

#[test]
fn assistant_model_tokens_and_files() {
    let e = entry(
        r#"{"type":"assistant","message":{"model":"model-x","usage":{"input_tokens":120,"output_tokens":45},"content":[{"type":"text","text":"ok"},{"type":"tool_use","id":"a","name":"Read","input":{"file_path":"/w/a.rs"}},{"type":"tool_use","id":"b","name":"NotebookEdit","input":{"notebook_path":"/w/n.ipynb"}},{"type":"tool_use","id":"c","name":"Grep","input":{"path":"/w/dir"}},{"type":"tool_use","id":"d","name":"Read","input":{"file_path":"/w/a.rs"}},{"type":"tool_use","id":"e","name":"Bash","input":{"command":"ls"}},{"type":"tool_use","id":"f","name":"Odd","input":{"file_path":42}}]}}"#,
    );
    assert_eq!(e.kind, EntryKind::Assistant);
    assert_eq!(e.model.as_deref(), Some("model-x"));
    assert_eq!(e.input_tokens, 120);
    assert_eq!(e.output_tokens, 45);
    assert_eq!(
        e.tool_files,
        vec!["/w/a.rs", "/w/n.ipynb", "/w/dir", "/w/a.rs"]
    );
    assert_eq!(e.user_text, None);
}

#[test]
fn missing_usage_is_zero() {
    let e = entry(r#"{"type":"assistant","message":{"model":"model-x","content":[]}}"#);
    assert_eq!(e.input_tokens, 0);
    assert_eq!(e.output_tokens, 0);
    assert_eq!(e.model.as_deref(), Some("model-x"));

    let partial =
        entry(r#"{"type":"assistant","message":{"usage":{"output_tokens":7},"content":[]}}"#);
    assert_eq!(partial.input_tokens, 0);
    assert_eq!(partial.output_tokens, 7);
}

#[test]
fn ai_title_line() {
    let e = entry(r#"{"type":"ai-title","sessionId":"s9","aiTitle":"Fix the parser"}"#);
    assert_eq!(e.kind, EntryKind::AiTitle);
    assert_eq!(e.ai_title.as_deref(), Some("Fix the parser"));
    assert_eq!(e.session_id.as_deref(), Some("s9"));
    assert_eq!(e.user_text, None);
}

#[test]
fn unknown_type_is_other_with_common_fields() {
    let e = entry(
        r#"{"type":"summary","sessionId":"s2","timestamp":"2026-12-21T10:00:00.000Z","cwd":"/c","gitBranch":"main","aiTitle":"ignored","message":{"content":"ignored"}}"#,
    );
    assert_eq!(e.kind, EntryKind::Other);
    assert_eq!(e.session_id.as_deref(), Some("s2"));
    assert_eq!(e.timestamp_ms, Some(1797847200000));
    assert_eq!(e.cwd.as_deref(), Some("/c"));
    assert_eq!(e.git_branch.as_deref(), Some("main"));
    assert_eq!(e.user_text, None);
    assert_eq!(e.ai_title, None);
}

#[test]
fn timestamp_rfc3339_to_ms() {
    let e = entry(
        r#"{"type":"user","timestamp":"2026-12-21T10:00:00.000Z","message":{"content":"x"}}"#,
    );
    assert_eq!(e.timestamp_ms, Some(1797847200000));

    let missing = entry(r#"{"type":"user","message":{"content":"x"}}"#);
    assert_eq!(missing.timestamp_ms, None);

    let bad = entry(r#"{"type":"user","timestamp":"yesterday","message":{"content":"x"}}"#);
    assert_eq!(bad.timestamp_ms, None);
}

#[test]
fn crlf_is_tolerated() {
    let e = match parse_line(b"{\"type\":\"user\",\"message\":{\"content\":\"hi\"}}\r") {
        ParsedLine::Entry(e) => e,
        other => panic!("expected Entry, got {other:?}"),
    };
    assert_eq!(e.user_text.as_deref(), Some("hi"));
    assert_eq!(parse_line(b"\r"), ParsedLine::Ignored);
}

#[test]
fn blank_is_ignored() {
    assert_eq!(parse_line(b""), ParsedLine::Ignored);
    assert_eq!(parse_line(b"   \t "), ParsedLine::Ignored);
}

#[test]
fn broken_json_is_malformed() {
    assert_eq!(parse_line(b"{\"type\":\"user\""), ParsedLine::Malformed);
    assert_eq!(parse_line(b"not json"), ParsedLine::Malformed);
}

#[test]
fn invalid_utf8_is_malformed() {
    assert_eq!(
        parse_line(b"{\"type\":\"user\",\"cwd\":\"\xff\xfe\"}"),
        ParsedLine::Malformed
    );
}

#[test]
fn json_array_is_malformed() {
    assert_eq!(parse_line(b"[1,2,3]"), ParsedLine::Malformed);
    assert_eq!(parse_line(b"\"text\""), ParsedLine::Malformed);
}
