//! The items, hooks and problems of one installed plugin's folder.

use std::fs;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::document::parse;
use crate::hooks::{Hook, hooks_of};
use crate::limits::MAX_SETTINGS_BYTES;
use crate::scan::{Found, scan_plugin_paths};
use crate::{ItemKind, Level};

/// A plugin as its listing names it: its id, the level it is installed at, and its folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginRoot {
    pub id: String,
    pub level: Level,
    pub folder: PathBuf,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PluginScan {
    pub items: Vec<Found>,
    pub hooks: Vec<Hook>,
    pub problems: Vec<String>,
    pub truncated: usize,
}

const MANIFEST: &str = ".claude-plugin/plugin.json";
const HOOKS_FILE: &str = "hooks/hooks.json";
const KINDS: [(ItemKind, &str); 3] = [
    (ItemKind::Agent, "agents"),
    (ItemKind::Command, "commands"),
    (ItemKind::Skill, "skills"),
];

pub fn scan_plugin(root: &PluginRoot) -> PluginScan {
    scan_plugin_files(root).0
}

/// [`scan_plugin`], with the canonical file each hook was read from, in the hooks' order.
pub fn scan_plugin_files(root: &PluginRoot) -> (PluginScan, Vec<PathBuf>) {
    let folder = root.folder.as_path();
    let mut problems = Vec::new();
    let manifest = manifest_of(folder, &mut problems);
    let member = |name: &str| manifest.as_ref().and_then(|m| m.get(name));
    let paths: Vec<(ItemKind, Vec<PathBuf>)> = KINDS
        .iter()
        .map(|&(kind, name)| {
            let list = match member(name) {
                None => vec![folder.join(name)],
                Some(value) => named_paths(folder, name, value, &mut problems),
            };
            (kind, list)
        })
        .collect();
    let (items, truncated) = scan_plugin_paths(folder, root.level, &paths);
    let mut hooks = Hooks::default();
    let default = match inside(folder, &folder.join(HOOKS_FILE)) {
        Ok(real) => real,
        Err(()) => {
            problems.push(format!("`{HOOKS_FILE}` links outside the plugin; not read"));
            None
        }
    };
    if let Some(real) = &default {
        hooks.file(root.level, real, HOOKS_FILE, &mut problems);
    }
    hooks.manifest(root, member("hooks"), default.as_deref(), &mut problems);
    let scan = PluginScan {
        items,
        hooks: hooks.hooks,
        problems,
        truncated,
    };
    (scan, hooks.files)
}

#[derive(Default)]
struct Hooks {
    hooks: Vec<Hook>,
    files: Vec<PathBuf>,
}

impl Hooks {
    fn add(&mut self, found: Vec<Hook>, file: &Path) {
        self.files
            .extend(std::iter::repeat_n(file.to_path_buf(), found.len()));
        self.hooks.extend(found);
    }

    /// A hooks file's top `hooks` member; a file that is absent adds nothing.
    fn file(&mut self, level: Level, real: &Path, shown: &str, problems: &mut Vec<String>) {
        match read_json(real) {
            Ok(None) => {}
            Ok(Some(value)) => {
                let events = value.get("hooks").cloned().unwrap_or(Value::Null);
                self.add(hooks_of(level, None, &json!({ "hooks": events })), real);
            }
            Err(why) => problems.push(format!("`{shown}` could not be read: {why}")),
        }
    }

    /// The manifest's `hooks`: the event map itself, or paths of hooks files in the folder.
    fn manifest(
        &mut self,
        root: &PluginRoot,
        value: Option<&Value>,
        default: Option<&Path>,
        problems: &mut Vec<String>,
    ) {
        let folder = root.folder.as_path();
        match value {
            None => {}
            Some(Value::Object(map)) => {
                let mut events = map.clone();
                events.remove("hooks");
                let found = hooks_of(root.level, None, &json!({ "hooks": events }));
                let file = fs::canonicalize(folder.join(MANIFEST)).unwrap_or_default();
                self.add(found, &file);
            }
            Some(value) => {
                for path in named_paths(folder, "hooks", value, problems) {
                    if let Ok(Some(real)) = inside(folder, &path)
                        && default != Some(real.as_path())
                    {
                        self.file(root.level, &real, "hooks", problems);
                    }
                }
            }
        }
    }
}

/// The manifest's members, or `None` when it is absent or does not parse.
fn manifest_of(folder: &Path, problems: &mut Vec<String>) -> Option<Map<String, Value>> {
    let real = match inside(folder, &folder.join(MANIFEST)) {
        Ok(Some(real)) => real,
        Ok(None) => return None,
        Err(()) => {
            problems.push(format!("`{MANIFEST}` links outside the plugin; not read"));
            return None;
        }
    };
    match read_json(&real) {
        Ok(Some(Value::Object(map))) => Some(map),
        Ok(_) => None,
        Err(why) => {
            problems.push(format!("`{MANIFEST}` could not be read: {why}"));
            None
        }
    }
}

/// The paths a manifest member names, each kept only when it stays inside the folder.
fn named_paths(
    folder: &Path,
    member: &str,
    value: &Value,
    problems: &mut Vec<String>,
) -> Vec<PathBuf> {
    let texts: Vec<&str> = match value {
        Value::String(s) => vec![s.as_str()],
        Value::Array(list) if list.iter().all(Value::is_string) => {
            list.iter().filter_map(Value::as_str).collect()
        }
        _ => {
            problems.push(format!(
                "`{member}` is neither a path nor a list of paths; not read"
            ));
            return Vec::new();
        }
    };
    let mut out = Vec::new();
    let mut outside = false;
    for text in texts {
        match relative(text).map(|rel| folder.join(rel)) {
            Some(path) if inside(folder, &path).is_ok() => out.push(path),
            _ => outside = true,
        }
    }
    if outside {
        problems.push(format!(
            "`{member}` names a path outside the plugin; not read"
        ));
    }
    out
}

/// A relative path that never climbs above where it starts.
fn relative(text: &str) -> Option<PathBuf> {
    if text.is_empty() || text.contains('\0') {
        return None;
    }
    let path = Path::new(text);
    let mut depth = 0usize;
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::Normal(_) => depth += 1,
            Component::ParentDir => depth = depth.checked_sub(1)?,
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(path.to_path_buf())
}

/// The canonical form of `path` when it lies in `folder`; `None` when it is absent.
fn inside(folder: &Path, path: &Path) -> Result<Option<PathBuf>, ()> {
    match fs::canonicalize(path) {
        Ok(real) if real.starts_with(folder) => Ok(Some(real)),
        Ok(_) => Err(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(()),
    }
}

/// A JSON file read up to `MAX_SETTINGS_BYTES` with Plan 8's parser; `None` when absent.
fn read_json(path: &Path) -> Result<Option<Value>, String> {
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("the file could not be opened".into()),
    };
    let mut bytes = Vec::new();
    file.take(MAX_SETTINGS_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "the file could not be read".to_string())?;
    let text = String::from_utf8(bytes).map_err(|_| "the file is not UTF-8 text".to_string())?;
    let doc =
        parse(&text).map_err(|e| format!("line {}, column {}: {}", e.line, e.column, e.message))?;
    Ok(Some(doc.value().clone()))
}
