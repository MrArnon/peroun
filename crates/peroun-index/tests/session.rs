use peroun_index::{Accumulator, Entry, EntryKind, ParsedLine, SessionMeta};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn blank(kind: EntryKind) -> Entry {
    Entry {
        kind,
        session_id: Some("s1".to_string()),
        timestamp_ms: None,
        cwd: None,
        git_branch: None,
        user_text: None,
        ai_title: None,
        model: None,
        input_tokens: 0,
        output_tokens: 0,
        tool_files: Vec::new(),
    }
}

fn line(e: Entry) -> ParsedLine {
    ParsedLine::Entry(e)
}

fn user(text: &str) -> ParsedLine {
    let mut e = blank(EntryKind::User);
    e.user_text = Some(text.to_string());
    line(e)
}

fn title(t: &str) -> ParsedLine {
    let mut e = blank(EntryKind::AiTitle);
    e.ai_title = Some(t.to_string());
    line(e)
}

fn acc() -> Accumulator {
    Accumulator::new("s1".to_string(), None, PathBuf::from("a.jsonl"))
}

#[test]
fn title_prefers_latest_ai_title() {
    let mut a = acc();
    a.apply(&user("hello there"));
    a.apply(&title("First title"));
    a.apply(&title("Second title"));
    let m = a.meta();
    assert_eq!(m.title, "Second title");
    assert_eq!(m.first_prompt.as_deref(), Some("hello there"));
    assert_eq!(m.agent, "claude-code");
    assert_eq!(m.id, "s1");
    assert_eq!(m.file, PathBuf::from("a.jsonl"));
}

#[test]
fn title_falls_back_to_first_prompt_truncated_120() {
    let mut a = acc();
    let long = "a".repeat(200);
    a.apply(&user(&long));
    a.apply(&user("second prompt"));
    let m = a.meta();
    let expected = format!("{}…", "a".repeat(120));
    assert_eq!(m.title, expected);
    assert_eq!(m.title.chars().count(), 121);
    assert_eq!(m.first_prompt.as_deref(), Some(long.as_str()));

    let mut b = acc();
    let exact = "b".repeat(120);
    b.apply(&user(&exact));
    assert_eq!(b.meta().title, exact);
}

#[test]
fn truncation_respects_multibyte_chars() {
    let mut a = acc();
    let long = "é".repeat(130);
    a.apply(&user(&long));
    let expected = format!("{}…", "é".repeat(120));
    assert_eq!(a.meta().title, expected);
}

#[test]
fn untitled_when_no_prompt() {
    let a = acc();
    let m = a.meta();
    assert_eq!(m.title, "(untitled)");
    assert_eq!(m.first_prompt, None);
    assert_eq!(m.user_messages, 0);
}

#[test]
fn start_end_times_min_max() {
    let mut a = acc();
    for ts in [5000, 1000, 9000, 3000] {
        let mut e = blank(EntryKind::Assistant);
        e.timestamp_ms = Some(ts);
        a.apply(&line(e));
    }
    a.apply(&line(blank(EntryKind::Other)));
    let m = a.meta();
    assert_eq!(m.started_ms, Some(1000));
    assert_eq!(m.updated_ms, Some(9000));
    assert_eq!(acc().meta().started_ms, None);
    assert_eq!(acc().meta().updated_ms, None);
}

#[test]
fn latest_cwd_branch_model_win() {
    let mut a = acc();
    let mut e1 = blank(EntryKind::User);
    e1.cwd = Some("/one".to_string());
    e1.git_branch = Some("main".to_string());
    e1.model = Some("m1".to_string());
    a.apply(&line(e1));
    let mut e2 = blank(EntryKind::Assistant);
    e2.cwd = Some("/two".to_string());
    e2.git_branch = Some("feature".to_string());
    e2.model = Some("m2".to_string());
    a.apply(&line(e2));
    let mut e3 = blank(EntryKind::Assistant);
    e3.cwd = Some(String::new());
    e3.git_branch = None;
    e3.model = Some(String::new());
    a.apply(&line(e3));
    let m = a.meta();
    assert_eq!(m.cwd.as_deref(), Some("/two"));
    assert_eq!(m.git_branch.as_deref(), Some("feature"));
    assert_eq!(m.model.as_deref(), Some("m2"));
}

#[test]
fn tokens_sum_and_files_union() {
    let mut a = acc();
    let mut e1 = blank(EntryKind::Assistant);
    e1.input_tokens = 10;
    e1.output_tokens = 4;
    e1.tool_files = vec!["src/a.rs".to_string(), "src/b.rs".to_string()];
    a.apply(&line(e1));
    let mut e2 = blank(EntryKind::Assistant);
    e2.input_tokens = 5;
    e2.output_tokens = 6;
    e2.tool_files = vec!["src/b.rs".to_string(), "src/c.rs".to_string()];
    a.apply(&line(e2));
    let m = a.meta();
    assert_eq!(m.input_tokens, 15);
    assert_eq!(m.output_tokens, 10);
    let expected: BTreeSet<String> = ["src/a.rs", "src/b.rs", "src/c.rs"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(m.files, expected);
}

#[test]
fn malformed_counted() {
    let mut a = acc();
    a.apply(&ParsedLine::Malformed);
    a.apply(&ParsedLine::Ignored);
    a.apply(&ParsedLine::Malformed);
    let m = a.meta();
    assert_eq!(m.malformed_lines, 2);
    assert_eq!(m.user_messages, 0);
    assert_eq!(m.title, "(untitled)");
}

#[test]
fn take_new_prompts_drains() {
    let mut a = acc();
    a.apply(&user("one"));
    a.apply(&user("two"));
    assert_eq!(
        a.take_new_prompts(),
        vec!["one".to_string(), "two".to_string()]
    );
    assert!(a.take_new_prompts().is_empty());
    a.apply(&user("three"));
    assert_eq!(a.take_new_prompts(), vec!["three".to_string()]);
    assert_eq!(a.meta().user_messages, 3);
}

#[test]
fn resume_from_meta_matches_single_pass() {
    let mut e1 = blank(EntryKind::User);
    e1.user_text = Some("start here".to_string());
    e1.timestamp_ms = Some(2000);
    e1.cwd = Some("/w".to_string());
    let mut e2 = blank(EntryKind::Assistant);
    e2.timestamp_ms = Some(1000);
    e2.model = Some("m1".to_string());
    e2.input_tokens = 7;
    e2.output_tokens = 3;
    e2.tool_files = vec!["x.rs".to_string()];
    let mut e3 = blank(EntryKind::Assistant);
    e3.timestamp_ms = Some(8000);
    e3.input_tokens = 1;
    e3.tool_files = vec!["y.rs".to_string()];
    let lines = vec![
        line(e1),
        line(e2),
        ParsedLine::Malformed,
        title("Named"),
        line(e3),
        user("another"),
    ];

    let mut single = acc();
    for l in &lines {
        single.apply(l);
    }

    let mut first = acc();
    for l in &lines[..3] {
        first.apply(l);
    }
    let snapshot: SessionMeta = first.meta();
    let mut resumed = Accumulator::from_meta(snapshot);
    for l in &lines[3..] {
        resumed.apply(l);
    }

    assert_eq!(resumed.meta(), single.meta());
    assert_eq!(resumed.meta().user_messages, 2);
    assert_eq!(resumed.meta().malformed_lines, 1);
}

#[test]
fn project_cwd_is_first_cwd() {
    let mut a = acc();
    let mut first = blank(EntryKind::User);
    first.cwd = Some(String::new());
    a.apply(&line(first));
    let mut second = blank(EntryKind::User);
    second.cwd = Some("/work/root".to_string());
    a.apply(&line(second));
    let mut third = blank(EntryKind::User);
    third.cwd = Some("/work/root/sub".to_string());
    a.apply(&line(third));
    let m = a.meta();
    assert_eq!(m.project_cwd.as_deref(), Some("/work/root"));
    assert_eq!(m.cwd.as_deref(), Some("/work/root/sub"));
}
