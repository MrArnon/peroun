//! Config files as files: opening, creating, deleting and restoring them.

use std::fs;
use std::path::{Path, PathBuf};

use peroun_config::document::parse;
use peroun_config::limits::{MAX_NEW_DEPTH, MAX_SETTINGS_BYTES, NAME_PATTERN};
use peroun_config::locations::memory_dir;
use peroun_config::mask::{is_masked, mask, mask_words};
use peroun_config::{ItemKind, Level, Roots};
use peroun_edit::text::{TEXT_LIMIT, hash_hex};
use tauri::{AppHandle, Manager};

use super::consent::off_main_thread;
use super::plugin_items::plugins_folder;
use super::types::{
    Backup, ConfigDeps, ConfigEntry, ConfigTarget, Preview, TEXT_EXISTS, TEXT_IMPORT_OUTSIDE,
    TEXT_LOCAL_KINDS, TEXT_MANAGED, TEXT_NOT_KNOWN, TEXT_OUTSIDE, TEXT_SECRET_FILE,
};
use super::write::{
    check_target, config_route, decode, entry_at, known_folder, previewed, problem, read_capped,
    ruled, ruled_at,
};
use crate::NOT_AVAILABLE;
use crate::editor::save::NOT_SAVED;
use crate::viewer::access::GONE;
use crate::viewer::read::UNREADABLE;

const TEXT_KEYS_USER_ONLY: &str = "Keyboard settings live at the user level only";

const TEXT_BAD_NAME: &str =
    "A name is lower-case letters, digits and hyphens, starting with a letter or a digit";

/// The line that keeps a config path from opening as text, if any: a settings file holding a
/// value the forms would mask.
pub fn text_refused(path: &Path, roots: &Roots, known: &[PathBuf]) -> Option<&'static str> {
    let _routed = config_route(path, roots, known)?;
    let json = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("json"));
    if !json {
        return None;
    }
    let bytes = match read_capped(path, MAX_SETTINGS_BYTES) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return None,
        Err(_) => return Some(TEXT_SECRET_FILE),
    };
    let text = decode(&bytes).unwrap_or_else(|| String::from_utf8_lossy(&bytes).into_owned());
    let secret = match parse(&text) {
        Ok(doc) => is_masked(&mask(doc.value())),
        Err(_) => mask_words(&text) != text,
    };
    secret.then_some(TEXT_SECRET_FILE)
}

fn entry_of(deps: &ConfigDeps<'_>, item_id: &str) -> Result<ConfigEntry, String> {
    deps.state
        .ids
        .entry(item_id)
        .ok_or_else(|| GONE.to_string())
}

fn limit_of(kind: ItemKind) -> usize {
    match kind {
        ItemKind::Settings | ItemKind::Keybindings => MAX_SETTINGS_BYTES,
        _ => usize::try_from(TEXT_LIMIT).unwrap_or(usize::MAX),
    }
}

/// Grants the item's file to the viewer with the `Config` origin; answers its canonical path.
pub fn open_with(deps: &ConfigDeps<'_>, item_id: &str) -> Result<String, String> {
    if item_id.starts_with("plg-") {
        return open_plugin_file(deps, item_id);
    }
    if item_id.starts_with("imp-") {
        return Err(TEXT_IMPORT_OUTSIDE.to_string());
    }
    let entry = entry_of(deps, item_id)?;
    let roots = deps.roots();
    match check_target(&entry.path, &roots, deps.known) {
        Ok(_) | Err(TEXT_MANAGED) => {}
        Err(line) => return Err(line.to_string()),
    }
    if let Some(line) = text_refused(&entry.path, &roots, deps.known) {
        return Err(line.to_string());
    }
    let (_, granted) = deps.viewer.admit_config(&entry.path)?;
    deps.state.ids.pin(item_id);
    Ok(granted.path.to_string_lossy().into_owned())
}

// A plugin's file opens read-only; it is in no `ConfigIds`, so nothing writes it.
fn open_plugin_file(deps: &ConfigDeps<'_>, item_id: &str) -> Result<String, String> {
    let (path, _plugin) = deps.state.plugin_files.file(item_id).ok_or(GONE)?;
    let real = fs::canonicalize(&path).map_err(|_| GONE)?;
    let inside = plugins_folder(&deps.roots().config)
        .is_some_and(|dir| real.starts_with(&dir) && real != dir);
    if !inside {
        return Err(TEXT_OUTSIDE.to_string());
    }
    let (_, granted) = deps.viewer.admit_config(&real)?;
    Ok(granted.path.to_string_lossy().into_owned())
}

// `NAME_PATTERN`: a lower-case letter or digit, then up to its count of those or hyphens.
fn name_rest_max() -> usize {
    NAME_PATTERN
        .rsplit_once(',')
        .and_then(|(_, tail)| tail.split_once('}'))
        .and_then(|(n, _)| n.parse::<usize>().ok())
        .unwrap_or(0)
}

fn valid_name(name: &str) -> bool {
    let rest_max = name_rest_max();
    let mut chars = name.chars();
    let first = chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    first
        && name.chars().count() <= rest_max + 1
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn named_template(name: &str) -> String {
    format!("---\nname: {name}\ndescription: \n---\n\n")
}

// The new item's path and bytes, from its kind and level.
fn new_file(
    deps: &ConfigDeps<'_>,
    target: &ConfigTarget,
    kind: ItemKind,
    name: &str,
) -> Result<(PathBuf, String), String> {
    let config = deps.roots().config;
    let config = fs::canonicalize(&config).unwrap_or(config);
    // Memory belongs to a project folder whatever level the target names.
    let folder = match (target.level, kind) {
        (Level::User, k) if k != ItemKind::Memory => None,
        _ => Some(known_folder(deps, target.folder.as_deref())?),
    };
    let base = folder
        .as_ref()
        .map_or(config.clone(), |k| k.join(".claude"));
    let checked = |name: &str| match valid_name(name) {
        true => Ok(name.to_string()),
        false => Err(TEXT_BAD_NAME.to_string()),
    };
    Ok(match kind {
        ItemKind::Settings => {
            let file = match target.level {
                Level::Local => "settings.local.json",
                _ => "settings.json",
            };
            (base.join(file), "{}\n".to_string())
        }
        ItemKind::Instructions => {
            let path = match (&folder, target.level) {
                (Some(k), Level::Local) => k.join("CLAUDE.local.md"),
                (Some(k), _) => k.join("CLAUDE.md"),
                (None, _) => config.join("CLAUDE.md"),
            };
            (path, String::new())
        }
        ItemKind::Agent => {
            let name = checked(name)?;
            (
                base.join("agents").join(format!("{name}.md")),
                named_template(&name),
            )
        }
        ItemKind::OutputStyle => {
            let name = checked(name)?;
            let path = base.join("output-styles").join(format!("{name}.md"));
            (path, named_template(&name))
        }
        ItemKind::Skill => {
            let name = checked(name)?;
            let path = base.join("skills").join(&name).join("SKILL.md");
            (path, named_template(&name))
        }
        ItemKind::Command => {
            let parts: Vec<&str> = name.split('/').collect();
            if parts.len() > MAX_NEW_DEPTH + 1 {
                return Err(format!(
                    "A command goes at most {MAX_NEW_DEPTH} folders deep"
                ));
            }
            let mut path = base.join("commands");
            for part in &parts {
                path.push(checked(part)?);
            }
            path.set_extension("md");
            (path, "---\ndescription: \n---\n\n".to_string())
        }
        ItemKind::Memory => {
            let k = folder.ok_or(TEXT_NOT_KNOWN)?;
            let name = checked(name)?;
            let shown = crate::viewer::read::plain_path(k);
            (
                memory_dir(&config, &shown).join(format!("{name}.md")),
                String::new(),
            )
        }
        ItemKind::Keybindings => (config.join("keybindings.json"), "{}\n".to_string()),
        ItemKind::SkillFile => return Err(NOT_AVAILABLE.to_string()),
    })
}

pub fn new_with(
    deps: &ConfigDeps<'_>,
    target: &ConfigTarget,
    kind: ItemKind,
    name: &str,
) -> Result<Preview, String> {
    match (target.level, kind) {
        (Level::User, ItemKind::Keybindings) => {}
        (_, ItemKind::Keybindings) => return Err(TEXT_KEYS_USER_ONLY.to_string()),
        (Level::Managed | Level::CommandLine, _) => return Err(TEXT_MANAGED.to_string()),
        (Level::Local, ItemKind::Settings | ItemKind::Instructions) => {}
        (Level::Local, _) => return Err(TEXT_LOCAL_KINDS.to_string()),
        _ => {}
    }
    let (path, text) = new_file(deps, target, kind, name)?;
    check_target(&path, &deps.roots(), deps.known)?;
    let entry = entry_at(deps, &path)?;
    ruled(deps, &entry.path, entry.level)?;
    ruled(deps, &entry.path, target.level)?;
    if fs::symlink_metadata(&entry.path).is_ok() {
        let exists = vec![problem("", TEXT_EXISTS)];
        return previewed(deps, entry, None, None, None, None, false, exists);
    }
    let bytes = text.clone().into_bytes();
    previewed(
        deps,
        entry,
        None,
        None,
        Some((&text, bytes)),
        None,
        true,
        Vec::new(),
    )
    .map(|p| ruled_at(deps, p, target.level))
}

pub fn delete_with(deps: &ConfigDeps<'_>, item_id: &str) -> Result<Preview, String> {
    let entry = entry_of(deps, item_id)?;
    ruled(deps, &entry.path, entry.level)?;
    check_target(&entry.path, &deps.roots(), deps.known)?;
    let bytes = read_capped(&entry.path, limit_of(entry.kind))?.ok_or(GONE)?;
    let old = decode(&bytes).ok_or(UNREADABLE)?;
    let base = Some(hash_hex(&bytes));
    previewed(deps, entry, base, Some(&old), None, None, true, Vec::new())
}

pub fn backups_with(deps: &ConfigDeps<'_>, item_id: &str) -> Result<Vec<Backup>, String> {
    let entry = entry_of(deps, item_id)?;
    Ok(deps.state.backups.list(&entry.path))
}

pub fn restore_with(
    deps: &ConfigDeps<'_>,
    item_id: &str,
    backup_id: &str,
) -> Result<Preview, String> {
    let entry = entry_of(deps, item_id)?;
    ruled(deps, &entry.path, entry.level)?;
    check_target(&entry.path, &deps.roots(), deps.known)?;
    let bytes = deps
        .state
        .backups
        .read(&entry.path, backup_id)
        .map_err(|_| UNREADABLE)?;
    let new = decode(&bytes).ok_or(UNREADABLE)?;
    let current = read_capped(&entry.path, limit_of(entry.kind))?;
    let base = current.as_deref().map(hash_hex);
    let old = current.as_deref().and_then(decode);
    previewed(
        deps,
        entry,
        base,
        old.as_deref(),
        Some((&new, bytes)),
        None,
        true,
        Vec::new(),
    )
}

pub fn forget_backups_with(deps: &ConfigDeps<'_>, item_id: &str) -> Result<(), String> {
    let entry = entry_of(deps, item_id)?;
    deps.state
        .backups
        .forget(&entry.path)
        .map_err(|_| NOT_SAVED.to_string())
}

/// The core's folder dialog; the canonical path picked.
pub fn pick_folder(app: &AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    if !off_main_thread(app) {
        return None;
    }
    let mut dialog = app.dialog().file();
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    let picked = dialog.blocking_pick_folder()?.into_path().ok()?;
    fs::canonicalize(picked)
        .ok()
        .map(|p| p.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_bound_follows_the_pattern() {
        let rest_max = name_rest_max();
        assert!(
            rest_max > 0,
            "NAME_PATTERN no longer ends in a {{m,n}} bound"
        );
        let longest = "a".repeat(rest_max + 1);
        assert!(valid_name(&longest));
        assert!(!valid_name(&format!("{longest}a")));
        assert!(valid_name("a-1"));
        assert!(!valid_name("-a"));
        assert!(!valid_name("A"));
    }
}
