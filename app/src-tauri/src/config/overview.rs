//! The configuration view's overview and its stamp.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};

use peroun_config::document::parse;
use peroun_config::hooks::{Hook, hooks_of};
use peroun_config::imports::{Import, ImportRead, fold, follow};
use peroun_config::limits::MAX_SETTINGS_BYTES;
use peroun_config::locations::roots;
use peroun_config::mask::{MASK, is_masked, mask, mask_words};
use peroun_config::scan::{Counts, scan_counted, shadowed, skill_files, stamp};
use peroun_config::{Found, ItemKind, Level, Roots};
use peroun_edit::text::{EditError, TEXT_LIMIT, load};
use peroun_paths::Env;
use serde_json::Value;

use super::ids::ConfigIds;
use super::off::{OffRecord, OffRecords};
use super::rulings::{Rulings, record};
use super::types::{
    CommandLine, ConfigEntry, ConfigItem, ConfigOverview, ConfigProvenance, Effective, HookRow,
    LevelInfo, MAX_IMPORT_BYTES_TOTAL, Masked, SettingRow, SettingsView, TEXT_DUPLICATE,
    TEXT_FALLBACK, TEXT_IMPORT_BUDGET, TEXT_IMPORT_MISSING, TEXT_IMPORT_OUTSIDE,
    TEXT_IMPORT_REPEAT, TEXT_LINKS_OUT, TEXT_MANAGED, TEXT_NOT_KNOWN, TEXT_OTHER_CONFIG_DIR,
    TEXT_SAME_FILE, TEXT_TOO_LARGE, TEXT_UNPLACED,
};
use super::write::{canonical_form, config_route, same_name};
use crate::LiveSession;
use crate::known_folder::check_known;

pub struct OverviewDeps<'a> {
    pub env: &'a Env,
    pub known: &'a [PathBuf],
    pub ids: &'a ConfigIds,
    pub off: &'a OffRecords,
    pub live: &'a [LiveSession],
    /// (profile id, name)
    pub profiles: &'a [(String, String)],
    /// The empty folder that stands for "everywhere".
    pub scratch: &'a Path,
    pub provenance: &'a dyn Fn(&Path) -> Result<ConfigProvenance, String>,
    pub rulings: Option<&'a Rulings>,
}

const UNREADABLE: &str = "The file could not be read";
const NOT_TEXT: &str = "The file is not UTF-8 text";
const MODEL: &str = "model";
const ENV_MODEL: &str = "env.ANTHROPIC_MODEL";

pub fn overview_with(
    deps: &OverviewDeps<'_>,
    folder: Option<&str>,
) -> Result<ConfigOverview, String> {
    let project = checked(deps, folder)?;
    let roots = roots(deps.env, project.as_deref());
    let (found, counts) = scan_counted(&roots);
    let cwd = project.as_deref().unwrap_or(deps.scratch);
    let answer = (deps.provenance)(cwd);
    let levels: &[Level] = match project {
        Some(_) => &[
            Level::Managed,
            Level::CommandLine,
            Level::Local,
            Level::Project,
            Level::User,
        ],
        None => &[Level::Managed, Level::User],
    };
    let tiers = tiers_of(answer, levels);
    let view = View::new(deps, &roots, levels, found.items, tiers.as_ref());
    let files: Vec<File> = levels
        .iter()
        .filter_map(|&level| view.read_settings(level))
        .collect();
    let mut rules = Winners::new(&files, tiers.as_ref());
    rules.unread = view.other_config.then_some(Level::User);
    let settings = files.iter().map(|f| f.view(&rules)).collect();
    let effective = rules.effective(&files, tiers.as_ref().map(|t| &t.effective));
    if let Some(rulings) = deps.rulings {
        record(rulings, project.as_deref(), &view.ruled());
    }
    let shown = view.levels(&counts);
    let budget = view.budget_spent().then(|| TEXT_IMPORT_BUDGET.to_string());
    let status = match (deps.off.status(), budget) {
        (Some(off), Some(budget)) => Some(format!("{off}\n{budget}")),
        (off, budget) => off.or(budget),
    };
    Ok(ConfigOverview {
        folder: project.as_ref().map(|p| p.to_string_lossy().into_owned()),
        levels: shown,
        settings,
        effective,
        hooks: view.hooks(&files),
        all_hooks_off: files
            .iter()
            .filter(|f| {
                f.value
                    .as_ref()
                    .is_some_and(|v| v["disableAllHooks"] == true)
            })
            .map(|f| f.level)
            .collect(),
        provenance: tiers.is_none().then(|| TEXT_FALLBACK.to_string()),
        status,
        command_line: project.as_deref().and_then(|p| command_line(deps, p)),
    })
}

/// A fingerprint of what the overview reads, to poll for changes.
pub fn stamps_with(deps: &OverviewDeps<'_>, folder: Option<&str>) -> Result<String, String> {
    let project = checked(deps, folder)?;
    Ok(stamp(&roots(deps.env, project.as_deref())))
}

pub(crate) fn checked(
    deps: &OverviewDeps<'_>,
    folder: Option<&str>,
) -> Result<Option<PathBuf>, String> {
    let Some(folder) = folder else {
        return Ok(None);
    };
    if !Path::new(folder).is_absolute() {
        return Err(TEXT_NOT_KNOWN.to_string());
    }
    check_known(folder, deps.known)
        .map(Some)
        .map_err(|_| TEXT_NOT_KNOWN.to_string())
}

/// The canonical path, or the canonical folder and the name for a file not there yet.
fn real(path: &Path) -> PathBuf {
    if let Ok(real) = std::fs::canonicalize(path) {
        return real;
    }
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) => std::fs::canonicalize(parent)
            .map(|p| p.join(name))
            .unwrap_or_else(|_| path.to_path_buf()),
        _ => path.to_path_buf(),
    }
}

/// One source of the agent's merge, at the level it stands for, its file canonical.
struct Tier {
    level: Level,
    path: Option<PathBuf>,
    keys: Vec<String>,
}

/// The agent's own order, when it could be read.
struct Tiers {
    list: Vec<Tier>,
    effective: Effective,
    /// Levels whose tier named a lower level's file.
    merged: Vec<Level>,
}

fn tiers_of(answer: Result<ConfigProvenance, String>, levels: &[Level]) -> Option<Tiers> {
    let answer = answer.ok().filter(|a| a.error.is_none())?;
    let mut list: Vec<Tier> = answer
        .tiers
        .into_iter()
        .filter_map(|t| {
            let level = match t.source.as_str() {
                "user" => Level::User,
                "project" => Level::Project,
                "local" => Level::Local,
                "flag" => Level::CommandLine,
                "managed" | "policy" => Level::Managed,
                _ => return None,
            };
            levels.contains(&level).then(|| Tier {
                level,
                path: t.path.map(|p| real(Path::new(&p))),
                keys: t.keys,
            })
        })
        .collect();
    let mut merged = Vec::new();
    let mut i = 0;
    while i < list.len() {
        let (level, path) = (list[i].level, list[i].path.clone());
        let lower = path.is_some()
            && list
                .iter()
                .any(|other| other.level > level && other.path == path);
        if lower {
            merged.push(level);
            list.remove(i);
        } else {
            i += 1;
        }
    }
    Some(Tiers {
        list,
        effective: answer.effective,
        merged,
    })
}

/// The levels shown, their items with canonical paths, and why a level is read-only.
struct View<'a> {
    deps: &'a OverviewDeps<'a>,
    roots: &'a Roots,
    levels: &'a [Level],
    items: Vec<(Found, PathBuf)>,
    same_file: bool,
    other_config: bool,
    /// The folders an import may be read from, as given and canonical.
    inside: Vec<PathBuf>,
    imports: RefCell<Budget>,
}

/// The overview's import reads so far, and the `imp-` ids it has issued.
#[derive(Default)]
struct Budget {
    bytes: u64,
    spent: bool,
    next: u64,
}

impl<'a> View<'a> {
    fn new(
        deps: &'a OverviewDeps<'a>,
        roots: &'a Roots,
        levels: &'a [Level],
        found: Vec<Found>,
        tiers: Option<&Tiers>,
    ) -> View<'a> {
        let items: Vec<(Found, PathBuf)> = found
            .into_iter()
            .filter(|f| levels.contains(&f.level))
            .map(|f| {
                let r = real(&f.path);
                (f, r)
            })
            .collect();
        let user: HashSet<PathBuf> = items
            .iter()
            .filter(|(f, _)| f.level == Level::User)
            .map(|(_, r)| r.clone())
            .collect();
        let mut claimed = HashSet::new();
        // A second listing of one file is named by its own path, so every row keeps its own id.
        let items = items
            .into_iter()
            .filter(|(f, r)| !matches!(f.level, Level::Project | Level::Local) || !user.contains(r))
            .map(|(f, r)| match claimed.insert(r.clone()) {
                true => (f, r),
                false => {
                    let listed = f.path.clone();
                    (f, listed)
                }
            })
            .collect();
        let user_file = real(&roots.config.join("settings.json"));
        let same_file = roots
            .project
            .as_ref()
            .is_some_and(|p| real(&p.join(".claude").join("settings.json")) == user_file)
            || tiers.is_some_and(|t| t.merged.contains(&Level::Project));
        let config = real(&roots.config);
        let other_config = tiers.is_some_and(|t| {
            t.list.iter().any(|tier| {
                tier.level == Level::User
                    && tier.path.as_ref().is_some_and(|p| !p.starts_with(&config))
            })
        });
        let mut inside = Vec::new();
        let given = roots
            .managed
            .iter()
            .chain(&roots.project)
            .chain([&roots.config]);
        for root in given {
            inside.push(fold(root));
            inside.extend(std::fs::canonicalize(root));
        }
        View {
            deps,
            roots,
            levels,
            items,
            same_file,
            other_config,
            inside,
            imports: RefCell::new(Budget::default()),
        }
    }

    fn folder_of(&self, level: Level) -> Option<PathBuf> {
        match level {
            Level::Local | Level::Project => self.roots.project.clone(),
            _ => None,
        }
    }

    fn managed_dir(&self) -> Option<&PathBuf> {
        self.roots.managed.iter().find(|d| d.is_dir())
    }

    fn root_of(&self, level: Level) -> Option<PathBuf> {
        match level {
            Level::Managed => self.managed_dir().cloned(),
            Level::CommandLine => None,
            Level::Local | Level::Project => self.roots.project.clone(),
            Level::User => Some(self.roots.config.clone()),
        }
    }

    fn settings_path(&self, level: Level) -> Option<PathBuf> {
        let dot = || self.roots.project.as_ref().map(|p| p.join(".claude"));
        match level {
            Level::Managed => self.managed_dir().map(|d| d.join("managed-settings.json")),
            Level::CommandLine => None,
            Level::Local => dot().map(|d| d.join("settings.local.json")),
            Level::Project => dot().map(|d| d.join("settings.json")),
            Level::User => Some(self.roots.config.join("settings.json")),
        }
    }

    fn level_read_only(&self, level: Level) -> Option<String> {
        let text = match level {
            Level::Managed => TEXT_MANAGED,
            Level::Project if self.same_file => TEXT_SAME_FILE,
            Level::User if self.other_config => TEXT_OTHER_CONFIG_DIR,
            _ => return None,
        };
        Some(text.to_string())
    }

    /// Each level marked read-only by the agent's own order, with its canonical settings file.
    fn ruled(&self) -> Vec<(PathBuf, Level, &'static str)> {
        let marks = [
            (Level::Project, self.same_file, TEXT_SAME_FILE),
            (Level::User, self.other_config, TEXT_OTHER_CONFIG_DIR),
        ];
        marks
            .into_iter()
            .filter(|(level, marked, _)| *marked && self.levels.contains(level))
            .filter_map(|(level, _, line)| Some((real(&self.settings_path(level)?), level, line)))
            .collect()
    }

    fn writable(&self, level: Level) -> bool {
        !matches!(level, Level::Managed | Level::CommandLine)
            && self.level_read_only(level).is_none()
    }

    fn issue(&self, path: &Path, level: Level, kind: ItemKind) -> String {
        self.deps.ids.issue(ConfigEntry {
            path: path.to_path_buf(),
            level,
            kind,
            folder: self.folder_of(level),
        })
    }

    fn item(&self, f: &Found, real: &Path, shadowed_by: Option<Level>) -> ConfigItem {
        let read_only = if f.level == Level::Managed {
            Some(TEXT_MANAGED)
        } else if f.outside {
            Some(TEXT_LINKS_OUT)
        } else if f.path.to_str().is_none() {
            Some(TEXT_UNPLACED)
        } else {
            None
        };
        ConfigItem {
            id: self.issue(real, f.level, f.kind),
            level: f.level,
            kind: f.kind,
            name: f.name.clone(),
            path: f.path.to_string_lossy().into_owned(),
            description: f.description.clone(),
            problem: f.problem.clone(),
            read_only: read_only.map(str::to_string),
            shadowed_by,
            plugin: None,
            parent: None,
            import_spec: None,
        }
    }

    fn levels(&self, counts: &BTreeMap<Level, Counts>) -> Vec<LevelInfo> {
        let found: Vec<Found> = self.items.iter().map(|(f, _)| f.clone()).collect();
        let marks = shadowed(&found);
        let saturate = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        self.levels
            .iter()
            .map(|&level| {
                let mut items = Vec::new();
                for ((f, r), mark) in self.items.iter().zip(&marks) {
                    if f.level != level {
                        continue;
                    }
                    let item = self.item(f, r, *mark);
                    let id = item.id.clone();
                    items.push(item);
                    match f.kind {
                        ItemKind::Skill => items.extend(self.skill_rows(f, &id)),
                        ItemKind::Instructions => items.extend(self.import_rows(f, &id)),
                        _ => {}
                    }
                }
                let c = counts.get(&level).copied().unwrap_or_default();
                LevelInfo {
                    level,
                    root: self
                        .root_of(level)
                        .map(|r| r.to_string_lossy().into_owned()),
                    read_only: self.level_read_only(level),
                    items,
                    truncated: saturate(c.truncated),
                    unreadable: saturate(c.unreadable),
                }
            })
            .collect()
    }

    /// The level's settings file, read and masked; `None` for a level without one.
    fn read_settings(&self, level: Level) -> Option<File> {
        let default = self.settings_path(level)?;
        if level == Level::Project && self.same_file {
            return Some(File::new(level, None));
        }
        let found = self
            .items
            .iter()
            .find(|(f, _)| f.level == level && f.kind == ItemKind::Settings);
        let (path, real_path) = match found {
            Some((f, r)) => (f.path.clone(), r.clone()),
            None => (default.clone(), real(&default)),
        };
        let mut file = File::new(
            level,
            Some(self.issue(&real_path, level, ItemKind::Settings)),
        );
        if found.is_some() {
            file.read(&path);
        }
        Some(file)
    }

    /// The level's settings file links out of its folder, so it is shown but never changed.
    fn settings_outside(&self, level: Level) -> bool {
        self.items
            .iter()
            .any(|(f, _)| f.level == level && f.kind == ItemKind::Settings && f.outside)
    }

    fn hooks(&self, files: &[File]) -> Vec<HookRow> {
        let mut out = Vec::new();
        for file in files {
            let Some(id) = &file.id else {
                continue;
            };
            let level = file.level;
            let folder = self.folder_of(level);
            let writable = self.writable(level) && !self.settings_outside(level);
            if let Some(value) = &file.value {
                for hook in hooks_of(level, folder.as_deref(), value) {
                    out.push(hook_row(id, level, hook, writable));
                }
            }
            for record in self.deps.off.rows(level, folder.as_deref()) {
                out.push(off_row(id, level, &record, writable));
            }
        }
        out
    }
}

impl View<'_> {
    /// The level's own folder, below which a skill's links may point.
    fn config_folder(&self, level: Level) -> Option<PathBuf> {
        match level {
            Level::User => Some(self.roots.config.clone()),
            Level::Local | Level::Project => self.roots.project.as_ref().map(|p| p.join(".claude")),
            Level::Managed | Level::CommandLine => None,
        }
    }

    fn skill_rows(&self, skill: &Found, parent: &str) -> Vec<ConfigItem> {
        let (Some(dir), Some(root)) = (skill.path.parent(), self.config_folder(skill.level)) else {
            return Vec::new();
        };
        let (files, _cut) = skill_files(dir, &root);
        files
            .into_iter()
            .map(|file| {
                let read_only = if skill.level == Level::Managed {
                    Some(TEXT_MANAGED)
                } else if file.outside {
                    Some(TEXT_LINKS_OUT)
                } else if file.path.to_str().is_none() {
                    Some(TEXT_UNPLACED)
                } else {
                    None
                };
                ConfigItem {
                    id: self.skill_file_id(&file.path, skill.level),
                    level: skill.level,
                    kind: ItemKind::SkillFile,
                    name: file.name,
                    path: file.path.to_string_lossy().into_owned(),
                    description: None,
                    problem: None,
                    read_only: read_only.map(str::to_string),
                    shadowed_by: None,
                    plugin: None,
                    parent: Some(parent.to_string()),
                    import_spec: None,
                }
            })
            .collect()
    }

    // A link that reaches another kind of file inside the level carries that file's kind, so its
    // writes are reviewed as that file's are.
    fn skill_file_id(&self, path: &Path, level: Level) -> String {
        let real = real(path);
        match config_route(path, self.roots, self.deps.known) {
            Some(Ok(entry)) if !skill_content(&entry) => self.deps.ids.issue(entry),
            _ => self.issue(&real, level, ItemKind::SkillFile),
        }
    }

    fn import_rows(&self, file: &Found, parent: &str) -> Vec<ConfigItem> {
        let root = &file.path;
        let read = |path: &Path| match path == root.as_path() {
            true if file.outside => ImportRead::Skipped,
            true => match load(root, TEXT_LIMIT) {
                Ok(loaded) => ImportRead::Text(loaded.text),
                Err(_) => ImportRead::Missing,
            },
            false => self.read_import(path),
        };
        let imports = follow(root, &self.deps.env.home, &read);
        let mut ids: HashMap<PathBuf, String> = HashMap::from([(root.clone(), parent.to_string())]);
        let mut out = Vec::new();
        for import in imports {
            let Some(parent) = ids.get(&import.from).cloned() else {
                continue;
            };
            let (row, listed) = self.import_row(file.level, &import, parent);
            // A file the view lists itself shows its own imports once, under its own row.
            if !import.repeat && !listed {
                ids.insert(import.path.clone(), row.id.clone());
            }
            out.push(row);
        }
        out
    }

    fn import_row(&self, level: Level, import: &Import, parent: String) -> (ConfigItem, bool) {
        let routed = match self.lexically_inside(&import.path) {
            true => config_route(&import.path, self.roots, self.deps.known).and_then(Result::ok),
            false => None,
        };
        let listed = routed.as_ref().is_some_and(|entry| {
            self.items
                .iter()
                .any(|(f, r)| f.kind == ItemKind::Instructions && *r == entry.path)
        });
        let fresh = || {
            let mut budget = self.imports.borrow_mut();
            budget.next += 1;
            format!("imp-{}", budget.next)
        };
        // A repeat names a file already listed, so it carries an id of its own that never opens.
        let (id, read_only) = match routed {
            Some(_) if import.repeat => (fresh(), None),
            Some(entry) => (self.deps.ids.issue(entry), None),
            None => (fresh(), Some(TEXT_IMPORT_OUTSIDE)),
        };
        let problem = if import.repeat {
            Some(TEXT_IMPORT_REPEAT)
        } else if !import.found && !import.skipped {
            Some(TEXT_IMPORT_MISSING)
        } else {
            None
        };
        let name = import
            .path
            .file_name()
            .map(|n| masked_path(&n.to_string_lossy()))
            .unwrap_or_default();
        let spec = peroun_cli::text::clean(&import.spec, usize::MAX);
        let row = ConfigItem {
            id,
            level,
            kind: ItemKind::Instructions,
            name,
            path: masked_path(&import.path.to_string_lossy()),
            description: None,
            problem: problem.map(str::to_string),
            read_only: read_only.map(str::to_string),
            shadowed_by: None,
            plugin: None,
            parent: Some(parent),
            import_spec: Some(format!("@{}", masked_path(&spec))),
        };
        (row, listed)
    }

    /// Whether `path`, folded, lies under a root as given or canonical, with no file-system call.
    fn lexically_inside(&self, path: &Path) -> bool {
        let path = fold(path);
        self.inside.iter().any(|root| under(&path, root))
    }

    // Only a Markdown file inside the roots is read, within the overview's budget.
    fn read_import(&self, path: &Path) -> ImportRead {
        if !self.lexically_inside(path) {
            return ImportRead::Skipped;
        }
        let markdown = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("md"));
        if !markdown {
            return ImportRead::Skipped;
        }
        let Some(real) = canonical_form(path) else {
            return ImportRead::Skipped;
        };
        if !self.inside.iter().any(|root| under(&real, root)) {
            return ImportRead::Skipped;
        }
        let Ok(meta) = std::fs::metadata(&real) else {
            return ImportRead::Missing;
        };
        if !meta.is_file() {
            return ImportRead::Missing;
        }
        let mut budget = self.imports.borrow_mut();
        if budget.spent {
            return ImportRead::Skipped;
        }
        let total = budget.bytes.saturating_add(meta.len());
        if total > MAX_IMPORT_BYTES_TOTAL {
            budget.spent = true;
            return ImportRead::Skipped;
        }
        match load(&real, TEXT_LIMIT) {
            Ok(loaded) => {
                budget.bytes = total;
                ImportRead::Text(loaded.text)
            }
            Err(EditError::TooLarge) => ImportRead::Skipped,
            Err(_) => ImportRead::Missing,
        }
    }

    fn budget_spent(&self) -> bool {
        self.imports.borrow().spent
    }
}

// The word rule over a path, and over each of its names, so a token in a file name is masked.
fn skill_content(entry: &ConfigEntry) -> bool {
    let skill_md = entry
        .path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| same_name(n, "SKILL.md"));
    match entry.kind {
        ItemKind::SkillFile => true,
        ItemKind::Skill => !skill_md,
        _ => false,
    }
}

fn masked_path(text: &str) -> String {
    let whole = mask_words(text);
    if whole != text {
        return whole;
    }
    text.split_inclusive(['/', '\\', '.'])
        .map(|part| {
            let body = part.trim_end_matches(['/', '\\', '.']);
            format!("{}{}", mask_words(body), &part[body.len()..])
        })
        .collect()
}

// Component-wise containment, the Windows verbatim prefix removed and case ignored there.
fn under(path: &Path, root: &Path) -> bool {
    comparable(path).starts_with(comparable(root))
}

#[cfg(windows)]
fn comparable(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    let plain = match text.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => rest,
        _ => &text,
    };
    PathBuf::from(plain.to_lowercase())
}

#[cfg(not(windows))]
fn comparable(path: &Path) -> PathBuf {
    path.to_path_buf()
}

pub(crate) fn hook_row(id: &str, level: Level, hook: Hook, writable: bool) -> HookRow {
    let raw = hook.command.clone().unwrap_or_default();
    let command = mask_words(&raw);
    let runnable = writable && hook.run_refusal().is_none();
    HookRow {
        id: format!("{id}/{}", hook.key),
        level,
        event: mask_words(&hook.event),
        matcher: hook.matcher.as_deref().map(mask_words),
        kind: mask_words(&hook.kind),
        command_hidden: command != raw,
        command,
        timeout: hook.timeout,
        on: true,
        editable: hook.editable && writable,
        runnable,
        plugin: None,
    }
}

fn off_row(id: &str, level: Level, record: &OffRecord, writable: bool) -> HookRow {
    let text = |key: &str| record.json.get(key).and_then(Value::as_str);
    let raw = text("command").unwrap_or_default();
    let command = mask_words(raw);
    HookRow {
        id: format!("{id}/off-{}", record.key),
        level,
        event: mask_words(&record.event),
        matcher: record.matcher.as_deref().map(mask_words),
        kind: mask_words(text("type").unwrap_or("command")),
        command_hidden: command != raw,
        command,
        timeout: record
            .json
            .get("timeout")
            .and_then(Value::as_u64)
            .and_then(|t| u32::try_from(t).ok()),
        on: false,
        editable: writable,
        runnable: false,
        plugin: None,
    }
}

/// One level's settings file as read: its value, and its rows masked.
struct File {
    level: Level,
    id: Option<String>,
    hash: Option<String>,
    value: Option<Value>,
    rows: Vec<(String, Value)>,
    problem: Option<String>,
}

impl File {
    fn new(level: Level, id: Option<String>) -> File {
        File {
            level,
            id,
            hash: None,
            value: None,
            rows: Vec::new(),
            problem: None,
        }
    }

    fn read(&mut self, path: &Path) {
        let mut bytes = Vec::new();
        let limit = u64::try_from(MAX_SETTINGS_BYTES).unwrap_or(u64::MAX);
        let read = std::fs::File::open(path)
            .and_then(|f| f.take(limit.saturating_add(1)).read_to_end(&mut bytes));
        if read.is_err() {
            self.problem = Some(UNREADABLE.to_string());
            return;
        }
        if bytes.len() > MAX_SETTINGS_BYTES {
            self.problem = Some(TEXT_TOO_LARGE.to_string());
            return;
        }
        self.hash = Some(peroun_edit::text::hash_hex(&bytes));
        let Ok(text) = std::str::from_utf8(&bytes) else {
            self.problem = Some(NOT_TEXT.to_string());
            return;
        };
        match parse(text) {
            Err(e) => {
                self.problem = Some(format!(
                    "Line {}, column {}: {}",
                    e.line, e.column, e.message
                ));
            }
            Ok(doc) => match doc.duplicate_key() {
                Some(key) => {
                    let shown = super::write::shown_key(&key);
                    self.problem = Some(TEXT_DUPLICATE.replace("{key}", &shown));
                }
                None => {
                    leaves(&mask(doc.value()), "", &mut self.rows);
                    self.value = Some(doc.value().clone());
                }
            },
        }
    }

    fn view(&self, rules: &Winners) -> SettingsView {
        let rows: Vec<SettingRow> = self
            .rows
            .iter()
            .map(|(path, value)| SettingRow {
                path: path.clone(),
                level: self.level,
                value: shown(value),
                overridden: rules.overridden(path, self.level, value),
            })
            .collect();
        SettingsView {
            level: self.level,
            item_id: self.id.clone(),
            base_hash: self.hash.clone(),
            secret: rows
                .iter()
                .any(|r| !matches!(r.value, Masked::Plain { .. })),
            rows,
            problem: self.problem.clone(),
        }
    }
}

/// Each leaf key path of a masked value: an object's members, a list as one.
fn leaves(value: &Value, prefix: &str, out: &mut Vec<(String, Value)>) {
    match value {
        Value::Object(map) if !map.is_empty() => {
            for (key, v) in map {
                let path = match prefix {
                    "" => key.clone(),
                    _ => format!("{prefix}.{key}"),
                };
                leaves(v, &path, out);
            }
        }
        _ if prefix.is_empty() => {}
        _ => out.push((prefix.to_string(), value.clone())),
    }
}

fn shown(masked: &Value) -> Masked {
    match masked {
        Value::String(s) if s == MASK => Masked::Hidden,
        Value::String(s) if s.contains(MASK) => Masked::Partly { text: s.clone() },
        other if is_masked(other) => Masked::Partly {
            text: other.to_string(),
        },
        other => Masked::Plain {
            value: other.clone(),
        },
    }
}

/// `key` is `path` or one of its parents.
fn covers(key: &str, path: &str) -> bool {
    path.strip_prefix(key)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

/// Which level each key path takes its value from: the agent's tiers, else the documented order
/// over the files.
struct Winners {
    tiers: Option<Vec<(Level, Vec<String>)>>,
    files: Vec<(Level, Vec<String>)>,
    /// `env.ANTHROPIC_MODEL` is set, so it outranks `model`.
    env_model: bool,
    /// A level whose file the agent does not read.
    unread: Option<Level>,
}

const KNOWN: [&str; 4] = [MODEL, ENV_MODEL, "permissions.defaultMode", "outputStyle"];

impl Winners {
    fn new(files: &[File], tiers: Option<&Tiers>) -> Winners {
        let tiers: Option<Vec<(Level, Vec<String>)>> = tiers.map(|t| {
            t.list
                .iter()
                .map(|tier| (tier.level, tier.keys.clone()))
                .collect()
        });
        let files: Vec<(Level, Vec<String>)> = files
            .iter()
            .map(|f| (f.level, f.rows.iter().map(|(p, _)| p.clone()).collect()))
            .collect();
        let sets = |sets: &[(Level, Vec<String>)], path: &str| {
            sets.iter()
                .any(|(_, keys)| keys.iter().any(|k| covers(k, path)))
        };
        let env_model =
            sets(&files, ENV_MODEL) || tiers.as_deref().is_some_and(|t| sets(t, ENV_MODEL));
        Winners {
            tiers,
            files,
            env_model,
            unread: None,
        }
    }

    fn winner(&self, path: &str) -> Option<Level> {
        let highest = |sets: &[(Level, Vec<String>)]| {
            sets.iter()
                .filter(|(_, keys)| keys.iter().any(|k| covers(k, path)))
                .map(|(level, _)| *level)
                .min()
        };
        self.tiers
            .as_deref()
            .and_then(highest)
            .or_else(|| highest(&self.files))
    }

    fn overridden(&self, path: &str, level: Level, value: &Value) -> bool {
        if path == MODEL && self.env_model {
            return true;
        }
        if value.is_array() || covers("hooks", path) {
            return false;
        }
        self.winner(path).is_some_and(|w| w != level)
    }

    /// One row per key path set anywhere, the winner's.
    fn effective(&self, files: &[File], known: Option<&Effective>) -> Vec<SettingRow> {
        let mut seen = HashSet::new();
        let mut paths: Vec<&str> = Vec::new();
        for f in files {
            for (path, _) in &f.rows {
                if seen.insert(path.as_str()) {
                    paths.push(path);
                }
            }
        }
        for path in KNOWN {
            let set = self.tiers.as_deref().is_some_and(|t| {
                t.iter()
                    .any(|(_, keys)| keys.iter().any(|k| covers(k, path)))
            });
            if set && seen.insert(path) {
                paths.push(path);
            }
        }
        paths
            .into_iter()
            .filter_map(|path| {
                let level = self.winner(path)?;
                let value = files
                    .iter()
                    .filter(|f| f.level == level && self.unread != Some(level))
                    .flat_map(|f| f.rows.iter())
                    .find(|(p, _)| p == path)
                    .map(|(_, v)| v.clone())
                    .or_else(|| known_value(known?, path))?;
                Some(SettingRow {
                    path: path.to_string(),
                    level,
                    value: shown(&value),
                    overridden: path == MODEL && self.env_model,
                })
            })
            .collect()
    }
}

/// A value the agent's answer names that no file read holds, as a command line flag sets it.
fn known_value(known: &Effective, path: &str) -> Option<Value> {
    let value = match path {
        MODEL => known.model.as_ref(),
        ENV_MODEL => known.env_model.as_ref(),
        "permissions.defaultMode" => known.default_mode.as_ref(),
        "outputStyle" => known.output_style.as_ref(),
        _ => None,
    }?;
    Some(mask(&Value::String(value.clone())))
}

/// The newest open session of the default agent in the folder or below it.
fn command_line(deps: &OverviewDeps<'_>, folder: &Path) -> Option<CommandLine> {
    let session = deps.live.iter().rev().find(|s| {
        let cwd = Path::new(&s.cwd);
        let inside = std::fs::canonicalize(cwd)
            .map_or_else(|_| cwd.starts_with(folder), |c| c.starts_with(folder));
        s.agent_id.is_none() && s.state != "closed" && inside
    })?;
    let profile = session.profile_id.as_ref().and_then(|id| {
        deps.profiles
            .iter()
            .find(|(p, _)| p == id)
            .map(|(_, name)| name.clone())
    });
    Some(CommandLine {
        model: session.model.clone(),
        mode: session.permission_mode.clone(),
        profile,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const TOKEN: &str = "sk-fake-0000000000000000000000000000000000000000";

    fn hook(matcher: &str) -> Hook {
        Hook {
            key: "k1".into(),
            occurrence: 0,
            event: "PreToolUse".into(),
            matcher: Some(matcher.into()),
            kind: "command".into(),
            command: Some("fake-check".into()),
            timeout: None,
            group: 0,
            index: 0,
            json: json!({}),
            editable: true,
        }
    }

    #[test]
    fn hook_rows_mask_every_text() {
        let row = hook_row("s", Level::User, hook(&format!("Bash {TOKEN}")), true);
        let shown = serde_json::to_string(&row).unwrap();
        assert!(!shown.contains(TOKEN), "{shown}");
        assert_eq!(row.event, "PreToolUse");
        assert!(row.editable && row.runnable);

        let row = hook_row("s", Level::User, hook("Bash|Edit"), false);
        assert_eq!(row.matcher.as_deref(), Some("Bash|Edit"));
        assert!(!row.editable && !row.runnable);
    }

    #[test]
    fn off_rows_mask_every_text() {
        let record = OffRecord {
            key: "k1".into(),
            level: Level::User,
            folder: None,
            event: "PreToolUse".into(),
            matcher: Some(TOKEN.into()),
            json: json!({ "type": TOKEN, "command": "fake-check" }),
            off_ms: 1,
        };
        let row = off_row("s", Level::User, &record, false);
        let shown = serde_json::to_string(&row).unwrap();
        assert!(!shown.contains(TOKEN), "{shown}");
        assert_eq!(row.id, "s/off-k1");
        assert!(!row.editable && !row.on);
    }
}
