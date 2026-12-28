//! The config write rule: where a config write may land, previews and their saves, and editor
//! saves of config paths.

use std::ffi::OsString;
use std::fs;
use std::path::{Component, Path, PathBuf};

use peroun_cli::mcp::{is_secret_name, is_secret_value};
use peroun_config::applies::changed;
use peroun_config::check::{
    bypass_set, check_markdown, code_keys, guard_keys, lost_guards, markdown_bypass_set,
    markdown_code_keys, new_code, settings,
};
use peroun_config::document::{apply, parse};
use peroun_config::limits::{MAX_SETTINGS_BYTES, MODE_KEYS};
use peroun_config::locations::memory_dir;
use peroun_config::mask::{MASK, is_masked, mask, mask_words, masked_text};
use peroun_config::{Category, CodeKey, Edit, ItemKind, Level, Problem, Roots};
use peroun_edit::save::{Saved, create, save};
use peroun_edit::text::{EditError, Encoding, Stamp, TEXT_LIMIT, encode, hash_hex, load};
use peroun_git::GitError;
use serde_json::Value;

use super::confirm::{confirm_fits, confirm_text};
use super::notice::reach_of;
use super::off::{TEXT_OFF_NOT_KEPT, TEXT_ON_NOT_DROPPED};
use super::previews::{Held, Then};
use super::types::{
    CodeChange, ConfigDeps, ConfigEntry, ConfigSaved, ConfigTarget, Preview, Reach, SettingsEdit,
    TEXT_CONFIRM_TOO_LONG, TEXT_CONFLICT, TEXT_DUPLICATE, TEXT_LINKS_OUT, TEXT_MANAGED,
    TEXT_MASK_SENT, TEXT_NO_BYPASS, TEXT_NOT_KNOWN, TEXT_OUTSIDE, TEXT_REVIEW_EXPIRED,
    TEXT_SKILL_FILES, TEXT_TOO_LARGE, TEXT_UNPLACED, Written,
};
use crate::changes::{ChangeStatus, DiffOp, FileDiff, Hunk};
use crate::editor::save::{CANNOT_SAVE, IN_USE, LINKED, NOT_SAVED, READ_ONLY, SAVE_TOO_LARGE};
use crate::editor::{EditBase, SaveOutcome, WriteEnds};
use crate::viewer::ViewKind;
use crate::viewer::access::GONE;
use crate::viewer::read::{CHANGED, UNREADABLE, display_path, file_facts};

/// At a hidden value only removing, moving and replacing it are taken.
const TEXT_HIDDEN_ONLY: &str = "Hidden values can only be replaced";

/// The root a write lands in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteRoot {
    Config,
    ProjectConfig(PathBuf),
    ProjectInstructions(PathBuf),
}

/// Where a write to `path` may land, by its canonical form, with the known folders of now.
pub fn check_target(
    path: &Path,
    roots: &Roots,
    known: &[PathBuf],
) -> Result<WriteRoot, &'static str> {
    if !path.is_absolute() {
        return Err(TEXT_OUTSIDE);
    }
    let own = lexical(path);
    let real = canonical_form(path);
    let seen = real.as_deref().unwrap_or(&own);
    let managed: Vec<PathBuf> = roots.managed.iter().flat_map(|m| forms(m, true)).collect();
    if managed.iter().any(|m| inside(&own, m) || inside(seen, m)) {
        return Err(TEXT_MANAGED);
    }
    if has_git(&own) || real.as_deref().is_some_and(has_git) {
        return Err(TEXT_OUTSIDE);
    }
    if let Some(root) = real.as_deref().and_then(|r| root_of(r, roots, known, true)) {
        return Ok(root);
    }
    match root_of(&own, roots, known, false) {
        Some(_) => Err(TEXT_LINKS_OUT),
        None => Err(TEXT_OUTSIDE),
    }
}

// The root `path` lies in; `real_only` takes only the canonical forms of the roots.
fn root_of(path: &Path, roots: &Roots, known: &[PathBuf], real_only: bool) -> Option<WriteRoot> {
    let config = forms(&roots.config, !real_only);
    if config
        .iter()
        .any(|c| inside(path, c) && (!real_only || c.is_dir()))
    {
        return Some(WriteRoot::Config);
    }
    for k in known.iter().flat_map(|k| forms(k, !real_only)) {
        let Some(parts) = parts_below(path, &k) else {
            continue;
        };
        if matches!(parts.as_slice(), [name] if is_instructions_name(name)) {
            return Some(WriteRoot::ProjectInstructions(k));
        }
        let last = parts.len().saturating_sub(1);
        if let Some(i) = parts[..last].iter().position(|p| same_name(p, ".claude")) {
            return Some(WriteRoot::ProjectConfig(below(&k, &parts[..i])));
        }
    }
    None
}

/// The canonical form of `path`: for a file that does not exist yet, the canonical form of its
/// nearest existing folder joined with the remaining plain names. `None` past a dangling link.
pub(crate) fn canonical_form(path: &Path) -> Option<PathBuf> {
    let mut rest: Vec<OsString> = Vec::new();
    let mut at = path;
    loop {
        if let Ok(real) = fs::canonicalize(at) {
            if !rest.is_empty() && !real.is_dir() {
                return None;
            }
            return Some(rest.iter().rev().fold(real, |p, name| p.join(name)));
        }
        if fs::symlink_metadata(at).is_ok() {
            return None;
        }
        match at.components().next_back()? {
            Component::Normal(name) => rest.push(name.to_owned()),
            _ => return None,
        }
        at = at.parent()?;
    }
}

// `path` with `.` and `..` taken away by name.
fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

// The canonical form of a root, and the root as given when `given` is set.
fn forms(root: &Path, given: bool) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = fs::canonicalize(root).into_iter().collect();
    if given && !out.contains(&lexical(root)) {
        out.push(lexical(root));
    }
    out
}

fn below(root: &Path, parts: &[String]) -> PathBuf {
    parts
        .iter()
        .fold(root.to_path_buf(), |p, name| p.join(name))
}

fn inside(path: &Path, root: &Path) -> bool {
    path != root && path.starts_with(root)
}

fn has_git(path: &Path) -> bool {
    path.components().any(|c| match c {
        Component::Normal(name) if cfg!(any(target_os = "macos", windows)) => {
            name.eq_ignore_ascii_case(".git")
        }
        Component::Normal(name) => name == ".git",
        _ => false,
    })
}

// The plain names of `path` below `root`, when it lies below it.
fn parts_below(path: &Path, root: &Path) -> Option<Vec<String>> {
    if !inside(path, root) {
        return None;
    }
    path.strip_prefix(root)
        .ok()?
        .components()
        .map(|c| match c {
            Component::Normal(name) => name.to_str().map(str::to_string),
            _ => None,
        })
        .collect()
}

// A config path's level, kind and folder; `Err` for a Markdown file whose folder names no kind.
type Shape = Result<(Level, ItemKind, Option<PathBuf>), ()>;

/// `None` when the path is not a config path; `Err` with the read-only line when it is one that
/// cannot be written. Decided by the canonical path alone.
pub fn config_route(
    path: &Path,
    roots: &Roots,
    known: &[PathBuf],
) -> Option<Result<ConfigEntry, &'static str>> {
    let real = canonical_form(path);
    let shape = real
        .as_deref()
        .and_then(|r| shape_of(r, roots, known, true))
        .or_else(|| shape_of(&lexical(path), roots, known, false))?;
    let checked = check_target(path, roots, known);
    Some(match (shape, checked) {
        (_, Err(line)) => Err(line),
        (Err(()), Ok(_)) => Err(TEXT_UNPLACED),
        (Ok((level, kind, folder)), Ok(_)) => Ok(ConfigEntry {
            path: real.unwrap_or_else(|| lexical(path)),
            level,
            kind,
            folder,
        }),
    })
}

// The file systems of macOS and Windows compare names without regard to case, as the scan does.
const FOLD_CASE: bool = cfg!(any(target_os = "macos", windows));

pub(crate) fn same_name(a: &str, b: &str) -> bool {
    a == b || (FOLD_CASE && a.eq_ignore_ascii_case(b))
}

fn same_os_name(a: &std::ffi::OsStr, b: &str) -> bool {
    a.to_str().is_some_and(|a| same_name(a, b))
}

fn is_skill_file(name: &std::ffi::OsStr) -> bool {
    same_os_name(name, "SKILL.md")
}

fn is_instructions_name(name: &str) -> bool {
    same_name(name, "CLAUDE.md") || same_name(name, "CLAUDE.local.md")
}

fn is_settings_name(name: &str) -> bool {
    let (Some(head), Some(tail)) = (name.get(..8), name.len().checked_sub(5)) else {
        return false;
    };
    same_name(head, "settings") && name.get(tail..).is_some_and(|t| same_name(t, ".json"))
}

fn is_markdown(name: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("md"))
}

fn shape_of(path: &Path, roots: &Roots, known: &[PathBuf], real_only: bool) -> Option<Shape> {
    let name = path.file_name()?.to_str()?;
    let settings = is_settings_name(name);
    let md = is_markdown(name);
    for m in roots.managed.iter().flat_map(|m| forms(m, true)) {
        if inside(path, &m) {
            let json = Path::new(name).extension().is_some_and(|e| e == "json");
            let kind = if md {
                ItemKind::Instructions
            } else {
                ItemKind::Settings
            };
            return (md || json).then_some(Ok((Level::Managed, kind, None)));
        }
    }
    let known_real: Vec<PathBuf> = known
        .iter()
        .filter_map(|k| fs::canonicalize(k).ok())
        .collect();
    for config in forms(&roots.config, !real_only) {
        if let Some(parts) = parts_below(path, &config) {
            return config_shape(&parts, settings, md, &config, &known_real);
        }
    }
    for k in known.iter().flat_map(|k| forms(k, !real_only)) {
        if let Some(parts) = parts_below(path, &k)
            && let Some(shape) = known_shape(&parts, settings, md, &k)
        {
            return Some(shape);
        }
    }
    None
}

fn config_shape(
    parts: &[String],
    settings: bool,
    md: bool,
    config: &Path,
    known: &[PathBuf],
) -> Option<Shape> {
    let user = |kind| Some(Ok((Level::User, kind, None)));
    let (first, rest) = parts.split_first()?;
    if rest.is_empty() {
        return match first.as_str() {
            _ if settings => user(ItemKind::Settings),
            name if is_instructions_name(name) => user(ItemKind::Instructions),
            _ if md => Some(Err(())),
            _ => None,
        };
    }
    if !settings && !md {
        return None;
    }
    let dir = [
        "agents",
        "commands",
        "skills",
        "output-styles",
        "rules",
        "projects",
    ]
    .into_iter()
    .find(|d| same_name(first, d))
    .unwrap_or_default();
    let kind = match (dir, rest.len()) {
        ("agents" | "commands" | "skills" | "output-styles" | "rules", _) if settings => {
            return user(ItemKind::Settings);
        }
        ("agents", 1) => ItemKind::Agent,
        ("commands", _) => ItemKind::Command,
        ("skills", n) if n >= 2 => ItemKind::Skill,
        ("output-styles", 1) => ItemKind::OutputStyle,
        ("rules", _) => ItemKind::Instructions,
        ("agents" | "skills" | "output-styles", _) => return Some(Err(())),
        ("projects", 3) if same_name(&rest[1], "memory") && md => {
            let folder = config.join("projects").join(&rest[0]).join("memory");
            let owner = known.iter().find(|k| {
                memory_dir(config, &crate::viewer::read::plain_path(k.to_path_buf())) == folder
            });
            return Some(owner.map_or(Err(()), |k| {
                Ok((Level::Project, ItemKind::Memory, Some(k.clone())))
            }));
        }
        _ => return None,
    };
    user(kind)
}

fn known_shape(parts: &[String], settings: bool, md: bool, k: &Path) -> Option<Shape> {
    let name = parts.last()?;
    let local = same_name(name, "settings.local.json") || same_name(name, "CLAUDE.local.md");
    let level = if local { Level::Local } else { Level::Project };
    if parts.len() == 1 {
        let instructions = is_instructions_name(name);
        return instructions.then(|| Ok((level, ItemKind::Instructions, Some(k.to_path_buf()))));
    }
    let i = parts[..parts.len() - 1]
        .iter()
        .position(|p| same_name(p, ".claude"))?;
    let folder = Some(below(k, &parts[..i]));
    if settings {
        return Some(Ok((level, ItemKind::Settings, folder)));
    }
    if !md {
        return None;
    }
    let inner = &parts[i + 1..];
    let kind = match inner {
        [name] if is_instructions_name(name) => ItemKind::Instructions,
        [dir, _] if same_name(dir, "agents") => ItemKind::Agent,
        [dir, _, ..] if same_name(dir, "commands") => ItemKind::Command,
        [dir, _, _, ..] if same_name(dir, "skills") => ItemKind::Skill,
        [dir, _] if same_name(dir, "output-styles") => ItemKind::OutputStyle,
        [dir, _, ..] if same_name(dir, "rules") => ItemKind::Instructions,
        _ => return Some(Err(())),
    };
    Some(Ok((level, kind, folder)))
}

/// The checks of one write: problems, the code changes to confirm, the secret-looking names and
/// what changed, with both texts masked for the diff.
pub(crate) struct Review {
    pub problems: Vec<Problem>,
    pub warnings: Vec<String>,
    pub changes: Vec<CodeChange>,
    pub secrets: Vec<String>,
    pub categories: Vec<Category>,
    pub old_masked: Option<String>,
    pub new_masked: Option<String>,
}

pub(crate) fn problem(path: &str, message: &str) -> Problem {
    Problem {
        path: path.to_string(),
        message: message.to_string(),
    }
}

fn level_word(level: Level) -> &'static str {
    match level {
        Level::Managed => "Managed",
        Level::CommandLine => "Command line",
        Level::Local => "Local",
        Level::Project => "Project",
        Level::User => "User",
    }
}

fn parsed(text: Option<&str>) -> Option<Value> {
    parse(text?).ok().map(|doc| doc.value().clone())
}

/// `old` and `new` are the file's text now and after the write; `None` for a file that does not
/// exist or is deleted.
pub(crate) fn review(
    deps: &ConfigDeps<'_>,
    entry: &ConfigEntry,
    old: Option<&str>,
    new: Option<&str>,
) -> Review {
    let mut problems = Vec::new();
    let mut warnings = Vec::new();
    let (keys, secrets, categories) = if entry.kind == ItemKind::Settings {
        let old_value = parsed(old);
        let new_value = match new {
            Some(text) => settings_problems(text, old_value.as_ref(), &mut problems),
            None => None,
        };
        let old_code = old_value.as_ref().map(code_keys).unwrap_or_default();
        let new_code_keys = new_value.as_ref().map(code_keys).unwrap_or_default();
        let added = new_code(&old_code, &new_code_keys);
        let old_guards = old_value.as_ref().map(guard_keys).unwrap_or_default();
        let new_guards = new_value.as_ref().map(guard_keys).unwrap_or_default();
        let lost: Vec<CodeKey> = lost_guards(&old_guards, &new_guards)
            .into_iter()
            .filter(|g| {
                !(MODE_KEYS.contains(&g.key.as_str()) && added.iter().any(|a| a.key == g.key))
            })
            .collect();
        let empty = Value::Object(serde_json::Map::new());
        let categories = changed(
            old_value.as_ref().unwrap_or(&empty),
            new_value.as_ref().unwrap_or(&empty),
        );
        let secrets = secret_names(old_value.as_ref(), new_value.as_ref());
        let mut keys: Vec<(CodeKey, bool)> = added.into_iter().map(|k| (k, false)).collect();
        keys.extend(lost.into_iter().map(|k| (k, true)));
        let own = keys
            .iter()
            .any(|(k, lost)| *lost && k.key == "disableAllHooks");
        if !own
            && let Some(was) =
                hooks_turn_back_on(deps, entry, old_value.as_ref(), new_value.as_ref())
        {
            keys.push((was, true));
        }
        (keys, secrets, categories)
    } else {
        if let Some(text) = new {
            let (found, warned) = check_markdown(entry.kind, &item_name(entry), text);
            warnings.extend(warned);
            // A new item's template leaves its fields for the owner to fill in.
            for found in found {
                match old.is_none() && (found.path == "name" || found.path == "description") {
                    true => warnings.push(found.message),
                    false => problems.push(found),
                }
            }
            if markdown_bypass_set(old, text) {
                problems.push(problem("permissionMode", TEXT_NO_BYPASS));
            }
        } else if skill_has_other_files(entry) {
            problems.push(problem("", TEXT_SKILL_FILES));
        }
        let old_keys = old
            .map(|t| markdown_code_keys(entry.kind, t))
            .unwrap_or_default();
        let new_keys = new
            .map(|t| markdown_code_keys(entry.kind, t))
            .unwrap_or_default();
        let keys = new_code(&old_keys, &new_keys)
            .into_iter()
            .map(|k| (k, false))
            .collect();
        (
            keys,
            Vec::new(),
            kind_category(entry.kind).into_iter().collect(),
        )
    };
    let mut changes: Vec<CodeChange> = keys
        .iter()
        .map(|(k, _)| CodeChange {
            place: format!("{} at {} level", k.place, level_word(entry.level)),
            text: k.text.clone(),
        })
        .collect();
    if let Some(at) = keys
        .iter()
        .position(|(k, lost)| *lost && k.key == "disableAllHooks")
    {
        let new_value = if entry.kind == ItemKind::Settings {
            parsed(new)
        } else {
            None
        };
        let hooks = hook_commands(deps, entry, new_value.as_ref());
        list_hooks(&mut changes, at, &hooks);
    }
    let masked = |text: Option<&str>| text.map(|t| masked_any(entry.kind, t));
    Review {
        problems,
        warnings,
        changes,
        secrets,
        categories,
        old_masked: masked(old),
        new_masked: masked(new),
    }
}

// The problems of a settings text; its value when it parses.
fn settings_problems(
    text: &str,
    old: Option<&Value>,
    problems: &mut Vec<Problem>,
) -> Option<Value> {
    if text.len() > MAX_SETTINGS_BYTES {
        problems.push(problem("", TEXT_TOO_LARGE));
        return None;
    }
    let doc = match parse(text) {
        Ok(doc) => doc,
        Err(e) => {
            let line = format!("Line {}, column {}: {}", e.line, e.column, e.message);
            problems.push(problem("", &line));
            return None;
        }
    };
    if let Some(key) = doc.duplicate_key() {
        problems.push(duplicate_problem(&key));
    }
    let value = doc.value().clone();
    problems.extend(settings(&value).0);
    for path in bypass_set(old, &value) {
        problems.push(problem(&path, TEXT_NO_BYPASS));
    }
    Some(value)
}

/// A duplicated key's path with what looks like a secret in it masked: each such name, and from
/// the last place a secret starts when it holds dots of its own.
pub(crate) fn shown_key(key: &str) -> String {
    let mut parts: Vec<String> = key.split('.').map(str::to_string).collect();
    for part in &mut parts {
        if is_secret_value(part) {
            *part = MASK.to_string();
        }
    }
    let starts: Vec<usize> = std::iter::once(0)
        .chain(key.match_indices('.').map(|(i, _)| i + 1))
        .collect();
    if let Some(k) = starts.iter().rposition(|&at| is_secret_value(&key[at..])) {
        parts.truncate(k);
        parts.push(MASK.to_string());
    }
    parts.join(".")
}

pub(crate) fn duplicate_problem(key: &str) -> Problem {
    let shown = shown_key(key);
    problem(&shown, &TEXT_DUPLICATE.replace("{key}", &shown))
}

// `env` values added or changed whose name or value looks like a secret.
fn secret_names(old: Option<&Value>, new: Option<&Value>) -> Vec<String> {
    let env = |v: Option<&Value>| {
        v.and_then(|v| v.get("env"))
            .and_then(Value::as_object)
            .cloned()
    };
    let old_env = env(old).unwrap_or_default();
    env(new)
        .unwrap_or_default()
        .into_iter()
        .filter(|(name, value)| {
            old_env.get(name) != Some(value)
                && (is_secret_name(name) || value.as_str().is_some_and(is_secret_value))
        })
        .map(|(name, _)| name)
        .collect()
}

// The name a Markdown item goes by: its file's stem, or a skill's folder for `SKILL.md`.
fn item_name(entry: &ConfigEntry) -> String {
    let stem = |p: &Path| p.file_stem().map(|s| s.to_string_lossy().into_owned());
    let skill = entry.kind == ItemKind::Skill && entry.path.file_name().is_some_and(is_skill_file);
    let named = if skill {
        entry.path.parent().and_then(stem)
    } else {
        stem(&entry.path)
    };
    named.unwrap_or_default()
}

fn skill_has_other_files(entry: &ConfigEntry) -> bool {
    if entry.kind != ItemKind::Skill || !entry.path.file_name().is_some_and(is_skill_file) {
        return false;
    }
    let Some(folder) = entry.path.parent() else {
        return true;
    };
    fs::read_dir(folder).map_or(true, |entries| {
        entries.flatten().any(|e| !is_skill_file(&e.file_name()))
    })
}

fn kind_category(kind: ItemKind) -> Option<Category> {
    match kind {
        ItemKind::Settings => None,
        ItemKind::Instructions => Some(Category::Instructions),
        ItemKind::Memory => Some(Category::Memory),
        ItemKind::Agent => Some(Category::Agents),
        ItemKind::Command => Some(Category::Commands),
        ItemKind::Skill => Some(Category::Skills),
        ItemKind::OutputStyle => Some(Category::OutputStyles),
    }
}

// Whether all hooks are off by the merged `disableAllHooks`: the highest level that sets it.
fn hooks_off(levels: &[Option<Value>]) -> Option<&Value> {
    let set = levels
        .iter()
        .rev()
        .find_map(|v| v.as_ref()?.get("disableAllHooks").filter(|v| !v.is_null()))?;
    let on = !matches!(set, Value::Bool(false)) && set.as_str() != Some("");
    on.then_some(set)
}

// The guard lost when the write makes a lower level's `disableAllHooks` lose to a higher one:
// for a user file, in every known folder; for a project or local file, in its own folder.
fn hooks_turn_back_on(
    deps: &ConfigDeps<'_>,
    entry: &ConfigEntry,
    old: Option<&Value>,
    new: Option<&Value>,
) -> Option<CodeKey> {
    let roots = deps.roots();
    let folders: Vec<Option<PathBuf>> = match (entry.level, &entry.folder) {
        (Level::User, _) => std::iter::once(None)
            .chain(
                deps.known
                    .iter()
                    .filter_map(|k| fs::canonicalize(k).ok())
                    .map(Some),
            )
            .collect(),
        (Level::Project | Level::Local, Some(folder)) => vec![Some(folder.clone())],
        _ => return None,
    };
    let read = |file: &Path| {
        read_capped(file, MAX_SETTINGS_BYTES)
            .ok()
            .flatten()
            .and_then(|bytes| parsed(decode(&bytes).as_deref()))
    };
    for folder in folders {
        let mut files = vec![roots.config.join("settings.json")];
        if let Some(k) = &folder {
            let claude = k.join(".claude");
            files.extend([
                claude.join("settings.json"),
                claude.join("settings.local.json"),
            ]);
        }
        let mut before = Vec::new();
        let mut after = Vec::new();
        for file in files {
            let real = canonical_form(&file).unwrap_or(file);
            if real == entry.path {
                before.push(old.cloned());
                after.push(new.cloned());
            } else {
                let value = read(&real);
                before.push(value.clone());
                after.push(value);
            }
        }
        if let Some(was) = hooks_off(&before)
            && hooks_off(&after).is_none()
        {
            return Some(CodeKey {
                place: "All hooks turn back on".to_string(),
                key: "disableAllHooks".to_string(),
                text: was.to_string(),
            });
        }
    }
    None
}

// The hook commands all hooks turning back on reaches, each cut to its first line: the user
// level's file, then each known folder's project and local files, read now; the file being
// written as it will be.
fn hook_commands(deps: &ConfigDeps<'_>, entry: &ConfigEntry, new: Option<&Value>) -> Vec<String> {
    let roots = deps.roots();
    let mut files = vec![roots.config.join("settings.json")];
    for k in deps.known.iter().filter_map(|k| fs::canonicalize(k).ok()) {
        let claude = k.join(".claude");
        files.extend([
            claude.join("settings.json"),
            claude.join("settings.local.json"),
        ]);
    }
    let mut seen: Vec<PathBuf> = Vec::new();
    let mut out = Vec::new();
    for file in files {
        let real = canonical_form(&file).unwrap_or(file);
        if seen.contains(&real) {
            continue;
        }
        let value = if real == entry.path {
            new.cloned()
        } else {
            read_capped(&real, MAX_SETTINGS_BYTES)
                .ok()
                .flatten()
                .and_then(|bytes| parsed(decode(&bytes).as_deref()))
        };
        seen.push(real);
        let keys = value.as_ref().map(code_keys).unwrap_or_default();
        out.extend(
            keys.into_iter()
                .filter(|k| k.key.starts_with("hooks."))
                .map(|k| k.text.lines().next().unwrap_or_default().to_string()),
        );
    }
    out
}

// As many hooks as the dialog shows whole, then a line for the rest.
fn list_hooks(changes: &mut [CodeChange], at: usize, hooks: &[String]) {
    if hooks.is_empty() {
        return;
    }
    let text = |n: usize| {
        let mut lines: Vec<String> = hooks[..n].to_vec();
        if n < hooks.len() {
            lines.push(format!("and {} more hooks", hooks.len() - n));
        }
        lines.join("\n")
    };
    let fits = |changes: &mut [CodeChange], n: usize| {
        changes[at].text = text(n);
        confirm_fits(&confirm_text(changes))
    };
    let mut n = 0;
    while n < hooks.len() && fits(changes, n + 1) {
        n += 1;
    }
    changes[at].text = text(n);
}

// The text with what looks like a secret masked: by value for a settings file that parses,
// word by word for the rest.
fn masked_any(kind: ItemKind, text: &str) -> String {
    if kind == ItemKind::Settings
        && let Ok(doc) = parse(text)
    {
        return masked_text(&doc);
    }
    text.split_inclusive('\n').map(mask_words).collect()
}

/// UTF-8, with or without its mark, or UTF-16 with its mark.
pub(crate) fn decode(bytes: &[u8]) -> Option<String> {
    let utf16 = |rest: &[u8], le: bool| {
        let (pairs, odd) = rest.as_chunks::<2>();
        if !odd.is_empty() {
            return None;
        }
        let units: Vec<u16> = pairs
            .iter()
            .map(|pair| match le {
                true => u16::from_le_bytes(*pair),
                false => u16::from_be_bytes(*pair),
            })
            .collect();
        String::from_utf16(&units).ok()
    };
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8(rest.to_vec()).ok();
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return utf16(rest, true);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return utf16(rest, false);
    }
    String::from_utf8(bytes.to_vec()).ok()
}

/// The file's bytes up to `limit`; `None` when it does not exist.
pub(crate) fn read_capped(path: &Path, limit: usize) -> Result<Option<Vec<u8>>, &'static str> {
    use std::io::Read;
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(UNREADABLE),
        Ok(meta) if !meta.is_file() => return Err(UNREADABLE),
        Ok(_) => {}
    }
    let file = fs::File::open(path).map_err(|_| UNREADABLE)?;
    let mut bytes = Vec::new();
    let cap = u64::try_from(limit).unwrap_or(u64::MAX).saturating_add(1);
    file.take(cap)
        .read_to_end(&mut bytes)
        .map_err(|_| UNREADABLE)?;
    if bytes.len() > limit {
        return Err(TEXT_TOO_LARGE);
    }
    Ok(Some(bytes))
}

fn label_of(entry: &ConfigEntry) -> String {
    let name = entry
        .path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    format!("{name} ({})", level_word(entry.level))
}

// The diff of the masked texts, by git outside any repository, in a private scratch folder; by
// the core's own line diff when git is missing or fails.
fn masked_diff(label: &str, old: Option<&str>, new: Option<&str>) -> FileDiff {
    text_diff(crate::files::git_program().as_deref(), label, old, new)
}

/// The diff of two texts, by `git` when given, else or when it fails by an in-process line diff.
pub fn text_diff(
    git: Option<&Path>,
    label: &str,
    old: Option<&str>,
    new: Option<&str>,
) -> FileDiff {
    let by_git = git.and_then(|git| git_diff(git, old, new));
    let mut diff = by_git.unwrap_or_else(|| {
        let hunks = line_diff(old.unwrap_or_default(), new.unwrap_or_default());
        FileDiff {
            path: String::new(),
            status: ChangeStatus::Modified,
            binary: false,
            too_large: hunks.is_none(),
            hunks: hunks.unwrap_or_default(),
        }
    });
    diff.path = label.to_string();
    diff.status = match (old, new) {
        (None, _) => ChangeStatus::Added,
        (_, None) => ChangeStatus::Deleted,
        _ => ChangeStatus::Modified,
    };
    diff
}

fn git_diff(git: &Path, old: Option<&str>, new: Option<&str>) -> Option<FileDiff> {
    let dir = scratch_dir()?;
    let (a, b) = (dir.join("old"), dir.join("new"));
    let written = fs::write(&a, old.unwrap_or_default())
        .and_then(|()| fs::write(&b, new.unwrap_or_default()));
    let result = written.ok().and_then(|()| {
        match peroun_git::diff_no_index(git, &dir, &a, &b, peroun_git::DEFAULT_LIMITS) {
            Ok(diff) => Some(FileDiff::from(diff)),
            Err(GitError::TooLarge) => Some(FileDiff {
                path: String::new(),
                status: ChangeStatus::Modified,
                binary: false,
                too_large: true,
                hunks: Vec::new(),
            }),
            Err(_) => None,
        }
    });
    let _ = fs::remove_dir_all(&dir);
    result
}

// Lines of context around each change, as git shows them.
const CONTEXT: usize = 3;
// The most cells the line table may take before the diff is shown as too large.
const MAX_DIFF_CELLS: usize = 4_000_000;

// A line as shown: without its line end, so a last line without one still differs.
fn shown_line(line: &str) -> String {
    let line = line.strip_suffix('\n').unwrap_or(line);
    line.strip_suffix('\r').unwrap_or(line).to_string()
}

/// The hunks between two texts by their longest common lines, with git's context and headers;
/// `None` when the changed middle is too large to compare.
pub fn line_diff(old: &str, new: &str) -> Option<Vec<Hunk>> {
    let a: Vec<&str> = old.split_inclusive('\n').collect();
    let b: Vec<&str> = new.split_inclusive('\n').collect();
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..]
        .iter()
        .rev()
        .zip(b[head..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (mid_a, mid_b) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    let cells = (mid_a.len() + 1).checked_mul(mid_b.len() + 1)?;
    if cells > MAX_DIFF_CELLS {
        return None;
    }
    let width = mid_b.len() + 1;
    let mut table = vec![0u32; cells];
    for i in (0..mid_a.len()).rev() {
        for j in (0..mid_b.len()).rev() {
            table[i * width + j] = if mid_a[i] == mid_b[j] {
                table[(i + 1) * width + j + 1] + 1
            } else {
                table[(i + 1) * width + j].max(table[i * width + j + 1])
            };
        }
    }
    let mut ops: Vec<(DiffOp, &str)> = a[..head].iter().map(|l| (DiffOp::Context, *l)).collect();
    let (mut i, mut j) = (0, 0);
    while i < mid_a.len() || j < mid_b.len() {
        if i < mid_a.len() && j < mid_b.len() && mid_a[i] == mid_b[j] {
            ops.push((DiffOp::Context, mid_a[i]));
            (i, j) = (i + 1, j + 1);
        } else if j == mid_b.len()
            || (i < mid_a.len() && table[(i + 1) * width + j] >= table[i * width + j + 1])
        {
            ops.push((DiffOp::Removed, mid_a[i]));
            i += 1;
        } else {
            ops.push((DiffOp::Added, mid_b[j]));
            j += 1;
        }
    }
    ops.extend(a[a.len() - tail..].iter().map(|l| (DiffOp::Context, *l)));
    Some(hunks_of(&ops))
}

fn hunks_of(ops: &[(DiffOp, &str)]) -> Vec<Hunk> {
    let changed: Vec<usize> = (0..ops.len())
        .filter(|&k| ops[k].0 != DiffOp::Context)
        .collect();
    let mut spans: Vec<(usize, usize)> = Vec::new();
    for k in changed {
        let (from, to) = (k.saturating_sub(CONTEXT), (k + CONTEXT + 1).min(ops.len()));
        match spans.last_mut() {
            Some(last) if from <= last.1 => last.1 = to,
            _ => spans.push((from, to)),
        }
    }
    let (mut old_no, mut new_no, mut at) = (1u32, 1u32, 0usize);
    let mut out = Vec::new();
    for (from, to) in spans {
        for (op, _) in &ops[at..from] {
            old_no += u32::from(*op != DiffOp::Added);
            new_no += u32::from(*op != DiffOp::Removed);
        }
        let (old_start, new_start) = (old_no, new_no);
        let mut lines = Vec::new();
        for (op, text) in &ops[from..to] {
            let old = (*op != DiffOp::Added).then_some(old_no);
            let new = (*op != DiffOp::Removed).then_some(new_no);
            old_no += u32::from(old.is_some());
            new_no += u32::from(new.is_some());
            lines.push(peroun_git::DiffLine {
                op: match op {
                    DiffOp::Context => ' ',
                    DiffOp::Removed => '-',
                    DiffOp::Added => '+',
                },
                text: shown_line(text),
                old_no: old,
                new_no: new,
            });
        }
        let (old_lines, new_lines) = (old_no - old_start, new_no - new_start);
        let start = |s: u32, n: u32| if n == 0 { s - 1 } else { s };
        let range = |s: u32, n: u32| match n {
            1 => format!("{s}"),
            _ => format!("{},{n}", start(s, n)),
        };
        out.push(Hunk::from(peroun_git::Hunk {
            old_start: start(old_start, old_lines),
            old_lines,
            new_start: start(new_start, new_lines),
            new_lines,
            header: format!(
                "@@ -{} +{} @@",
                range(old_start, old_lines),
                range(new_start, new_lines)
            ),
            lines,
        }));
        at = to;
    }
    out
}

fn scratch_dir() -> Option<PathBuf> {
    let seed = format!(
        "{:?}{:?}",
        std::time::SystemTime::now(),
        std::thread::current().id()
    );
    #[cfg(unix)]
    let builder = {
        let mut builder = fs::DirBuilder::new();
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder
    };
    #[cfg(not(unix))]
    let builder = fs::DirBuilder::new();
    for n in 0..8u8 {
        let hex = hash_hex(format!("{seed}{n}{}", std::process::id()).as_bytes());
        let dir = std::env::temp_dir().join(format!("peroun-config-{}", &hex[..16]));
        if builder.create(&dir).is_ok() {
            return Some(dir);
        }
    }
    None
}

/// The answer of a preview: its problems, code changes masked word by word, the masked diff, and
/// an id holding the exact bytes when there are no problems and `hold` is set.
#[allow(clippy::too_many_arguments)]
pub(crate) fn previewed(
    deps: &ConfigDeps<'_>,
    entry: ConfigEntry,
    base_hash: Option<String>,
    old: Option<&str>,
    new: Option<(&str, Vec<u8>)>,
    then: Option<Then>,
    hold: bool,
    mut problems: Vec<Problem>,
) -> Result<Preview, String> {
    let review = review(deps, &entry, old, new.as_ref().map(|(text, _)| *text));
    problems.extend(review.problems);
    let label = label_of(&entry);
    let diff = masked_diff(
        &label,
        review.old_masked.as_deref(),
        review.new_masked.as_deref(),
    );
    let written = Written {
        level: entry.level,
        folder: entry.folder.clone(),
        kind: entry.kind,
        categories: review.categories,
    };
    let commands = review
        .changes
        .iter()
        .map(|c| format!("{}: {}", c.place, mask_words(&c.text)))
        .collect();
    let path = display_path(&entry.path);
    let preview_id = (hold && problems.is_empty()).then(|| {
        let held = Held {
            entry,
            base_hash,
            bytes: new.map(|(_, bytes)| bytes),
            then,
        };
        deps.state.previews.hold(held, deps.now_ms)
    });
    Ok(Preview {
        preview_id,
        label,
        path,
        diff,
        problems,
        warnings: review.warnings,
        commands,
        reach: reach_of(&written, deps.live),
    })
}

fn conflict_preview(entry: &ConfigEntry) -> Preview {
    let label = label_of(entry);
    Preview {
        preview_id: None,
        diff: FileDiff {
            path: label.clone(),
            status: ChangeStatus::Modified,
            binary: false,
            too_large: false,
            hunks: Vec::new(),
        },
        label,
        path: display_path(&entry.path),
        problems: vec![problem("", TEXT_CONFLICT)],
        warnings: Vec::new(),
        commands: Vec::new(),
        reach: Reach::default(),
    }
}

/// The canonical form of `folder` when it is one of the known folders.
pub(crate) fn known_folder(deps: &ConfigDeps<'_>, folder: Option<&str>) -> Result<PathBuf, String> {
    let real = folder
        .and_then(|f| fs::canonicalize(f).ok())
        .ok_or(TEXT_NOT_KNOWN)?;
    deps.known
        .iter()
        .filter_map(|k| fs::canonicalize(k).ok())
        .find(|k| *k == real)
        .ok_or_else(|| TEXT_NOT_KNOWN.to_string())
}

/// The entry of `path` when a write may land there.
pub(crate) fn entry_at(deps: &ConfigDeps<'_>, path: &Path) -> Result<ConfigEntry, String> {
    match config_route(path, &deps.roots(), deps.known) {
        Some(Ok(entry)) => Ok(entry),
        Some(Err(line)) => Err(line.to_string()),
        None => Err(TEXT_OUTSIDE.to_string()),
    }
}

pub(crate) fn settings_entry(
    deps: &ConfigDeps<'_>,
    target: &ConfigTarget,
) -> Result<ConfigEntry, String> {
    let path = match target.level {
        Level::Managed | Level::CommandLine => return Err(TEXT_MANAGED.to_string()),
        Level::User => deps.roots().config.join("settings.json"),
        Level::Project => known_folder(deps, target.folder.as_deref())?
            .join(".claude")
            .join("settings.json"),
        Level::Local => known_folder(deps, target.folder.as_deref())?
            .join(".claude")
            .join("settings.local.json"),
    };
    check_target(&path, &deps.roots(), deps.known)?;
    entry_at(deps, &path)
}

// What a settings file holds now: its text, encoding and hash; `None` when it does not exist.
struct Current {
    text: String,
    encoding: Encoding,
    hash: String,
}

fn current_settings(path: &Path) -> Result<Option<Current>, String> {
    let Some(bytes) = read_capped(path, MAX_SETTINGS_BYTES)? else {
        return Ok(None);
    };
    let encoding = match bytes.as_slice() {
        [0xEF, 0xBB, 0xBF, ..] => Encoding::Utf8Bom,
        [0xFF, 0xFE, ..] => Encoding::Utf16Le,
        [0xFE, 0xFF, ..] => Encoding::Utf16Be,
        _ => Encoding::Utf8,
    };
    Ok(Some(Current {
        text: decode(&bytes).ok_or(UNREADABLE)?,
        encoding,
        hash: hash_hex(&bytes),
    }))
}

/// A settings file's value and hash now, for edits the core makes: `{}` and no hash for a file
/// that does not exist, `null` for one that does not parse.
pub(crate) fn settings_now(path: &Path) -> Result<(Value, Option<String>), String> {
    let current = current_settings(path)?;
    let value = match &current {
        None => Value::Object(serde_json::Map::new()),
        Some(c) => parsed(Some(&c.text)).unwrap_or(Value::Null),
    };
    Ok((value, current.map(|c| c.hash)))
}

fn holds_mask(value: &Value) -> bool {
    match value {
        Value::String(s) => s.contains(MASK),
        Value::Array(items) => items.iter().any(holds_mask),
        Value::Object(map) => map.iter().any(|(k, v)| k.contains(MASK) || holds_mask(v)),
        _ => false,
    }
}

// Whether the value at `path`, or a value it lies under, is masked now: the value itself when
// masked in part, a value above it only when masked whole.
fn masked_at(old: &Value, path: &[String]) -> bool {
    let mut at = old;
    for (i, key) in path.iter().enumerate() {
        let Some(next) = at.get(key) else {
            return false;
        };
        at = next;
        let rebuilt = path[..=i]
            .iter()
            .rev()
            .fold(at.clone(), |v, k| serde_json::json!({ k: v }));
        let shown = mask(&rebuilt);
        if i + 1 == path.len() {
            return is_masked(&shown);
        }
        let mut leaf = &shown;
        let mut hidden = false;
        for _ in 0..=i {
            let Some((k, v)) = leaf.as_object().and_then(|m| m.iter().next()) else {
                break;
            };
            hidden |= k.contains(MASK);
            leaf = v;
        }
        if hidden || leaf.as_str() == Some(MASK) {
            return true;
        }
    }
    false
}

fn edit_path(edit: &SettingsEdit) -> &[String] {
    match edit {
        SettingsEdit::Set { path, .. }
        | SettingsEdit::Insert { path, .. }
        | SettingsEdit::Remove { path }
        | SettingsEdit::RemoveAt { path, .. }
        | SettingsEdit::Move { path, .. }
        | SettingsEdit::ReplaceHidden { path, .. } => path,
    }
}

// The webview's edits as the core's, refused where they hold the mask or touch a hidden value
// other than to remove, move or replace it.
fn from_webview(edits: &[SettingsEdit], old: Option<&Value>) -> Result<Vec<Edit>, String> {
    let mut out = Vec::with_capacity(edits.len());
    for edit in edits {
        let sent = match edit {
            SettingsEdit::Set { value, .. } | SettingsEdit::Insert { value, .. } => {
                holds_mask(value)
            }
            SettingsEdit::ReplaceHidden { value, .. } => value.contains(MASK),
            _ => false,
        } || edit_path(edit).iter().any(|p| p.contains(MASK));
        if sent {
            return Err(TEXT_MASK_SENT.to_string());
        }
    }
    for edit in edits {
        let (path, keeps) = match edit {
            SettingsEdit::Set { path, .. } | SettingsEdit::Insert { path, .. } => (path, false),
            SettingsEdit::Remove { path }
            | SettingsEdit::RemoveAt { path, .. }
            | SettingsEdit::Move { path, .. }
            | SettingsEdit::ReplaceHidden { path, .. } => (path, true),
        };
        if !keeps && old.is_some_and(|old| masked_at(old, path)) {
            return Err(TEXT_HIDDEN_ONLY.to_string());
        }
        out.push(match edit.clone() {
            SettingsEdit::Set { path, value } => Edit::Set(path, value),
            SettingsEdit::Remove { path } => Edit::Remove(path),
            SettingsEdit::Insert { path, index, value } => Edit::Insert(path, index, value),
            SettingsEdit::RemoveAt { path, index } => Edit::RemoveAt(path, index),
            SettingsEdit::Move { path, from, to } => Edit::Move(path, from, to),
            SettingsEdit::ReplaceHidden { path, value } => Edit::Set(path, Value::String(value)),
        });
    }
    Ok(out)
}

pub fn preview_with(
    deps: &ConfigDeps<'_>,
    target: &ConfigTarget,
    edits: &[SettingsEdit],
    base_hash: Option<&str>,
) -> Result<Preview, String> {
    let entry = settings_entry(deps, target)?;
    let current = current_settings(&entry.path)?;
    let old = parsed(current.as_ref().map(|c| c.text.as_str()));
    let edits = from_webview(edits, old.as_ref())?;
    settings_preview(deps, entry, current, &edits, base_hash, None)
}

/// A preview of edits the core made itself, with what to do after the write.
pub fn preview_then_with(
    deps: &ConfigDeps<'_>,
    target: &ConfigTarget,
    edits: &[Edit],
    base_hash: Option<&str>,
    then: Option<Then>,
) -> Result<Preview, String> {
    let entry = settings_entry(deps, target)?;
    let current = current_settings(&entry.path)?;
    settings_preview(deps, entry, current, edits, base_hash, then)
}

fn settings_preview(
    deps: &ConfigDeps<'_>,
    entry: ConfigEntry,
    current: Option<Current>,
    edits: &[Edit],
    base_hash: Option<&str>,
    then: Option<Then>,
) -> Result<Preview, String> {
    let base = current.as_ref().map(|c| c.hash.clone());
    if base.as_deref() != base_hash {
        return Ok(conflict_preview(&entry));
    }
    let (old, encoding) = match &current {
        Some(c) => (Some(c.text.as_str()), c.encoding),
        None => (None, Encoding::Utf8),
    };
    let new = match apply(old.unwrap_or("{}\n"), edits) {
        Ok(text) => text,
        Err(found) => {
            let duplicate = old
                .and_then(|t| parse(t).ok())
                .and_then(|doc| doc.duplicate_key());
            let found = match duplicate {
                Some(key) => duplicate_problem(&key),
                None => found,
            };
            return previewed(deps, entry, base, old, None, None, false, vec![found]);
        }
    };
    let bytes = encode(&new, encoding, peroun_edit::text::WriteEnds::Lf);
    previewed(
        deps,
        entry,
        base,
        old,
        Some((&new, bytes)),
        then,
        true,
        Vec::new(),
    )
}

/// A save that leaves the settings file as it is and only does `then`.
pub(crate) fn then_only_preview(
    deps: &ConfigDeps<'_>,
    entry: ConfigEntry,
    then: Then,
) -> Result<Preview, String> {
    let bytes = read_capped(&entry.path, MAX_SETTINGS_BYTES)?;
    let text = match bytes.as_deref() {
        Some(b) => Some(decode(b).ok_or(UNREADABLE)?),
        None => None,
    };
    let base = bytes.as_deref().map(hash_hex);
    let new = text.as_deref().zip(bytes);
    previewed(
        deps,
        entry,
        base,
        text.as_deref(),
        new,
        Some(then),
        true,
        Vec::new(),
    )
}

/// Why a write stops before anything is written.
pub(crate) enum Stop {
    Invalid(Vec<Problem>),
    Cancelled,
}

// The checks at the write, then the native questions; `Err` with the line of a write that cannot
// happen at all.
fn gate(
    deps: &ConfigDeps<'_>,
    entry: &ConfigEntry,
    old: Option<&str>,
    new: Option<&str>,
) -> Result<Result<Review, Stop>, String> {
    if backups_in_a_root(deps) {
        return Err(NOT_SAVED.to_string());
    }
    let review = review(deps, entry, old, new);
    if !review.problems.is_empty() {
        return Ok(Err(Stop::Invalid(review.problems)));
    }
    if !review.changes.is_empty() {
        if !confirm_fits(&confirm_text(&review.changes)) {
            return Ok(Err(Stop::Invalid(vec![problem("", TEXT_CONFIRM_TOO_LONG)])));
        }
        if !deps.consent.confirm_code(&review.changes) {
            return Ok(Err(Stop::Cancelled));
        }
    }
    if !review.secrets.is_empty() && !deps.consent.confirm_secret(&review.secrets) {
        return Ok(Err(Stop::Cancelled));
    }
    Ok(Ok(review))
}

// Backups inside a write root would be read as the agent's own files.
fn backups_in_a_root(deps: &ConfigDeps<'_>) -> bool {
    let probe = deps.state.backups.dir().join("probe");
    let roots = deps.roots();
    let real = canonical_form(&probe);
    real.as_deref()
        .and_then(|r| root_of(r, &roots, deps.known, true))
        .or_else(|| root_of(&lexical(&probe), &roots, deps.known, false))
        .is_some()
}

fn writer<'a>(deps: &ConfigDeps<'a>) -> std::sync::MutexGuard<'a, ()> {
    deps.state
        .writer
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn save_line(error: &EditError) -> &'static str {
    match error {
        EditError::TooLarge => SAVE_TOO_LARGE,
        EditError::ReadOnly => READ_ONLY,
        EditError::InUse => IN_USE,
        EditError::Linked => LINKED,
        EditError::Unreadable | EditError::Failed | EditError::Exists => NOT_SAVED,
    }
}

// Makes the folders between `root` and `folder` one at a time, each a plain folder before the
// next; never `root` itself and never through a link.
fn make_folders(root: &Path, folder: &Path) -> Result<(), &'static str> {
    let plain = |p: &Path| fs::symlink_metadata(p).is_ok_and(|m| m.is_dir());
    if !plain(root) {
        return Err(NOT_SAVED);
    }
    let rest = folder.strip_prefix(root).map_err(|_| NOT_SAVED)?;
    let mut at = root.to_path_buf();
    for part in rest.components() {
        let Component::Normal(name) = part else {
            return Err(NOT_SAVED);
        };
        at.push(name);
        match fs::symlink_metadata(&at) {
            Ok(_) if plain(&at) => continue,
            Ok(_) => return Err(NOT_SAVED),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                fs::create_dir(&at).map_err(|_| NOT_SAVED)?;
                if !plain(&at) {
                    return Err(NOT_SAVED);
                }
            }
            Err(_) => return Err(NOT_SAVED),
        }
    }
    Ok(())
}

// The write itself; `false` when the file changed or appeared first.
fn write_held(
    deps: &ConfigDeps<'_>,
    root: &WriteRoot,
    entry: &ConfigEntry,
    base: Option<&str>,
    bytes: Option<&[u8]>,
) -> Result<bool, &'static str> {
    match (base, bytes) {
        (Some(hash), Some(bytes)) => match save(&entry.path, bytes, hash, TEXT_LIMIT) {
            Ok(Saved::Written(_)) => Ok(true),
            Ok(Saved::Conflict { .. }) => Ok(false),
            Err(e) => Err(save_line(&e)),
        },
        (None, Some(bytes)) => {
            let top = match root {
                WriteRoot::Config => {
                    fs::canonicalize(&deps.roots().config).map_err(|_| NOT_SAVED)?
                }
                WriteRoot::ProjectConfig(d) => d.clone(),
                WriteRoot::ProjectInstructions(k) => k.clone(),
            };
            make_folders(&top, entry.path.parent().ok_or(NOT_SAVED)?)?;
            match create(&entry.path, bytes, entry.kind == ItemKind::Settings) {
                Ok(_) => Ok(true),
                Err(EditError::Exists) => Ok(false),
                Err(e) => Err(save_line(&e)),
            }
        }
        (_, None) => {
            fs::remove_file(&entry.path).map_err(|e| match e.kind() {
                std::io::ErrorKind::PermissionDenied => READ_ONLY,
                _ => NOT_SAVED,
            })?;
            if entry.kind == ItemKind::Skill
                && entry.path.file_name().is_some_and(is_skill_file)
                && let Some(folder) = entry.path.parent()
            {
                let _ = fs::remove_dir(folder);
            }
            Ok(true)
        }
    }
}

fn announce(deps: &ConfigDeps<'_>, entry: &ConfigEntry, categories: Vec<Category>) {
    (deps.announce)(&Written {
        level: entry.level,
        folder: entry.folder.clone(),
        kind: entry.kind,
        categories,
    });
}

pub fn save_with(deps: &ConfigDeps<'_>, preview_id: &str) -> Result<ConfigSaved, String> {
    let (held, held_at) = deps
        .state
        .previews
        .take_timed(preview_id, deps.now_ms)
        .ok_or(TEXT_REVIEW_EXPIRED)?;
    let _writer = writer(deps);
    let entry = &held.entry;
    let root = check_target(&entry.path, &deps.roots(), deps.known)?;
    let limit = match entry.kind {
        ItemKind::Settings => MAX_SETTINGS_BYTES,
        _ => usize::try_from(TEXT_LIMIT).unwrap_or(usize::MAX),
    };
    let old = match read_capped(&entry.path, limit) {
        Ok(old) => old,
        Err(TEXT_TOO_LARGE) => return Ok(ConfigSaved::Conflict),
        Err(_) => return Err(NOT_SAVED.to_string()),
    };
    if old.as_deref().map(hash_hex) != held.base_hash {
        return Ok(ConfigSaved::Conflict);
    }
    if held.bytes == old
        && let Some(Then::DropOff(key)) = &held.then
    {
        deps.state.off.drop(key)?;
        return Ok(ConfigSaved::Saved {
            item_id: deps.state.ids.issue(entry.clone()),
        });
    }
    let old_text = old.as_deref().and_then(decode);
    let new_text = match held.bytes.as_deref().map(decode) {
        Some(None) => {
            return Ok(ConfigSaved::Invalid {
                problems: vec![problem("", UNREADABLE)],
            });
        }
        found => found.flatten(),
    };
    let review = match gate(deps, entry, old_text.as_deref(), new_text.as_deref())? {
        Ok(review) => review,
        Err(Stop::Invalid(problems)) => return Ok(ConfigSaved::Invalid { problems }),
        // A question the owner said no to leaves the review as it was, to save after all.
        Err(Stop::Cancelled) => {
            deps.state.previews.put_back(preview_id, held, held_at);
            return Ok(ConfigSaved::Cancelled);
        }
    };
    if let Some(Then::RecordOff(record)) = &held.then {
        deps.state.off.fits(record)?;
    }
    deps.state
        .backups
        .before(&entry.path, deps.now_ms)
        .map_err(|_| NOT_SAVED)?;
    if !write_held(
        deps,
        &root,
        entry,
        held.base_hash.as_deref(),
        held.bytes.as_deref(),
    )? {
        return Ok(ConfigSaved::Conflict);
    }
    match held.then {
        Some(Then::RecordOff(record)) => {
            if deps.state.off.add(record).is_err() {
                announce(deps, entry, review.categories);
                return Err(TEXT_OFF_NOT_KEPT.to_string());
            }
        }
        Some(Then::DropOff(key)) if deps.state.off.drop(&key).is_err() => {
            announce(deps, entry, review.categories);
            return Err(TEXT_ON_NOT_DROPPED.to_string());
        }
        Some(Then::DropOff(_)) | None => {}
    }
    announce(deps, entry, review.categories);
    Ok(ConfigSaved::Saved {
        item_id: deps.state.ids.issue(entry.clone()),
    })
}

fn write_ends(ends: WriteEnds) -> peroun_edit::text::WriteEnds {
    match ends {
        WriteEnds::Lf => peroun_edit::text::WriteEnds::Lf,
        WriteEnds::Crlf => peroun_edit::text::WriteEnds::Crlf,
    }
}

fn edit_base(stamp: Stamp) -> EditBase {
    EditBase {
        hash: stamp.hash,
        bytes: stamp.bytes,
        modified_ms: stamp.modified_ms,
    }
}

pub fn check_with(
    deps: &ConfigDeps<'_>,
    viewer_id: &str,
    text: &str,
    ends: WriteEnds,
) -> Result<Preview, String> {
    let (path, _) = deps.viewer.path_of(viewer_id).ok_or(GONE)?;
    let entry = entry_at(deps, &path)?;
    let loaded = load(&entry.path, TEXT_LIMIT).map_err(|_| UNREADABLE)?;
    let bytes = encode(text, loaded.encoding, write_ends(ends));
    let new = decode(&bytes).ok_or(UNREADABLE)?;
    let base = Some(loaded.stamp.hash.clone());
    previewed(
        deps,
        entry,
        base,
        Some(&loaded.text),
        Some((&new, bytes)),
        None,
        false,
        Vec::new(),
    )
}

/// An editor save of any config path, whatever the grant's origin, through the config write
/// rule: its checks, the native questions, a backup, then the editor's save.
pub fn editor_save_config_with(
    deps: &ConfigDeps<'_>,
    viewer_id: &str,
    text: &str,
    base_hash: &str,
    ends: WriteEnds,
) -> Result<SaveOutcome, String> {
    let _writer = writer(deps);
    let (granted, kind) = match deps.viewer.granted_as(viewer_id) {
        Err(e) if e == GONE && deps.viewer.origin(viewer_id).is_some() => {
            return Ok(SaveOutcome::Conflict { disk: None });
        }
        found => found?,
    };
    let Some(kind) =
        kind.filter(|k| matches!(k, ViewKind::Code | ViewKind::Markdown | ViewKind::Html))
    else {
        return Err(CANNOT_SAVE.into());
    };
    let now = file_facts(viewer_id.to_string(), &granted, &[])?.kind;
    if now != kind && now != ViewKind::Other {
        return Err(CHANGED.into());
    }
    if now != kind {
        return Err(CANNOT_SAVE.into());
    }
    let entry = match config_route(&granted.path, &deps.roots(), deps.known) {
        Some(found) => found?,
        None => return Err(CANNOT_SAVE.into()),
    };
    check_target(&entry.path, &deps.roots(), deps.known)?;
    if let Some(line) = super::files::text_refused(&entry.path, &deps.roots(), deps.known) {
        return Err(line.to_string());
    }
    let loaded = match load(&entry.path, TEXT_LIMIT) {
        Ok(loaded) => loaded,
        Err(EditError::TooLarge) => return Ok(SaveOutcome::Conflict { disk: None }),
        Err(_) if fs::symlink_metadata(&entry.path).is_err() => {
            return Ok(SaveOutcome::Conflict { disk: None });
        }
        Err(_) => return Err(NOT_SAVED.into()),
    };
    if loaded.stamp.hash != base_hash {
        return Ok(SaveOutcome::Conflict {
            disk: Some(edit_base(loaded.stamp)),
        });
    }
    if loaded.lossy {
        return Err(CANNOT_SAVE.into());
    }
    let bytes = encode(text, loaded.encoding, write_ends(ends));
    let new = decode(&bytes).ok_or(CANNOT_SAVE)?;
    let review = match gate(deps, &entry, Some(&loaded.text), Some(&new))? {
        Ok(review) => review,
        Err(Stop::Invalid(problems)) => return Ok(SaveOutcome::Invalid { problems }),
        Err(Stop::Cancelled) => return Ok(SaveOutcome::Cancelled),
    };
    deps.state
        .backups
        .before(&entry.path, deps.now_ms)
        .map_err(|_| NOT_SAVED)?;
    match save(&entry.path, &bytes, base_hash, TEXT_LIMIT) {
        Ok(Saved::Written(stamp)) => {
            announce(deps, &entry, review.categories);
            Ok(SaveOutcome::Saved {
                base: edit_base(stamp),
            })
        }
        Ok(Saved::Conflict { disk }) => Ok(SaveOutcome::Conflict {
            disk: disk.map(edit_base),
        }),
        Err(e) => Err(save_line(&e).into()),
    }
}
