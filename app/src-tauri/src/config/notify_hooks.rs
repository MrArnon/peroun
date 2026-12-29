//! The hook entries that let agents in terminals raise a notice, and the second switch.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use peroun_config::hooks::{Hook, HookChange, hook_edits, hooks_of};
use peroun_config::{Edit, Level};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

use super::types::{ConfigDeps, ConfigSaved, ConfigTarget, Preview, TEXT_CONFLICT};
use super::write::{ruled, save_with, settings_entry, settings_now};
use super::{blocking, ensure_rulings, with_deps};
use crate::{AppState, NOT_AVAILABLE, notify_helper_path};

pub use crate::notify_channel::{EmitCall, KnownTab, Stop, start as start_channel};

pub const TEXT_NOTHING_TO_CHANGE: &str = "The entries are as asked already";
const TEXT_NOT_SAVED: &str = "The settings were not saved";

/// Peroun's two entries: the event and the helper's argument.
const ENTRIES: [(&str, &str); 2] = [("Notification", "waiting"), ("Stop", "finished")];
const MAX_REMOVED: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HooksState {
    pub on: bool,
    pub others: bool,
}

fn user_target() -> ConfigTarget {
    ConfigTarget {
        level: Level::User,
        folder: None,
    }
}

/// The command line of one of Peroun's entries.
pub fn command_line(helper: &Path, arg: &str) -> String {
    format!("\"{}\" {arg}", helper.display())
}

fn same_name(a: &str, b: &str) -> bool {
    if cfg!(windows) {
        a.eq_ignore_ascii_case(b)
    } else {
        a == b
    }
}

/// Whether a command runs a program of the helper's file name with one argument, `waiting` or
/// `finished`, wherever the program lies.
pub fn runs_helper(command: &str, helper: &Path) -> bool {
    let Some(name) = helper.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let command = command.trim();
    let (program, rest) = match command.strip_prefix('"') {
        Some(quoted) => match quoted.split_once('"') {
            Some(parts) => parts,
            None => return false,
        },
        None => command.split_at(command.find(char::is_whitespace).unwrap_or(command.len())),
    };
    if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
        return false;
    }
    let file = program.rsplit(['/', '\\']).next().unwrap_or(program);
    let stem = name
        .strip_suffix(std::env::consts::EXE_SUFFIX)
        .unwrap_or(name);
    let named = same_name(file, name) || (cfg!(windows) && same_name(file, stem));
    let mut args = rest.split_whitespace();
    let arg = args.next();
    named && args.next().is_none() && matches!(arg, Some("waiting" | "finished"))
}

fn is_peroun_s(hook: &Hook, helper: &Path) -> bool {
    hook.kind == "command"
        && hook
            .command
            .as_deref()
            .is_some_and(|c| runs_helper(c, helper))
}

fn present(hooks: &[Hook], helper: &Path, event: &str, arg: &str) -> bool {
    let line = command_line(helper, arg);
    hooks
        .iter()
        .any(|h| h.event == event && h.kind == "command" && h.command.as_deref() == Some(&line))
}

// The value after an edit, so the next edit is made against what the file will hold by then.
fn simulate(value: &mut Value, edit: &Edit) -> Option<()> {
    let (path, last) = match edit {
        Edit::Set(p, _) | Edit::Remove(p) => {
            let (last, path) = p.split_last()?;
            (path, Some(last))
        }
        Edit::Insert(p, ..) | Edit::RemoveAt(p, _) => (p.as_slice(), None),
        Edit::Move(..) => return None,
    };
    let mut at = &mut *value;
    for key in path {
        at = match at {
            Value::Object(map) => map.get_mut(key)?,
            Value::Array(items) => items.get_mut(key.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    match (edit, at, last) {
        (Edit::Set(_, v), Value::Object(map), Some(key)) => {
            map.insert(key.clone(), v.clone());
        }
        (Edit::Remove(_), Value::Object(map), Some(key)) => {
            map.remove(key)?;
        }
        (Edit::Insert(_, i, v), Value::Array(items), None) if *i <= items.len() => {
            items.insert(*i, v.clone());
        }
        (Edit::RemoveAt(_, i), Value::Array(items), None) if *i < items.len() => {
            items.remove(*i);
        }
        _ => return None,
    }
    Some(())
}

fn then_edit(value: &mut Value, edits: Vec<Edit>, all: &mut Vec<Edit>) -> Result<(), String> {
    for edit in edits {
        simulate(value, &edit).ok_or(TEXT_CONFLICT)?;
        all.push(edit);
    }
    Ok(())
}

fn adding(mut value: Value, helper: &Path) -> Result<Vec<Edit>, String> {
    let mut all = Vec::new();
    for (event, arg) in ENTRIES {
        if present(&hooks_of(Level::User, None, &value), helper, event, arg) {
            continue;
        }
        let change = HookChange::Add {
            event: event.to_string(),
            matcher: None,
            json: json!({ "type": "command", "command": command_line(helper, arg) }),
        };
        let edits = hook_edits(&value, None, change).map_err(|p| p.message)?;
        then_edit(&mut value, edits, &mut all)?;
    }
    Ok(all)
}

fn removing(mut value: Value, helper: &Path) -> Result<Vec<Edit>, String> {
    let mut all = Vec::new();
    for _ in 0..MAX_REMOVED {
        let hooks = hooks_of(Level::User, None, &value);
        let Some(hook) = hooks.iter().find(|h| is_peroun_s(h, helper)) else {
            break;
        };
        let edits = hook_edits(&value, Some(hook), HookChange::Remove).map_err(|p| p.message)?;
        then_edit(&mut value, edits, &mut all)?;
    }
    Ok(all)
}

/// A preview of Peroun's two entries put into the agent's user settings, or of every one of
/// them taken out, through the config write rule.
pub fn notify_hooks_preview_with(
    deps: &ConfigDeps<'_>,
    helper: &Path,
    on: bool,
) -> Result<Preview, String> {
    let target = user_target();
    let entry = settings_entry(deps, &target)?;
    ruled(deps, &entry.path, Level::User)?;
    let (value, hash) = settings_now(&entry.path)?;
    let edits = if on {
        adding(value, helper)?
    } else {
        removing(value, helper)?
    };
    if edits.is_empty() {
        return Err(TEXT_NOTHING_TO_CHANGE.to_string());
    }
    super::write::preview_then_with(deps, &target, &edits, hash.as_deref(), None)
}

/// "On" when both entries are in the agent's user settings; `others` is the core's flag.
pub fn notify_hooks_state_with(
    deps: &ConfigDeps<'_>,
    helper: &Path,
    others: bool,
) -> Result<HooksState, String> {
    let entry = settings_entry(deps, &user_target())?;
    let (value, _) = settings_now(&entry.path)?;
    let hooks = hooks_of(Level::User, None, &value);
    let on = ENTRIES
        .iter()
        .all(|(event, arg)| present(&hooks, helper, event, arg));
    Ok(HooksState { on, others })
}

/// Sets "Also from other terminals" and keeps it in `notify.json`, written whole.
pub fn notify_others_set_with(config: &Path, flag: &AtomicBool, on: bool) -> Result<(), String> {
    let write = || -> std::io::Result<()> {
        std::fs::create_dir_all(config)?;
        let temp = config.join(format!(".notify.json.{}.tmp", std::process::id()));
        let text = format!("{}\n", json!({ "others": on }));
        let written = std::fs::write(&temp, text)
            .and_then(|()| std::fs::rename(&temp, config.join("notify.json")));
        if written.is_err() {
            let _ = std::fs::remove_file(&temp);
        }
        written
    };
    write().map_err(|e| e.to_string())?;
    flag.store(on, Ordering::SeqCst);
    Ok(())
}

#[tauri::command]
pub async fn notify_hooks_preview(app: AppHandle, on: bool) -> Result<Preview, String> {
    let helper = notify_helper_path()?;
    blocking(app, move |app| {
        ensure_rulings(app, None);
        with_deps(app, |d| notify_hooks_preview_with(d, &helper, on))
    })
    .await
}

#[tauri::command]
pub async fn notify_hooks_apply(app: AppHandle, preview_id: String) -> Result<(), String> {
    blocking(app, move |app| {
        ensure_rulings(app, None);
        match with_deps(app, |d| save_with(d, &preview_id))? {
            ConfigSaved::Saved { .. } => Ok(()),
            ConfigSaved::Conflict => Err(TEXT_CONFLICT.to_string()),
            ConfigSaved::Cancelled => Err(TEXT_NOT_SAVED.to_string()),
            ConfigSaved::Invalid { problems } => Err(problems
                .into_iter()
                .next()
                .map_or_else(|| TEXT_NOT_SAVED.to_string(), |p| p.message)),
        }
    })
    .await
}

#[tauri::command]
pub async fn notify_hooks_state(app: AppHandle) -> Result<HooksState, String> {
    let helper = notify_helper_path()?;
    blocking(app, move |app| {
        let others = app
            .try_state::<AppState>()
            .ok_or(NOT_AVAILABLE)?
            .notify_others
            .load(Ordering::SeqCst);
        with_deps(app, |d| notify_hooks_state_with(d, &helper, others))
    })
    .await
}

#[tauri::command]
pub fn notify_others_set(app: AppHandle, on: bool) -> Result<(), String> {
    let config = app.path().app_config_dir().map_err(|e| e.to_string())?;
    let state = app.try_state::<AppState>().ok_or(NOT_AVAILABLE)?;
    notify_others_set_with(&config, &state.notify_others, on)
}
