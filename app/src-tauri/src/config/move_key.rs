//! Moving a key from a settings file into a connection profile.

use std::path::Path;

use peroun_config::document::{apply, parse};
use peroun_config::limits::{MAX_ENV_VALUE_CHARS, MOVABLE_KEYS};
use peroun_config::mask::MASK;
use peroun_config::{Edit, ItemKind, Level};
use peroun_edit::text::{Encoding, WriteEnds, encode, hash_hex};
use serde_json::Value;

use super::previews::{Held, Then};
use super::types::{
    Backup, ConfigDeps, ConfigTarget, MAX_PROFILE_NAME_CHARS, Preview, TEXT_KEY_BACKUPS_LEFT,
    TEXT_KEY_IN_BOTH, TEXT_KEY_NOT_STORED, TEXT_KEY_PROFILE_LEFT, TEXT_KEY_WARNING, TEXT_MANAGED,
};
use super::write::{decode, preview_then_with, settings_entry, settings_now};
use crate::profiles::{Profile, ProfileKind, check_base_url};
use crate::viewer::access::GONE;

const TEXT_NOT_MOVABLE: &str = "Only the agent's key can be moved to a profile";
const TEXT_NO_VALUE: &str = "This entry has no value to move";
const BASE_URL: &str = "ANTHROPIC_BASE_URL";

// Environment names as the agent reads them: without regard to case on Windows only.
fn movable(name: &str) -> bool {
    MOVABLE_KEYS
        .iter()
        .any(|k| *k == name || (cfg!(windows) && k.eq_ignore_ascii_case(name)))
}

fn checked_name(raw: &str) -> Result<String, String> {
    let name = raw.trim();
    let chars = name.chars().count();
    if (1..=MAX_PROFILE_NAME_CHARS).contains(&chars) && !name.chars().any(char::is_control) {
        Ok(name.to_string())
    } else {
        Err(format!(
            "A profile name needs 1 to {MAX_PROFILE_NAME_CHARS} characters and no control character"
        ))
    }
}

fn key_in<'v>(settings: &'v Value, name: &str) -> Option<&'v str> {
    let value = settings.get("env")?.get(name)?.as_str()?;
    ((1..=MAX_ENV_VALUE_CHARS).contains(&value.chars().count()) && !value.contains(MASK))
        .then_some(value)
}

fn parsed(text: &str) -> Option<Value> {
    parse(text).ok().map(|doc| doc.value().clone())
}

fn kind_of(settings: &Value) -> ProfileKind {
    match settings.get("env").and_then(|e| e.get(BASE_URL)) {
        Some(Value::String(url)) if check_base_url(url).is_ok() => ProfileKind::Gateway {
            base_url: url.clone(),
        },
        _ => ProfileKind::AnthropicApiKey,
    }
}

fn moved(held: &Held) -> Option<(&str, &Profile)> {
    match &held.then {
        Some(Then::MoveKey { name, profile }) => Some((name, profile)),
        _ => None,
    }
}

fn remove_key(name: &str) -> Edit {
    Edit::Remove(vec!["env".to_string(), name.to_string()])
}

pub fn move_key_with(
    deps: &ConfigDeps<'_>,
    item_id: &str,
    name: &str,
    profile_name: &str,
) -> Result<Preview, String> {
    let entry = deps
        .state
        .ids
        .entry(item_id)
        .ok_or_else(|| GONE.to_string())?;
    if matches!(entry.level, Level::Managed | Level::CommandLine) {
        return Err(TEXT_MANAGED.to_string());
    }
    if entry.kind != ItemKind::Settings || !movable(name) {
        return Err(TEXT_NOT_MOVABLE.to_string());
    }
    let shown = checked_name(profile_name)?;
    let folder = match &entry.folder {
        Some(folder) => Some(folder.to_str().ok_or(GONE)?.to_string()),
        None => None,
    };
    let target = ConfigTarget {
        level: entry.level,
        folder,
    };
    if settings_entry(deps, &target)?.path != entry.path {
        return Err(GONE.to_string());
    }
    let (settings, hash) = settings_now(&entry.path)?;
    if key_in(&settings, name).is_none() {
        return Err(TEXT_NO_VALUE.to_string());
    }
    let seed = format!("{}\n{name}\n{}", entry.path.display(), deps.now_ms);
    let profile = Profile {
        id: format!("key-{}", &hash_hex(seed.as_bytes())[..12]),
        name: shown.clone(),
        kind: kind_of(&settings),
        models: None,
        default_model: None,
        has_secret: false,
    };
    let mut edits = vec![remove_key(name)];
    if settings["env"]
        .as_object()
        .is_some_and(|env| env.len() == 1)
    {
        edits.push(Edit::Remove(vec!["env".to_string()]));
    }
    let then = Then::MoveKey {
        name: name.to_string(),
        profile,
    };
    let mut preview = preview_then_with(deps, &target, &edits, hash.as_deref(), Some(then))?;
    if preview.preview_id.is_some() {
        preview
            .warnings
            .push(TEXT_KEY_WARNING.replace("{name}", &shown));
    }
    Ok(preview)
}

/// Stores the key before the file is written; `old` is the bytes the hash check read.
pub fn before_write(deps: &ConfigDeps<'_>, held: &Held, old: Option<&[u8]>) -> Result<(), String> {
    let Some((name, profile)) = moved(held) else {
        return Ok(());
    };
    let settings = old.and_then(decode).as_deref().and_then(parsed);
    let Some(value) = settings.as_ref().and_then(|s| key_in(s, name)) else {
        return Err(TEXT_KEY_NOT_STORED.to_string());
    };
    let stored = deps
        .keys
        .save_key(profile.clone(), value)
        .and_then(|()| deps.keys.read_key(&profile.id))
        .is_ok_and(|back| back.as_deref() == Some(value));
    if stored {
        return Ok(());
    }
    match deps.keys.forget(&profile.id) {
        Ok(()) => Err(TEXT_KEY_NOT_STORED.to_string()),
        Err(_) => Err(TEXT_KEY_PROFILE_LEFT.replace("{name}", &profile.name)),
    }
}

/// The answer for a failure after [`before_write`] succeeded.
pub fn after_write_failed(_deps: &ConfigDeps<'_>, held: &Held, err: String) -> String {
    match moved(held) {
        Some((_, profile)) => TEXT_KEY_IN_BOTH.replace("{name}", &profile.name),
        None => err,
    }
}

fn encoding_of(bytes: &[u8]) -> Encoding {
    match bytes {
        [0xEF, 0xBB, 0xBF, ..] => Encoding::Utf8Bom,
        [0xFF, 0xFE, ..] => Encoding::Utf16Le,
        [0xFE, 0xFF, ..] => Encoding::Utf16Be,
        _ => Encoding::Utf8,
    }
}

// `Err` when the backup may still hold the key.
fn clean_backup(
    deps: &ConfigDeps<'_>,
    path: &Path,
    id: &str,
    name: &str,
    value: Option<&str>,
) -> Result<(), ()> {
    let bytes = deps.state.backups.read(path, id).map_err(|_| ())?;
    let text = decode(&bytes).ok_or(())?;
    // An escaped spelling of the value would hide from a text search, so only a blank text is clean.
    let Some(settings) = parsed(&text) else {
        return if text.trim().is_empty() {
            Ok(())
        } else {
            Err(())
        };
    };
    let found = settings
        .get("env")
        .and_then(|e| e.get(name))
        .and_then(Value::as_str);
    match (found, value) {
        (None, _) => return Ok(()),
        (Some(h), Some(v)) if h != v => return Ok(()),
        (Some(_), Some(_)) => {}
        (Some(_), None) => return Err(()),
    }
    let new = apply(&text, &[remove_key(name)]).map_err(|_| ())?;
    let out = encode(&new, encoding_of(&bytes), WriteEnds::Lf);
    deps.state.backups.replace(path, id, &out).map_err(|_| ())
}

/// Cleans the backups once the file is written; a warning, if any.
pub fn after_write(deps: &ConfigDeps<'_>, held: &Held) -> Option<String> {
    let (name, _) = moved(held)?;
    let path = &held.entry.path;
    let backups = deps.state.backups.list(path);
    // The value comes from the backup of the bytes the key was read from; newest when none matches.
    let bytes_of = |b: &Backup| deps.state.backups.read(path, &b.id).ok();
    let value = backups
        .iter()
        .filter_map(bytes_of)
        .find(|bytes| held.base_hash.as_deref() == Some(hash_hex(bytes).as_str()))
        .or_else(|| backups.first().and_then(bytes_of))
        .and_then(|bytes| decode(&bytes))
        .and_then(|text| parsed(&text))
        .and_then(|s| key_in(&s, name).map(str::to_string));
    let left = backups
        .iter()
        .filter(|b| clean_backup(deps, path, &b.id, name, value.as_deref()).is_err())
        .count();
    (left > 0).then(|| TEXT_KEY_BACKUPS_LEFT.replace("{count}", &left.to_string()))
}
