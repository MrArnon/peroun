//! A hook's sample input taken from a session's history. The sample keeps the history's values
//! unmasked and is never logged.

use std::path::Path;

use peroun_config::hooks::Hook;
use peroun_config::limits::MAX_SAMPLE_BYTES;
use peroun_config::{ItemKind, Level};
use serde_json::{Map, Value, json};

use super::hooks::{SCRATCH, hook_sample, is_off, live_hook, split};
use super::notice::reached;
use super::types::{
    ConfigDeps, MAX_SAMPLE_HISTORY, SampleSession, SessionSample, TEXT_HOOK_CHANGED,
    TEXT_NO_SAMPLE, TEXT_SAMPLE_PATTERN, TEXT_SAMPLE_TOO_LARGE, Written,
};
use crate::LiveSession;

const PLUGIN_PREFIX: &str = "plg-";
const TEXT_NOT_OPEN: &str = "This session is not open for this hook";
const LABEL_KEY_CHARS: usize = 8;

/// The hook and the keys of the sessions its file reaches; `None` for a hook that cannot run.
fn reach(deps: &ConfigDeps<'_>, hook_id: &str) -> Result<Option<(Hook, Vec<String>)>, String> {
    let item = hook_id.rsplit_once('/').map_or(hook_id, |(item, _)| item);
    if item.starts_with(PLUGIN_PREFIX) {
        return Ok(None);
    }
    let (entry, rest) = split(deps, hook_id)?;
    if !matches!(entry.level, Level::User | Level::Project | Level::Local) || is_off(rest) {
        return Ok(None);
    }
    let (hook, _, _) = live_hook(&entry, rest)?;
    let written = Written {
        level: entry.level,
        folder: entry.folder.clone(),
        kind: ItemKind::Settings,
        categories: Vec::new(),
    };
    Ok(Some((hook, reached(&written, deps.live))))
}

fn label(session: &LiveSession) -> String {
    let folder = Path::new(&session.cwd)
        .file_name()
        .map_or_else(|| session.cwd.clone(), |n| n.to_string_lossy().into_owned());
    let short: String = session.key.chars().take(LABEL_KEY_CHARS).collect();
    format!("{folder} · {short}")
}

pub fn sample_sessions_with(
    deps: &ConfigDeps<'_>,
    hook_id: &str,
) -> Result<Vec<SampleSession>, String> {
    let Some((_, keys)) = reach(deps, hook_id)? else {
        return Ok(Vec::new());
    };
    Ok(deps
        .live
        .iter()
        .filter(|s| keys.contains(&s.key))
        .map(|s| SampleSession {
            key: s.key.clone(),
            label: label(s),
        })
        .collect())
}

/// Which tool names a matcher takes: `None` for every tool, and whether it was a pattern.
fn tool_names(matcher: Option<&str>) -> (Option<Vec<&str>>, bool) {
    let Some(m) = matcher.filter(|m| !m.is_empty() && *m != "*") else {
        return (None, false);
    };
    let plain = |name: &str| {
        !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    };
    let names: Vec<&str> = m.split('|').collect();
    if names.iter().all(|n| plain(n)) {
        (Some(names), false)
    } else {
        (None, true)
    }
}

struct Call<'a> {
    id: &'a str,
    name: &'a str,
    input: &'a Value,
}

/// The newest event of `kind` whose field at `pointer` passes `keep`.
fn newest<'a>(
    events: &[&'a Value],
    kind: &str,
    pointer: &str,
    keep: fn(&Value) -> bool,
) -> Option<&'a Value> {
    events
        .iter()
        .rev()
        .filter(|e| e["kind"] == kind)
        .find_map(|e| e.pointer(pointer).filter(|v| keep(v)))
}

fn calls<'a>(events: &[&'a Value]) -> Vec<Call<'a>> {
    events
        .iter()
        .filter(|e| e["kind"] == "assistantMessage")
        .filter_map(|e| e["blocks"].as_array())
        .flatten()
        .filter(|b| b["type"] == "toolUse")
        .filter_map(|b| {
            Some(Call {
                id: b["id"].as_str()?,
                name: b["name"].as_str()?,
                input: &b["input"],
            })
        })
        .collect()
}

/// The newest result for the call: its text and whether it was an error.
fn result_of<'a>(events: &[&'a Value], id: &str) -> Option<(&'a str, bool)> {
    events
        .iter()
        .rev()
        .find(|e| e["kind"] == "toolResult" && e["toolUseId"] == id)
        .map(|e| (e["text"].as_str().unwrap_or(""), e["isError"] == true))
}

fn tool_fields(
    event: &str,
    matcher: Option<&str>,
    events: &[&Value],
    fields: &mut Map<String, Value>,
) -> Option<bool> {
    let (names, pattern) = tool_names(matcher);
    let all = calls(events);
    let (call, result) = all
        .iter()
        .rev()
        .filter(|c| names.as_ref().is_none_or(|n| n.contains(&c.name)))
        .find_map(|c| {
            let result = result_of(events, c.id);
            let fits = match event {
                "PostToolUse" => matches!(result, Some((_, false))),
                "PostToolUseFailure" => matches!(result, Some((_, true))),
                _ => true,
            };
            fits.then_some((c, result))
        })?;
    fields.insert("tool_name".into(), json!(call.name));
    fields.insert("tool_input".into(), call.input.clone());
    if event != "PermissionRequest" {
        fields.insert("tool_use_id".into(), json!(call.id));
    }
    match (event, result) {
        ("PostToolUse", Some((text, _))) if call.name == "Bash" => {
            let response = json!({ "stdout": text, "stderr": "", "interrupted": false,
                "isImage": false, "noOutputExpected": false });
            fields.insert("tool_response".into(), response);
        }
        ("PostToolUse", Some((text, _))) => {
            fields.insert("tool_response".into(), json!(text));
        }
        ("PostToolUseFailure", Some((text, _))) => {
            fields.insert("error".into(), json!(text));
            fields.insert("is_interrupt".into(), json!(false));
        }
        _ => {}
    }
    Some(pattern)
}

/// The fields the history gives the event, and whether the matcher was a pattern.
fn event_fields(
    event: &str,
    matcher: Option<&str>,
    events: &[&Value],
) -> Option<(Map<String, Value>, bool)> {
    let mut fields = Map::new();
    let mut pattern = false;
    match event {
        "PreToolUse" | "PermissionRequest" | "PostToolUse" | "PostToolUseFailure" => {
            pattern = tool_fields(event, matcher, events, &mut fields)?;
        }
        "UserPromptSubmit" => {
            let prompt = newest(events, "userPrompt", "/text", Value::is_string)?;
            fields.insert("prompt".into(), prompt.clone());
        }
        "Stop" => {
            let text = newest(events, "turnEnd", "/text", Value::is_string)?;
            fields.insert("last_assistant_message".into(), text.clone());
            fields.insert("stop_hook_active".into(), json!(false));
        }
        "SubagentStop" => {
            let task = events
                .iter()
                .rev()
                .filter(|e| e["kind"] == "task")
                .map(|e| &e["task"])
                .find(|t| {
                    t["kind"] == "subagent" && t["status"] == "completed" && t["taskId"].is_string()
                })?;
            let id = task["taskId"].as_str().unwrap_or_default();
            fields.insert("agent_id".into(), json!(id));
            fields.insert("agent_type".into(), task["subagentType"].clone());
            fields.insert("last_assistant_message".into(), task["summary"].clone());
            fields.insert("stop_hook_active".into(), json!(false));
            let path = format!("{SCRATCH}/subagents/agent-{id}.jsonl");
            fields.insert("agent_transcript_path".into(), json!(path));
        }
        _ => return None,
    }
    Some((fields, pattern))
}

/// Model, effort and context window as the newest events give them; the recorded ones stay
/// where the history has none.
fn session_basics(events: &[&Value], sample: &mut Map<String, Value>) {
    if let Some(model) = newest(events, "ready", "/model", Value::is_string) {
        sample.insert("model".into(), model.clone());
    }
    if let Some(effort) = newest(events, "models", "/effort", Value::is_string) {
        sample.insert("effort".into(), json!({ "level": effort }));
    }
    if let Some(size) = newest(events, "contextUsage", "/windowTokens", Value::is_number) {
        sample.insert(
            "context_window".into(),
            json!({ "context_window_size": size }),
        );
    }
}

fn permission_mode(events: &[&Value], session: &LiveSession) -> Option<Value> {
    events
        .iter()
        .rev()
        .find_map(|e| match e["kind"].as_str() {
            Some("ready") => e.get("permissionMode").filter(|m| m.is_string()),
            Some("modeChanged") => e.get("mode").filter(|m| m.is_string()),
            _ => None,
        })
        .cloned()
        .or_else(|| session.permission_mode.as_ref().map(|m| json!(m)))
}

pub fn session_sample_with(
    deps: &ConfigDeps<'_>,
    history: &dyn Fn(&str) -> Result<Vec<Value>, String>,
    hook_id: &str,
    session_key: &str,
) -> Result<SessionSample, String> {
    let (hook, keys) = reach(deps, hook_id)?.ok_or(TEXT_NOT_OPEN)?;
    let session = deps
        .live
        .iter()
        .find(|s| s.key == session_key && keys.contains(&s.key))
        .ok_or(TEXT_NOT_OPEN)?;
    let entries = history(session_key)?;
    let start = entries.len().saturating_sub(MAX_SAMPLE_HISTORY);
    let events: Vec<&Value> = entries[start..].iter().map(|e| &e["event"]).collect();
    let event = hook.event.as_str();
    let (fields, pattern) = event_fields(event, hook.matcher.as_deref(), &events)
        .ok_or_else(|| TEXT_NO_SAMPLE.replace("{event}", event))?;

    let mut sample: Map<String, Value> =
        serde_json::from_str(&hook_sample(deps, hook_id)?).map_err(|_| TEXT_HOOK_CHANGED)?;
    if event != "UserPromptSubmit" {
        session_basics(&events, &mut sample);
    }
    sample.extend(fields);
    if event == "PermissionRequest" {
        sample.remove("tool_use_id");
    }
    let agent_session = newest(&events, "ready", "/agentSessionId", Value::is_string)
        .cloned()
        .unwrap_or_else(|| json!(session.key));
    sample.insert("session_id".into(), agent_session);
    if sample.contains_key("permission_mode")
        && let Some(mode) = permission_mode(&events, session)
    {
        sample.insert("permission_mode".into(), mode);
    }

    let text = serde_json::to_string_pretty(&Value::Object(sample))
        .map_err(|_| TEXT_HOOK_CHANGED.to_string())?;
    if text.len() > MAX_SAMPLE_BYTES {
        return Err(TEXT_SAMPLE_TOO_LARGE.to_string());
    }
    Ok(SessionSample {
        sample: text,
        note: pattern.then(|| TEXT_SAMPLE_PATTERN.to_string()),
    })
}
