use serde_json::Value;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

// Boxing would break the public `ParsedLine::Entry(Entry { .. })` construction.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParsedLine {
    Entry(Entry),
    Ignored,
    Malformed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    User,
    Assistant,
    AiTitle,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub kind: EntryKind,
    pub session_id: Option<String>,
    pub timestamp_ms: Option<i64>,
    pub cwd: Option<String>,
    pub git_branch: Option<String>,
    pub user_text: Option<String>,
    pub ai_title: Option<String>,
    pub model: Option<String>,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub tool_files: Vec<String>,
}

fn str_field(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_owned)
}

pub(crate) fn timestamp_ms(v: &Value) -> Option<i64> {
    let s = v.get("timestamp")?.as_str()?;
    let dt = OffsetDateTime::parse(s, &Rfc3339).ok()?;
    i64::try_from(dt.unix_timestamp_nanos() / 1_000_000).ok()
}

fn is_command_text(text: &str) -> bool {
    text.starts_with("<command-") || text.starts_with("<local-command")
}

pub(crate) fn user_text(v: &Value) -> Option<String> {
    if v.get("isMeta").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let content = v.get("message")?.get("content")?;
    let text = match content {
        Value::String(s) => s.clone(),
        Value::Array(blocks) => {
            let texts: Vec<&str> = blocks
                .iter()
                .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
                .filter_map(|b| b.get("text").and_then(Value::as_str))
                .collect();
            if texts.is_empty() {
                return None;
            }
            texts.join("\n")
        }
        _ => return None,
    };
    (!text.trim().is_empty() && !is_command_text(&text)).then_some(text)
}

fn tool_files(v: &Value) -> Vec<String> {
    let Some(blocks) = v
        .get("message")
        .and_then(|m| m.get("content"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    blocks
        .iter()
        .filter(|b| b.get("type").and_then(Value::as_str) == Some("tool_use"))
        .filter_map(|b| {
            let input = b.get("input")?;
            ["file_path", "notebook_path", "path"]
                .iter()
                .find_map(|k| input.get(*k).and_then(Value::as_str))
                .map(str::to_owned)
        })
        .collect()
}

pub fn parse_line(line: &[u8]) -> ParsedLine {
    let line = line.strip_suffix(b"\r").unwrap_or(line);
    if line.iter().all(u8::is_ascii_whitespace) {
        return ParsedLine::Ignored;
    }
    let Ok(text) = std::str::from_utf8(line) else {
        return ParsedLine::Malformed;
    };
    let Ok(v) = serde_json::from_str::<Value>(text) else {
        return ParsedLine::Malformed;
    };
    if !v.is_object() {
        return ParsedLine::Malformed;
    }
    let kind = match v.get("type").and_then(Value::as_str) {
        Some("user") => EntryKind::User,
        Some("assistant") => EntryKind::Assistant,
        Some("ai-title") => EntryKind::AiTitle,
        _ => EntryKind::Other,
    };
    let mut e = Entry {
        kind,
        session_id: str_field(&v, "sessionId"),
        timestamp_ms: timestamp_ms(&v),
        cwd: str_field(&v, "cwd"),
        git_branch: str_field(&v, "gitBranch"),
        user_text: None,
        ai_title: None,
        model: None,
        input_tokens: 0,
        output_tokens: 0,
        tool_files: Vec::new(),
    };
    match kind {
        EntryKind::User => e.user_text = user_text(&v),
        EntryKind::AiTitle => e.ai_title = str_field(&v, "aiTitle"),
        EntryKind::Assistant => {
            let msg = v.get("message");
            e.model = msg.and_then(|m| str_field(m, "model"));
            let usage = msg.and_then(|m| m.get("usage"));
            let n = |k: &str| {
                usage
                    .and_then(|u| u.get(k))
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
            };
            e.input_tokens = n("input_tokens");
            e.output_tokens = n("output_tokens");
            e.tool_files = tool_files(&v);
        }
        EntryKind::Other => {}
    }
    ParsedLine::Entry(e)
}
