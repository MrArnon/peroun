//! The hooks of a settings value, and the edits that add, change or remove one.

use std::path::Path;

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::{Edit, Level, Problem};

/// The hook events the agent knows, in its own order.
pub const HOOK_EVENTS: &[&str] = &[
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "PostToolBatch",
    "Notification",
    "UserPromptSubmit",
    "UserPromptExpansion",
    "SessionStart",
    "SessionEnd",
    "Stop",
    "StopFailure",
    "Interrupt",
    "SubagentStart",
    "SubagentStop",
    "PreCompact",
    "PostCompact",
    "PreModelSwitch",
    "PostModelSwitch",
    "PermissionRequest",
    "PermissionDenied",
    "Setup",
    "TeammateIdle",
    "TaskCreated",
    "TaskCompleted",
    "Elicitation",
    "ElicitationResult",
    "ConfigChange",
    "WorktreeCreate",
    "WorktreeRemove",
    "InstructionsLoaded",
    "CwdChanged",
    "FileChanged",
    "DirectoryAdded",
    "MessageDisplay",
    "PreSkillShellCommand",
];

#[derive(Clone, PartialEq)]
pub struct Hook {
    /// Names the hook across reads: its level, folder, event, matcher and command.
    pub key: String,
    /// Which of the hooks with the same key this is, from 0.
    pub occurrence: usize,
    pub event: String,
    pub matcher: Option<String>,
    pub kind: String,
    pub command: Option<String>,
    pub timeout: Option<u32>,
    pub group: usize,
    pub index: usize,
    pub json: Value,
    pub editable: bool,
}

#[derive(Clone, PartialEq)]
pub enum HookChange {
    Add {
        event: String,
        matcher: Option<String>,
        json: Value,
    },
    Replace {
        json: Value,
    },
    Remove,
    Restore {
        event: String,
        matcher: Option<String>,
        json: Value,
    },
}

fn json_bytes(json: &Value) -> usize {
    json.to_string().len()
}

pub const TEXT_RUN_ONLY_COMMAND: &str = "Only command hooks can be test-run";
pub const TEXT_RUN_NO_COMMAND: &str = "This hook has no command to test-run";
pub const TEXT_RUN_ARGS: &str = "This hook sets `args`; Peroun test-runs only a command line";
pub const TEXT_RUN_SHELL: &str = "This hook sets `shell`; Peroun test-runs only the default shell";

pub const TEXT_RUN_UNKNOWN_SHELL: &str = "This hook sets a `shell` Peroun does not run";
pub const TEXT_RUN_UNKNOWN_EVENT: &str = "Peroun does not know this hook's event";

/// The shell a test-run uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookShell {
    Default,
    Bash,
    PowerShell,
}

impl Hook {
    /// The shell Peroun test-runs this hook in, or why it cannot.
    pub fn run_shell(&self) -> Result<HookShell, &'static str> {
        if self.kind != "command" {
            Err(TEXT_RUN_ONLY_COMMAND)
        } else if self.command.is_none() {
            Err(TEXT_RUN_NO_COMMAND)
        } else if !HOOK_EVENTS.contains(&self.event.as_str()) {
            Err(TEXT_RUN_UNKNOWN_EVENT)
        } else if self.json.get("args").is_some() {
            Err(TEXT_RUN_ARGS)
        } else {
            match self.json.get("shell") {
                None => Ok(HookShell::Default),
                Some(Value::String(s)) if s == "bash" => Ok(HookShell::Default),
                Some(_) => Err(TEXT_RUN_SHELL),
            }
        }
    }

    /// Why Peroun cannot test-run this hook, or `None` when it can.
    pub fn run_refusal(&self) -> Option<&'static str> {
        self.run_shell().err()
    }

    pub fn runnable(&self) -> bool {
        self.run_shell().is_ok()
    }
}

// A command can embed a token, so only its size prints.
impl std::fmt::Debug for Hook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Hook")
            .field("key", &self.key)
            .field("occurrence", &self.occurrence)
            .field("event", &self.event)
            .field("matcher", &self.matcher)
            .field("kind", &self.kind)
            .field(
                "command_chars",
                &self.command.as_ref().map(|c| c.chars().count()),
            )
            .field("timeout", &self.timeout)
            .field("group", &self.group)
            .field("index", &self.index)
            .field("json_bytes", &json_bytes(&self.json))
            .field("editable", &self.editable)
            .finish()
    }
}

impl std::fmt::Debug for HookChange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HookChange::Add {
                event,
                matcher,
                json,
            }
            | HookChange::Restore {
                event,
                matcher,
                json,
            } => f
                .debug_struct(match self {
                    HookChange::Add { .. } => "Add",
                    _ => "Restore",
                })
                .field("event", event)
                .field("matcher", matcher)
                .field("json_bytes", &json_bytes(json))
                .finish(),
            HookChange::Replace { json } => f
                .debug_struct("Replace")
                .field("json_bytes", &json_bytes(json))
                .finish(),
            HookChange::Remove => f.write_str("Remove"),
        }
    }
}

const EDITABLE_MEMBERS: [&str; 3] = ["type", "command", "timeout"];
pub const TEXT_HOOK_CHANGED: &str = "The hook changed since it was read; review it again";

/// A group's matcher as Peroun compares it: absent, empty and `*` all mean every.
fn matcher_of(group: &Map<String, Value>) -> Result<Option<String>, ()> {
    match group.get("matcher") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(m)) if m.is_empty() || m == "*" => Ok(None),
        Some(Value::String(m)) => Ok(Some(m.clone())),
        Some(_) => Err(()),
    }
}

fn level_name(level: Level) -> String {
    serde_json::to_value(level)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn key_of(
    level: Level,
    folder: Option<&Path>,
    event: &str,
    matcher: Option<&str>,
    json: &Value,
    occurrence: usize,
) -> String {
    let folder = folder.map(|f| f.to_string_lossy().into_owned());
    let mut hasher = Sha256::new();
    for part in [
        level_name(level).as_str(),
        folder.as_deref().unwrap_or(""),
        event,
        matcher.unwrap_or(""),
        json.to_string().as_str(),
        occurrence.to_string().as_str(),
    ] {
        hasher.update(part.as_bytes());
        hasher.update([0]);
    }
    let digest = hasher.finalize();
    digest[..8].iter().map(|b| format!("{b:02x}")).collect()
}

fn listed(level: Level, folder: Option<&Path>, value: &Value) -> Result<Vec<Hook>, ()> {
    let Some(events) = value.get("hooks") else {
        return Ok(Vec::new());
    };
    let events = events.as_object().ok_or(())?;
    let mut out: Vec<Hook> = Vec::new();
    for (event, groups) in events {
        for (g, group) in groups.as_array().ok_or(())?.iter().enumerate() {
            let group = group.as_object().ok_or(())?;
            let matcher = matcher_of(group)?;
            let hooks = group.get("hooks").and_then(Value::as_array).ok_or(())?;
            for (i, json) in hooks.iter().enumerate() {
                let hook = json.as_object().ok_or(())?;
                let kind = match hook.get("type") {
                    None => String::new(),
                    Some(Value::String(t)) => t.clone(),
                    Some(_) => return Err(()),
                };
                let command = hook
                    .get("command")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let timeout = hook
                    .get("timeout")
                    .and_then(Value::as_u64)
                    .and_then(|t| u32::try_from(t).ok());
                let editable = level != Level::Managed
                    && HOOK_EVENTS.contains(&event.as_str())
                    && kind == "command"
                    && command.is_some()
                    && hook.get("timeout").is_none_or(|_| timeout.is_some())
                    && hook.keys().all(|k| EDITABLE_MEMBERS.contains(&k.as_str()));
                let occurrence = out
                    .iter()
                    .filter(|h| h.event == *event && h.matcher == matcher && h.json == *json)
                    .count();
                let key = key_of(level, folder, event, matcher.as_deref(), json, occurrence);
                out.push(Hook {
                    key,
                    occurrence,
                    event: event.clone(),
                    matcher: matcher.clone(),
                    kind,
                    command,
                    timeout,
                    group: g,
                    index: i,
                    json: json.clone(),
                    editable,
                });
            }
        }
    }
    Ok(out)
}

pub fn hooks_of(level: Level, folder: Option<&Path>, value: &Value) -> Vec<Hook> {
    listed(level, folder, value).unwrap_or_default()
}

fn problem(path: &str, message: &str) -> Problem {
    Problem {
        path: path.to_string(),
        message: message.to_string(),
    }
}

fn path(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|p| (*p).to_string()).collect()
}

// Where a new hook goes: the end of the first group with its matcher, else a new group at the
// end of its event's list.
fn added(
    value: &Value,
    event: &str,
    matcher: Option<String>,
    json: Value,
) -> Result<Vec<Edit>, Problem> {
    let matcher = matcher.filter(|m| !m.is_empty() && m != "*");
    let mut group = Map::new();
    if let Some(m) = &matcher {
        group.insert("matcher".to_string(), json!(m));
    }
    group.insert("hooks".to_string(), json!([json.clone()]));
    let group = Value::Object(group);
    let Some(events) = value.get("hooks") else {
        return Ok(vec![Edit::Set(path(&["hooks"]), json!({ event: [group] }))]);
    };
    let events = events
        .as_object()
        .ok_or_else(|| problem("hooks", "`hooks` is not an object"))?;
    let Some(groups) = events.get(event) else {
        return Ok(vec![Edit::Set(path(&["hooks", event]), json!([group]))]);
    };
    let at = format!("hooks.{event}");
    let groups = groups
        .as_array()
        .ok_or_else(|| problem(&at, "is not a list"))?;
    for (g, existing) in groups.iter().enumerate() {
        let Some(existing) = existing.as_object() else {
            continue;
        };
        if matcher_of(existing).ok() != Some(matcher.clone()) {
            continue;
        }
        let Some(hooks) = existing.get("hooks").and_then(Value::as_array) else {
            continue;
        };
        let g = g.to_string();
        return Ok(vec![Edit::Insert(
            path(&["hooks", event, &g, "hooks"]),
            hooks.len(),
            json,
        )]);
    }
    Ok(vec![Edit::Insert(
        path(&["hooks", event]),
        groups.len(),
        group,
    )])
}

pub fn hook_edits(
    value: &Value,
    hook: Option<&Hook>,
    change: HookChange,
) -> Result<Vec<Edit>, Problem> {
    let place = |h: &Hook| (h.group.to_string(), h.index.to_string());
    let held = |h: &Hook| {
        let (g, i) = place(h);
        let found = value
            .get("hooks")
            .and_then(|e| e.get(&h.event))
            .and_then(|gs| gs.get(h.group))
            .and_then(|gr| gr.get("hooks"))
            .and_then(|hs| hs.get(h.index));
        match found == Some(&h.json) {
            true => Ok((g, i)),
            false => Err(problem("hooks", TEXT_HOOK_CHANGED)),
        }
    };
    match (change, hook) {
        (
            HookChange::Add {
                event,
                matcher,
                json,
            },
            _,
        )
        | (
            HookChange::Restore {
                event,
                matcher,
                json,
            },
            _,
        ) => added(value, &event, matcher, json),
        (HookChange::Replace { json }, Some(h)) => {
            let (g, i) = held(h)?;
            let at = |member: &str| path(&["hooks", &h.event, &g, "hooks", &i, member]);
            let old = h.json.as_object().cloned().unwrap_or_default();
            let new = json.as_object().cloned().unwrap_or_default();
            let mut edits: Vec<Edit> = new
                .iter()
                .filter(|(k, v)| old.get(*k) != Some(*v))
                .map(|(k, v)| Edit::Set(at(k), v.clone()))
                .collect();
            edits.extend(
                old.keys()
                    .filter(|k| !new.contains_key(*k))
                    .map(|k| Edit::Remove(at(k))),
            );
            Ok(edits)
        }
        (HookChange::Remove, Some(h)) => {
            let (g, _) = held(h)?;
            let events = value.get("hooks").and_then(Value::as_object);
            let groups = events
                .and_then(|e| e.get(&h.event))
                .and_then(Value::as_array);
            let hooks = groups
                .and_then(|gs| gs.get(h.group))
                .and_then(|gr| gr.get("hooks"))
                .and_then(Value::as_array);
            let edit = match (
                hooks.map(Vec::len),
                groups.map(Vec::len),
                events.map(Map::len),
            ) {
                (Some(1), Some(1), Some(1)) => Edit::Remove(path(&["hooks"])),
                (Some(1), Some(1), _) => Edit::Remove(path(&["hooks", &h.event])),
                (Some(1), _, _) => Edit::RemoveAt(path(&["hooks", &h.event]), h.group),
                _ => Edit::RemoveAt(path(&["hooks", &h.event, &g, "hooks"]), h.index),
            };
            Ok(vec![edit])
        }
        (HookChange::Replace { .. } | HookChange::Remove, None) => {
            Err(problem("hooks", TEXT_HOOK_CHANGED))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "fake-token-0123456789";

    #[test]
    fn debug_holds_no_command() {
        let value = json!({ "hooks": { "Stop": [ { "hooks": [
            { "type": "command", "command": format!("notify --token {SECRET}") }
        ] } ] } });
        let hook = hooks_of(Level::User, None, &value).remove(0);
        let json = hook.json.clone();
        let changes = [
            HookChange::Add {
                event: "Stop".to_string(),
                matcher: None,
                json: json.clone(),
            },
            HookChange::Replace { json: json.clone() },
            HookChange::Restore {
                event: "Stop".to_string(),
                matcher: None,
                json,
            },
            HookChange::Remove,
        ];
        let printed = format!("{hook:?} {changes:?}");
        assert!(!printed.contains(SECRET), "{printed}");
        assert!(printed.contains("command_chars") && printed.contains("Restore"));
    }
}
