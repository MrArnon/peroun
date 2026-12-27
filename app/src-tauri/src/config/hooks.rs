//! Hook edits through the config write rule. Hook ids are `<settings item id>/<key>`, or
//! `<settings item id>/off-<key>` for a hook turned off.

use peroun_config::hooks::{HOOK_EVENTS, Hook, HookChange, hook_edits, hooks_of};
use peroun_config::limits::{MAX_COMMAND_CHARS, MAX_HOOK_TIMEOUT_S, MAX_MATCHER_CHARS};
use peroun_config::mask::MASK;
use peroun_config::{Edit, ItemKind, Level};
use serde_json::{Map, Value, json};

use super::off::OffRecord;
use super::previews::Then;
use super::types::{
    ConfigDeps, ConfigEntry, ConfigTarget, HookInput, Preview, TEXT_HOOK_CHANGED, TEXT_MANAGED,
    TEXT_MASK_SENT,
};
use super::write::{preview_then_with, settings_entry, settings_now, then_only_preview};

/// The events whose groups take a matcher.
const MATCHER_EVENTS: [&str; 9] = [
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "PermissionRequest",
    "PreCompact",
    "PostCompact",
    "SessionStart",
    "SubagentStart",
    "SubagentStop",
];

const TEXT_FIXED: &str = "A hook's event and matcher are fixed; add a new hook instead";
const TEXT_UNKNOWN_EVENT: &str = "Peroun does not know this hook event";
const TEXT_NO_MATCHER: &str = "This event takes no matcher";
const TEXT_NEW_COMMAND: &str = "A new hook needs a command";
const TEXT_NOT_EDITED: &str = "This hook is not edited here";
const TEXT_IS_OFF: &str = "This hook is turned off; turn it on first";
const TEXT_IS_ON: &str = "This hook is on already";
const TEXT_OFF_TWICE: &str = "An identical hook is turned off already; remove this one instead";
const OFF_PREFIX: &str = "off-";

/// What a hook id names now.
pub(crate) enum Named {
    Live {
        entry: ConfigEntry,
        hook: Hook,
        value: Value,
        hash: Option<String>,
    },
    Off {
        entry: ConfigEntry,
        record: OffRecord,
    },
}

/// The settings entry of an id and the rest after its last `/`.
pub(crate) fn split<'a>(
    deps: &ConfigDeps<'_>,
    hook_id: &'a str,
) -> Result<(ConfigEntry, &'a str), String> {
    let (item, rest) = hook_id.rsplit_once('/').ok_or(TEXT_HOOK_CHANGED)?;
    let entry = deps.state.ids.entry(item).ok_or(TEXT_HOOK_CHANGED)?;
    if entry.kind != ItemKind::Settings {
        return Err(TEXT_HOOK_CHANGED.to_string());
    }
    Ok((entry, rest))
}

pub(crate) fn is_off(rest: &str) -> bool {
    rest.starts_with(OFF_PREFIX)
}

/// The hook with `key` in the entry's file as it is now.
pub(crate) fn live_hook(
    entry: &ConfigEntry,
    key: &str,
) -> Result<(Hook, Value, Option<String>), String> {
    let (value, hash) = settings_now(&entry.path)?;
    let hook = hooks_of(entry.level, entry.folder.as_deref(), &value)
        .into_iter()
        .find(|h| h.key == key)
        .ok_or(TEXT_HOOK_CHANGED)?;
    Ok((hook, value, hash))
}

pub(crate) fn named(deps: &ConfigDeps<'_>, hook_id: &str) -> Result<Named, String> {
    let (entry, rest) = split(deps, hook_id)?;
    if let Some(key) = rest.strip_prefix(OFF_PREFIX) {
        let record = deps
            .state
            .off
            .rows(entry.level, entry.folder.as_deref())
            .into_iter()
            .find(|r| r.key == key)
            .ok_or(TEXT_HOOK_CHANGED)?;
        return Ok(Named::Off { entry, record });
    }
    let (hook, value, hash) = live_hook(&entry, rest)?;
    Ok(Named::Live {
        entry,
        hook,
        value,
        hash,
    })
}

fn target_of(entry: &ConfigEntry) -> ConfigTarget {
    ConfigTarget {
        level: entry.level,
        folder: entry
            .folder
            .as_deref()
            .map(|f| f.to_string_lossy().into_owned()),
    }
}

fn hook_json(command: &str, timeout: Option<u32>) -> Value {
    let mut hook = Map::new();
    hook.insert("type".to_string(), json!("command"));
    hook.insert("command".to_string(), json!(command));
    if let Some(t) = timeout {
        hook.insert("timeout".to_string(), json!(t));
    }
    Value::Object(hook)
}

/// The input's matcher as the core compares it, once the input is within the limits.
fn checked(input: &HookInput, adding: bool) -> Result<Option<String>, String> {
    if !HOOK_EVENTS.contains(&input.event.as_str()) {
        return Err(TEXT_UNKNOWN_EVENT.to_string());
    }
    let matcher = input.matcher.clone().filter(|m| !m.is_empty() && m != "*");
    if let Some(m) = &matcher {
        if !MATCHER_EVENTS.contains(&input.event.as_str()) {
            return Err(TEXT_NO_MATCHER.to_string());
        }
        if m.chars().count() > MAX_MATCHER_CHARS {
            return Err(format!(
                "A matcher is at most {MAX_MATCHER_CHARS} characters"
            ));
        }
    }
    match &input.command {
        None if adding => return Err(TEXT_NEW_COMMAND.to_string()),
        None => {}
        Some(c) if c.contains(MASK) => return Err(TEXT_MASK_SENT.to_string()),
        Some(c) if c.is_empty() || c.chars().count() > MAX_COMMAND_CHARS || c.contains('\0') => {
            return Err(format!(
                "A command is 1 to {MAX_COMMAND_CHARS} characters, without a NUL"
            ));
        }
        Some(_) => {}
    }
    if input
        .timeout
        .is_some_and(|t| t == 0 || t > MAX_HOOK_TIMEOUT_S)
    {
        return Err(format!("A timeout is 1 to {MAX_HOOK_TIMEOUT_S} seconds"));
    }
    Ok(matcher)
}

fn edits_of(value: &Value, hook: Option<&Hook>, change: HookChange) -> Result<Vec<Edit>, String> {
    hook_edits(value, hook, change).map_err(|p| p.message)
}

pub fn hook_edit_with(
    deps: &ConfigDeps<'_>,
    target: &ConfigTarget,
    hook: &HookInput,
    hook_id: Option<&str>,
) -> Result<Preview, String> {
    let matcher = checked(hook, hook_id.is_none())?;
    let Some(hook_id) = hook_id else {
        let entry = settings_entry(deps, target)?;
        let (value, hash) = settings_now(&entry.path)?;
        let command = hook.command.as_deref().ok_or(TEXT_NEW_COMMAND)?;
        let change = HookChange::Add {
            event: hook.event.clone(),
            matcher,
            json: hook_json(command, hook.timeout),
        };
        let edits = edits_of(&value, None, change)?;
        return preview_then_with(deps, target, &edits, hash.as_deref(), None);
    };
    let Named::Live {
        entry,
        hook: found,
        value,
        hash,
    } = named(deps, hook_id)?
    else {
        return Err(TEXT_IS_OFF.to_string());
    };
    if !found.editable {
        return Err(match entry.level {
            Level::Managed => TEXT_MANAGED,
            _ => TEXT_NOT_EDITED,
        }
        .to_string());
    }
    if found.event != hook.event || found.matcher != matcher {
        return Err(TEXT_FIXED.to_string());
    }
    let command = hook
        .command
        .as_deref()
        .or(found.command.as_deref())
        .ok_or(TEXT_HOOK_CHANGED)?;
    let change = HookChange::Replace {
        json: hook_json(command, hook.timeout),
    };
    let edits = edits_of(&value, Some(&found), change)?;
    preview_then_with(deps, &target_of(&entry), &edits, hash.as_deref(), None)
}

pub fn hook_remove_with(deps: &ConfigDeps<'_>, hook_id: &str) -> Result<Preview, String> {
    match named(deps, hook_id)? {
        Named::Live {
            entry,
            hook,
            value,
            hash,
        } => {
            let edits = edits_of(&value, Some(&hook), HookChange::Remove)?;
            preview_then_with(deps, &target_of(&entry), &edits, hash.as_deref(), None)
        }
        Named::Off { entry, record } => then_only_preview(deps, entry, Then::DropOff(record.key)),
    }
}

pub fn hook_set_on_with(deps: &ConfigDeps<'_>, hook_id: &str, on: bool) -> Result<Preview, String> {
    match (named(deps, hook_id)?, on) {
        (
            Named::Live {
                entry,
                hook,
                value,
                hash,
            },
            false,
        ) => {
            let folder = entry.folder.as_deref();
            if deps
                .state
                .off
                .rows(entry.level, folder)
                .iter()
                .any(|r| r.key == hook.key)
            {
                return Err(TEXT_OFF_TWICE.to_string());
            }
            let edits = edits_of(&value, Some(&hook), HookChange::Remove)?;
            let record = OffRecord {
                key: hook.key,
                level: entry.level,
                folder: entry.folder.clone(),
                event: hook.event,
                matcher: hook.matcher,
                json: hook.json,
                off_ms: deps.now_ms,
            };
            deps.state.off.fits(&record)?;
            let then = Some(Then::RecordOff(record));
            preview_then_with(deps, &target_of(&entry), &edits, hash.as_deref(), then)
        }
        (Named::Off { entry, record }, true) => {
            let (value, hash) = settings_now(&entry.path)?;
            let change = HookChange::Restore {
                event: record.event,
                matcher: record.matcher,
                json: record.json,
            };
            let edits = edits_of(&value, None, change)?;
            let then = Some(Then::DropOff(record.key));
            preview_then_with(deps, &target_of(&entry), &edits, hash.as_deref(), then)
        }
        (Named::Live { .. }, true) => Err(TEXT_IS_ON.to_string()),
        (Named::Off { .. }, false) => Err(TEXT_IS_OFF.to_string()),
    }
}

/// The sample inputs the agent gave its hooks, one per event that was recorded.
const SAMPLES: [(&str, &str); 16] = [
    (
        "InstructionsLoaded",
        include_str!("../../../../fixtures/config/hook-inputs/InstructionsLoaded.json"),
    ),
    (
        "MessageDisplay",
        include_str!("../../../../fixtures/config/hook-inputs/MessageDisplay.json"),
    ),
    (
        "PermissionRequest",
        include_str!("../../../../fixtures/config/hook-inputs/PermissionRequest.json"),
    ),
    (
        "PostCompact",
        include_str!("../../../../fixtures/config/hook-inputs/PostCompact.json"),
    ),
    (
        "PostToolBatch",
        include_str!("../../../../fixtures/config/hook-inputs/PostToolBatch.json"),
    ),
    (
        "PostToolUse",
        include_str!("../../../../fixtures/config/hook-inputs/PostToolUse.json"),
    ),
    (
        "PostToolUseFailure",
        include_str!("../../../../fixtures/config/hook-inputs/PostToolUseFailure.json"),
    ),
    (
        "PreCompact",
        include_str!("../../../../fixtures/config/hook-inputs/PreCompact.json"),
    ),
    (
        "PreToolUse",
        include_str!("../../../../fixtures/config/hook-inputs/PreToolUse.json"),
    ),
    (
        "SessionEnd",
        include_str!("../../../../fixtures/config/hook-inputs/SessionEnd.json"),
    ),
    (
        "SessionStart",
        include_str!("../../../../fixtures/config/hook-inputs/SessionStart.json"),
    ),
    (
        "Stop",
        include_str!("../../../../fixtures/config/hook-inputs/Stop.json"),
    ),
    (
        "SubagentStart",
        include_str!("../../../../fixtures/config/hook-inputs/SubagentStart.json"),
    ),
    (
        "SubagentStop",
        include_str!("../../../../fixtures/config/hook-inputs/SubagentStop.json"),
    ),
    (
        "UserPromptExpansion",
        include_str!("../../../../fixtures/config/hook-inputs/UserPromptExpansion.json"),
    ),
    (
        "UserPromptSubmit",
        include_str!("../../../../fixtures/config/hook-inputs/UserPromptSubmit.json"),
    ),
];

const SAMPLE_SESSION: &str = "00000000-0000-4000-8000-000000000000";
pub(crate) const SCRATCH: &str = "<scratch>";

/// The sample input for a test-run of the hook, as JSON.
pub fn hook_sample(deps: &ConfigDeps<'_>, hook_id: &str) -> Result<String, String> {
    let event = match named(deps, hook_id)? {
        Named::Live { hook, .. } => hook.event,
        Named::Off { record, .. } => record.event,
    };
    let recorded = SAMPLES
        .iter()
        .find(|(name, _)| *name == event)
        .and_then(|(_, text)| serde_json::from_str::<Map<String, Value>>(text).ok());
    let mut sample = recorded.unwrap_or_else(|| {
        let mut common = Map::new();
        common.insert("session_id".to_string(), json!(SAMPLE_SESSION));
        common.insert("transcript_path".to_string(), Value::Null);
        common.insert("cwd".to_string(), Value::Null);
        common.insert("hook_event_name".to_string(), json!(event));
        common
    });
    sample.insert(
        "transcript_path".to_string(),
        json!(format!("{SCRATCH}/transcript.jsonl")),
    );
    sample.insert("cwd".to_string(), json!(SCRATCH));
    serde_json::to_string_pretty(&Value::Object(sample)).map_err(|_| TEXT_HOOK_CHANGED.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_core_says_hook_changed_as_the_host_does() {
        assert_eq!(
            peroun_config::hooks::TEXT_HOOK_CHANGED,
            super::TEXT_HOOK_CHANGED
        );
    }
}
