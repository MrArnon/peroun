//! The items each level holds, found on disk.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::OsString;
use std::fs::{self, Metadata};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use sha2::{Digest, Sha256};

use crate::front::front_matter;
use crate::limits::{
    MAX_DESCRIPTION_CHARS, MAX_FRONT_MATTER_BYTES, MAX_ITEMS_PER_KIND, MAX_LIST_DEPTH,
    MAX_MEMORY_FILES, MAX_SCAN_ENTRIES, MAX_SKILL_DEPTH, MAX_SKILL_FILES,
};
use crate::locations::memory_dir;
use crate::{ItemKind, Level, Roots};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub level: Level,
    pub kind: ItemKind,
    pub name: String,
    pub path: PathBuf,
    pub description: Option<String>,
    pub problem: Option<String>,
    /// The file links outside its level's folder.
    pub outside: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scan {
    pub items: Vec<Found>,
    pub truncated: usize,
    pub unreadable: usize,
}

/// The truncated and unreadable counts of one level.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub truncated: usize,
    pub unreadable: usize,
}

pub fn scan(roots: &Roots) -> Scan {
    scan_counted(roots).0
}

/// [`scan`], with each level's own counts.
pub fn scan_counted(roots: &Roots) -> (Scan, BTreeMap<Level, Counts>) {
    let mut walker = Walker::new(true);
    walker.walk(roots);
    let mut items = std::mem::take(&mut walker.items);
    items.sort_by_cached_key(|f| {
        (
            kind_rank(f.kind),
            f.name.to_lowercase(),
            f.name.clone(),
            f.level,
            f.path.clone(),
        )
    });
    let total = walker
        .counts
        .values()
        .fold(Counts::default(), |t, c| Counts {
            truncated: t.truncated + c.truncated,
            unreadable: t.unreadable + c.unreadable,
        });
    let scan = Scan {
        items,
        truncated: total.truncated,
        unreadable: total.unreadable,
    };
    (scan, walker.counts)
}

/// For each item, the level of the item of the same kind and name that the agent uses instead.
pub fn shadowed(items: &[Found]) -> Vec<Option<Level>> {
    let present: HashSet<(Level, u8, &str)> = items
        .iter()
        .map(|f| (f.level, kind_rank(f.kind), f.name.as_str()))
        .collect();
    items
        .iter()
        .map(|f| {
            let (lower, winner) = match f.kind {
                ItemKind::Agent | ItemKind::OutputStyle => (Level::User, Level::Project),
                ItemKind::Command | ItemKind::Skill => (Level::Project, Level::User),
                _ => return None,
            };
            let clash = present.contains(&(winner, kind_rank(f.kind), f.name.as_str()));
            (f.level == lower && clash).then_some(winner)
        })
        .collect()
}

/// A fingerprint of the sizes and modification times of what [`scan`] reads, as hex SHA-256.
pub fn stamp(roots: &Roots) -> String {
    let mut walker = Walker::new(false);
    walker.walk(roots);
    for (level, c) in &walker.counts {
        walker.hash.update([*level as u8]);
        walker.hash.update((c.truncated as u64).to_le_bytes());
        walker.hash.update((c.unreadable as u64).to_le_bytes());
    }
    walker
        .hash
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// One of a skill's other files: its path below the skill's folder, and whether it links out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillFile {
    pub name: String,
    pub path: PathBuf,
    pub outside: bool,
}

/// A skill's other files, and how many were cut.
pub fn skill_files(skill_dir: &Path, root: &Path) -> (Vec<SkillFile>, usize) {
    let root = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let mut walk = SkillWalk {
        root,
        files: Vec::new(),
        entries: 0,
        seen: HashSet::new(),
    };
    walk.dir(skill_dir, &mut Vec::new());
    let mut files = walk.files;
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let cut = files.len().saturating_sub(MAX_SKILL_FILES);
    files.truncate(MAX_SKILL_FILES);
    let files = files
        .into_iter()
        .map(|(parts, path, outside)| SkillFile {
            name: parts.join("/"),
            path,
            outside,
        })
        .collect();
    (files, cut)
}

struct SkillWalk {
    root: PathBuf,
    files: Vec<(Vec<String>, PathBuf, bool)>,
    entries: usize,
    seen: HashSet<PathBuf>,
}

impl SkillWalk {
    fn dir(&mut self, dir: &Path, parts: &mut Vec<String>) {
        if let Ok(real) = fs::canonicalize(dir)
            && !self.seen.insert(real)
        {
            return;
        }
        let Ok(reader) = fs::read_dir(dir) else {
            return;
        };
        let mut entries: Vec<(OsString, PathBuf)> = Vec::new();
        for item in reader.flatten() {
            if self.entries >= MAX_SCAN_ENTRIES {
                break;
            }
            self.entries += 1;
            entries.push((item.file_name(), item.path()));
        }
        entries.sort();
        for (name, path) in entries {
            let shown = name.to_string_lossy().into_owned();
            if parts.is_empty() && same_name(&shown, "SKILL.md") {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            let (target, outside) = if meta.file_type().is_symlink() {
                match fs::canonicalize(&path).and_then(|r| fs::metadata(&r).map(|m| (r, m))) {
                    Ok((real, target)) => (target, !real.starts_with(&self.root)),
                    Err(_) => continue,
                }
            } else {
                (meta, false)
            };
            let is_dir = target.is_dir();
            if !is_dir && !target.is_file() {
                continue;
            }
            if is_dir && same_name(&shown, ".git") {
                continue;
            }
            parts.push(shown);
            if is_dir && !outside {
                if parts.len() <= MAX_SKILL_DEPTH {
                    self.dir(&path, parts);
                }
            } else {
                self.files.push((parts.clone(), path, outside));
            }
            parts.pop();
        }
    }
}

/// Each file [`stamp`]'s walk reaches, in walk order, without opening one; `shared` false walks
/// only the project's levels. The walk stops once `limit` files are answered.
pub fn walk_paths(
    roots: &Roots,
    shared: bool,
    limit: usize,
) -> Vec<(PathBuf, Level, ItemKind, Metadata)> {
    let mut walker = Walker::new(false);
    walker.paths = Some(Vec::new());
    walker.limit = limit;
    walker.full = limit == 0;
    if shared {
        walker.walk(roots);
    } else if let Some(project) = &roots.project {
        walker.begin(Level::Project);
        walker.project(&roots.config, project);
    }
    walker.paths.unwrap_or_default()
}

/// The items `paths` names in a plugin's canonical `folder`, per kind, read as a level's folders
/// are, with how many the caps left out. Each path is a folder of that kind or one item's file.
pub(crate) fn scan_plugin_paths(
    folder: &Path,
    level: Level,
    paths: &[(ItemKind, Vec<PathBuf>)],
) -> (Vec<Found>, usize) {
    let mut walker = Walker::new(true);
    walker.begin(level);
    let root = Root::Folder(folder);
    for (kind, list) in paths {
        let mut seen = HashSet::new();
        for path in list {
            walker.plugin_path(path, root, level, *kind, &mut seen);
        }
    }
    let mut items = std::mem::take(&mut walker.items);
    items.sort_by_cached_key(|f| {
        (
            kind_rank(f.kind),
            f.name.to_lowercase(),
            f.name.clone(),
            f.path.clone(),
        )
    });
    items.dedup_by(|a, b| a.kind == b.kind && a.path == b.path);
    let truncated = walker.counts.values().map(|c| c.truncated).sum();
    (items, truncated)
}

fn kind_rank(kind: ItemKind) -> u8 {
    match kind {
        ItemKind::Settings => 0,
        ItemKind::Instructions => 1,
        ItemKind::Memory => 2,
        ItemKind::Agent => 3,
        ItemKind::Command => 4,
        ItemKind::Skill => 5,
        ItemKind::OutputStyle => 6,
        ItemKind::SkillFile => 7,
        ItemKind::Keybindings => 8,
    }
}

// The file systems of macOS and Windows compare names without regard to case.
const FOLD_CASE: bool = cfg!(any(target_os = "macos", windows));

fn same_name(a: &str, b: &str) -> bool {
    a == b || (FOLD_CASE && a.eq_ignore_ascii_case(b))
}

/// The name without its `.md`, when it has one and more.
fn md_stem(name: &str) -> Option<&str> {
    let cut = name.len().checked_sub(3).filter(|&c| c > 0)?;
    let (stem, ext) = (name.get(..cut)?, name.get(cut..)?);
    same_name(ext, ".md").then_some(stem)
}

fn find<'e>(entries: &'e [Entry], name: &str) -> Option<&'e Entry> {
    entries
        .iter()
        .find(|e| e.name.to_str() == Some(name))
        .or_else(|| {
            entries
                .iter()
                .find(|e| e.name.to_str().is_some_and(|n| same_name(n, name)))
        })
}

fn hash_meta(hash: &mut Sha256, meta: &Metadata) {
    let (secs, nanos) = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or((0, 0), |d| (d.as_secs(), d.subsec_nanos()));
    hash.update(meta.len().to_le_bytes());
    hash.update(secs.to_le_bytes());
    hash.update(nanos.to_le_bytes());
}

/// The first `MAX_FRONT_MATTER_BYTES` of a file, a character cut at the end dropped.
fn read_head(path: &Path) -> io::Result<String> {
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(MAX_FRONT_MATTER_BYTES as u64)
        .read_to_end(&mut bytes)?;
    Ok(match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(e) => {
            let error = e.utf8_error();
            let mut bytes = e.into_bytes();
            if error.error_len().is_none() {
                bytes.truncate(error.valid_up_to());
            }
            String::from_utf8_lossy(&bytes).into_owned()
        }
    })
}

/// The description and the problem of a Markdown item's front matter.
fn describe(text: &str) -> (Option<String>, Option<String>) {
    match front_matter(text) {
        Ok(Some(front)) => {
            let description = front
                .fields
                .iter()
                .find(|(k, _)| k == "description")
                .and_then(|(_, v)| description(v));
            (description, None)
        }
        Ok(None) => (None, None),
        Err(problem) => (None, Some(problem)),
    }
}

fn description(raw: &str) -> Option<String> {
    let cleaned = peroun_cli::text::clean(raw, usize::MAX);
    let text = cleaned.trim();
    if text.is_empty() {
        return None;
    }
    if text.chars().count() <= MAX_DESCRIPTION_CHARS {
        return Some(text.to_string());
    }
    let mut cut: String = text.chars().take(MAX_DESCRIPTION_CHARS - 1).collect();
    cut.push('…');
    Some(cut)
}

/// Where a link may point and still be followed: under a canonical folder, or nowhere but the
/// file itself.
#[derive(Clone, Copy)]
enum Root<'a> {
    Folder(&'a Path),
    Itself,
}

struct Entry {
    name: OsString,
    path: PathBuf,
    /// As `symlink_metadata` gives it.
    meta: Metadata,
}

enum Target {
    File { meta: Metadata, outside: bool },
    Dir,
}

/// One walk over every level's files; `read` opens Markdown items for their front matter, else
/// only their metadata goes into `hash`.
struct Walker {
    read: bool,
    items: Vec<Found>,
    hash: Sha256,
    counts: BTreeMap<Level, Counts>,
    per_kind: HashMap<(Level, u8), usize>,
    /// The level whose entry budget is being spent; the project's covers its local files.
    level: Level,
    entries: usize,
    stopped: bool,
    paths: Option<Vec<(PathBuf, Level, ItemKind, Metadata)>>,
    limit: usize,
    /// `limit` files were answered; nothing more is listed.
    full: bool,
}

impl Walker {
    fn new(read: bool) -> Walker {
        Walker {
            read,
            items: Vec::new(),
            hash: Sha256::new(),
            counts: BTreeMap::new(),
            per_kind: HashMap::new(),
            level: Level::Managed,
            entries: 0,
            stopped: false,
            paths: None,
            limit: usize::MAX,
            full: false,
        }
    }

    fn begin(&mut self, level: Level) {
        self.level = level;
        self.entries = 0;
        self.stopped = false;
    }

    fn counts(&mut self, level: Level) -> &mut Counts {
        self.counts.entry(level).or_default()
    }

    fn unreadable(&mut self) {
        let level = self.level;
        self.counts(level).unreadable += 1;
    }

    fn walk(&mut self, roots: &Roots) {
        self.begin(Level::Managed);
        if let Some(dir) = roots.managed.iter().find(|d| d.is_dir()) {
            self.managed(dir);
        }
        self.begin(Level::User);
        self.user(&roots.config);
        if let Some(project) = &roots.project {
            self.begin(Level::Project);
            self.project(&roots.config, project);
        }
    }

    /// The canonical form of a folder that is a level's root; `None` when it is absent.
    fn root_of(&mut self, dir: &Path) -> Option<PathBuf> {
        match fs::canonicalize(dir) {
            Ok(real) => Some(real),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(_) => {
                self.unreadable();
                None
            }
        }
    }

    fn managed(&mut self, dir: &Path) {
        let Some(real) = self.root_of(dir) else {
            return;
        };
        let root = Root::Folder(&real);
        let entries = self.list(dir);
        let (level, settings) = (Level::Managed, ItemKind::Settings);
        self.file(&entries, "managed-settings.json", root, level, settings);
        self.file(&entries, "CLAUDE.md", root, level, ItemKind::Instructions);
    }

    fn user(&mut self, config: &Path) {
        let Some(real) = self.root_of(config) else {
            return;
        };
        let root = Root::Folder(&real);
        let entries = self.list(config);
        let level = Level::User;
        self.file(&entries, "settings.json", root, level, ItemKind::Settings);
        self.file(&entries, "CLAUDE.md", root, level, ItemKind::Instructions);
        let keys = ItemKind::Keybindings;
        self.file(&entries, "keybindings.json", root, level, keys);
        self.folders(&entries, root, level);
    }

    fn project(&mut self, config: &Path, project: &Path) {
        let entries = self.list(project);
        let mine = Root::Itself;
        self.file(
            &entries,
            "CLAUDE.md",
            mine,
            Level::Project,
            ItemKind::Instructions,
        );
        self.file(
            &entries,
            "CLAUDE.local.md",
            mine,
            Level::Local,
            ItemKind::Instructions,
        );
        let dot = find(&entries, ".claude")
            .map(|e| e.path.clone())
            .filter(|p| p.is_dir());
        if let Some(dot) = dot
            && let Some(real) = self.root_of(&dot)
        {
            let root = Root::Folder(&real);
            let inner = self.list(&dot);
            let (project, local) = (Level::Project, Level::Local);
            self.file(&inner, "settings.json", root, project, ItemKind::Settings);
            self.file(
                &inner,
                "settings.local.json",
                root,
                local,
                ItemKind::Settings,
            );
            self.file(&inner, "CLAUDE.md", root, project, ItemKind::Instructions);
            self.folders(&inner, root, project);
        }
        self.memory(config, project);
    }

    fn memory(&mut self, config: &Path, project: &Path) {
        let project = fs::canonicalize(project).unwrap_or_else(|_| project.to_path_buf());
        let dir = memory_dir(config, &project);
        let Ok(config_real) = fs::canonicalize(config) else {
            return;
        };
        let Some(real) = self.root_of(&dir) else {
            return;
        };
        if !real.starts_with(&config_real) {
            self.unreadable();
            return;
        }
        if !real.is_dir() {
            return;
        }
        let entries = self.list(&dir);
        let root = Root::Folder(&config_real);
        self.md_files(&entries, root, Level::Project, ItemKind::Memory);
    }

    fn folders(&mut self, entries: &[Entry], root: Root<'_>, level: Level) {
        if let Some(dir) = self.dir(entries, "agents", root) {
            let inner = self.list(&dir);
            self.md_files(&inner, root, level, ItemKind::Agent);
        }
        if let Some(dir) = self.dir(entries, "commands", root) {
            let (kind, mut seen) = (ItemKind::Command, HashSet::new());
            self.tree(&dir, root, (level, kind, ":"), &mut Vec::new(), &mut seen);
        }
        if let Some(dir) = self.dir(entries, "skills", root) {
            self.skills(&dir, root, level);
        }
        if let Some(dir) = self.dir(entries, "output-styles", root) {
            let inner = self.list(&dir);
            self.md_files(&inner, root, level, ItemKind::OutputStyle);
        }
        if let Some(dir) = self.dir(entries, "rules", root) {
            let (kind, mut seen) = (ItemKind::Instructions, HashSet::new());
            self.tree(&dir, root, (level, kind, "/"), &mut Vec::new(), &mut seen);
        }
    }

    fn dir(&mut self, entries: &[Entry], name: &str, root: Root<'_>) -> Option<PathBuf> {
        let entry = find(entries, name)?;
        match self.target(entry, root)? {
            Target::Dir => Some(entry.path.clone()),
            Target::File { .. } => None,
        }
    }

    fn file(
        &mut self,
        entries: &[Entry],
        name: &str,
        root: Root<'_>,
        level: Level,
        kind: ItemKind,
    ) {
        let Some(entry) = find(entries, name) else {
            return;
        };
        let spending = std::mem::replace(&mut self.level, level);
        let target = self.target(entry, root);
        self.level = spending;
        if let Some(Target::File { meta, outside }) = target {
            let shown = entry.name.to_string_lossy().into_owned();
            self.add(level, kind, shown, entry, &meta, outside);
        }
    }

    /// The `*.md` files directly in a folder.
    fn md_files(&mut self, entries: &[Entry], root: Root<'_>, level: Level, kind: ItemKind) {
        for entry in entries {
            let name = entry.name.to_string_lossy();
            let Some(stem) = md_stem(&name).map(str::to_string) else {
                continue;
            };
            if let Some(Target::File { meta, outside }) = self.target(entry, root) {
                self.add(level, kind, stem, entry, &meta, outside);
            }
        }
    }

    /// The `**/*.md` files under a folder, at most `MAX_LIST_DEPTH` folders deep, named by their
    /// folders and stem joined with `sep`.
    fn tree(
        &mut self,
        dir: &Path,
        root: Root<'_>,
        (level, kind, sep): (Level, ItemKind, &str),
        prefix: &mut Vec<String>,
        seen: &mut HashSet<PathBuf>,
    ) {
        if let Ok(real) = fs::canonicalize(dir)
            && !seen.insert(real)
        {
            return;
        }
        let entries = self.list(dir);
        for entry in &entries {
            let name = entry.name.to_string_lossy().into_owned();
            let file_type = entry.meta.file_type();
            if !file_type.is_dir() && !file_type.is_symlink() && md_stem(&name).is_none() {
                continue;
            }
            match self.target(entry, root) {
                Some(Target::Dir) if prefix.len() < MAX_LIST_DEPTH => {
                    prefix.push(name);
                    self.tree(&entry.path, root, (level, kind, sep), prefix, seen);
                    prefix.pop();
                }
                Some(Target::File { meta, outside }) => {
                    if let Some(stem) = md_stem(&name) {
                        let mut parts = prefix.clone();
                        parts.push(stem.to_string());
                        self.add(level, kind, parts.join(sep), entry, &meta, outside);
                    }
                }
                _ => {}
            }
        }
    }

    /// `<name>/SKILL.md` for each folder.
    fn skills(&mut self, dir: &Path, root: Root<'_>, level: Level) {
        let entries = self.list(dir);
        for entry in &entries {
            let file_type = entry.meta.file_type();
            if !file_type.is_dir() && !file_type.is_symlink() {
                continue;
            }
            if !matches!(self.target(entry, root), Some(Target::Dir)) {
                continue;
            }
            let Some(skill) = self.skill_file(&entry.path) else {
                continue;
            };
            if let Some(Target::File { meta, outside }) = self.target(&skill, root) {
                let name = entry.name.to_string_lossy().into_owned();
                self.add(level, ItemKind::Skill, name, &skill, &meta, outside);
            }
        }
    }

    // A folder's `SKILL.md` by its name, so a skill's other files are not read; a case-sensitive
    // volume on a system that ignores case is listed instead.
    fn skill_file(&mut self, dir: &Path) -> Option<Entry> {
        if !self.spend() {
            return None;
        }
        let path = dir.join("SKILL.md");
        match fs::symlink_metadata(&path) {
            Ok(meta) => Some(Entry {
                name: OsString::from("SKILL.md"),
                path,
                meta,
            }),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                if !FOLD_CASE {
                    return None;
                }
                let entries = self.list(dir);
                let found = find(&entries, "SKILL.md")?;
                Some(Entry {
                    name: found.name.clone(),
                    path: found.path.clone(),
                    meta: found.meta.clone(),
                })
            }
            Err(_) => {
                self.unreadable();
                None
            }
        }
    }

    fn plugin_path(
        &mut self,
        path: &Path,
        root: Root<'_>,
        level: Level,
        kind: ItemKind,
        seen: &mut HashSet<PathBuf>,
    ) {
        let Ok(meta) = fs::symlink_metadata(path) else {
            return;
        };
        let Some(name) = path.file_name().map(OsString::from) else {
            return;
        };
        let entry = Entry {
            name,
            path: path.to_path_buf(),
            meta,
        };
        match self.target(&entry, root) {
            Some(Target::Dir) if kind == ItemKind::Command => {
                self.tree(path, root, (level, kind, ":"), &mut Vec::new(), seen);
            }
            Some(Target::Dir) => {
                if let Ok(real) = fs::canonicalize(path)
                    && !seen.insert(real)
                {
                    return;
                }
                if kind == ItemKind::Skill {
                    self.skills(path, root, level);
                } else {
                    let inner = self.list(path);
                    self.md_files(&inner, root, level, kind);
                }
            }
            Some(Target::File { meta, outside }) => {
                let shown = entry.name.to_string_lossy().into_owned();
                let name = if kind == ItemKind::Skill {
                    let parent = path.parent().and_then(Path::file_name);
                    match parent {
                        Some(p) if same_name(&shown, "SKILL.md") => {
                            p.to_string_lossy().into_owned()
                        }
                        _ => return,
                    }
                } else {
                    match md_stem(&shown) {
                        Some(stem) => stem.to_string(),
                        None => return,
                    }
                };
                self.add(level, kind, name, &entry, &meta, outside);
            }
            None => {}
        }
    }

    /// What an entry is once a link is followed; a link out of `root` to a folder, or one that
    /// cannot be followed, is counted as unreadable.
    fn target(&mut self, entry: &Entry, root: Root<'_>) -> Option<Target> {
        let meta = &entry.meta;
        if !meta.file_type().is_symlink() {
            return if meta.is_dir() {
                Some(Target::Dir)
            } else if meta.is_file() {
                Some(Target::File {
                    meta: meta.clone(),
                    outside: false,
                })
            } else {
                None
            };
        }
        let resolved = fs::canonicalize(&entry.path)
            .and_then(|real| fs::metadata(&real).map(|target| (real, target)));
        let Ok((real, target)) = resolved else {
            self.unreadable();
            return None;
        };
        let inside = match root {
            Root::Folder(folder) => real.starts_with(folder),
            Root::Itself => false,
        };
        if target.is_dir() {
            if inside {
                return Some(Target::Dir);
            }
            self.unreadable();
            None
        } else if target.is_file() {
            Some(Target::File {
                meta: target,
                outside: !inside,
            })
        } else {
            None
        }
    }

    /// Takes one entry from the level's budget; once it is spent reading stops, counted once.
    fn spend(&mut self) -> bool {
        if self.stopped || self.full {
            return false;
        }
        if self.entries >= MAX_SCAN_ENTRIES {
            self.stopped = true;
            let level = self.level;
            self.counts(level).truncated += 1;
            return false;
        }
        self.entries += 1;
        true
    }

    /// A folder's entries by name, each with its `symlink_metadata`.
    fn list(&mut self, dir: &Path) -> Vec<Entry> {
        let mut out = Vec::new();
        if self.stopped || self.full {
            return out;
        }
        let reader = match fs::read_dir(dir) {
            Ok(reader) => reader,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return out,
            Err(_) => {
                self.unreadable();
                return out;
            }
        };
        for item in reader {
            if !self.spend() {
                break;
            }
            let Ok(item) = item else {
                self.unreadable();
                continue;
            };
            let path = item.path();
            match fs::symlink_metadata(&path) {
                Ok(meta) => out.push(Entry {
                    name: item.file_name(),
                    path,
                    meta,
                }),
                Err(_) => self.unreadable(),
            }
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    fn add(
        &mut self,
        level: Level,
        kind: ItemKind,
        name: String,
        entry: &Entry,
        meta: &Metadata,
        outside: bool,
    ) {
        if self.full {
            return;
        }
        let cap = match kind {
            ItemKind::Memory => MAX_MEMORY_FILES.min(MAX_ITEMS_PER_KIND),
            _ => MAX_ITEMS_PER_KIND,
        };
        let taken = self.per_kind.entry((level, kind_rank(kind))).or_default();
        if *taken >= cap {
            self.counts(level).truncated += 1;
            return;
        }
        *taken += 1;
        if let Some(paths) = &mut self.paths {
            paths.push((entry.path.clone(), level, kind, meta.clone()));
            self.full = paths.len() >= self.limit;
            return;
        }
        if !self.read {
            let bytes = entry.path.as_os_str().as_encoded_bytes();
            self.hash.update((bytes.len() as u64).to_le_bytes());
            self.hash.update(bytes);
            hash_meta(&mut self.hash, &entry.meta);
            hash_meta(&mut self.hash, meta);
            return;
        }
        let (description, problem) = match kind {
            ItemKind::Settings | ItemKind::Keybindings => (None, None),
            _ => match read_head(&entry.path) {
                Ok(text) => describe(&text),
                Err(_) => {
                    self.counts(level).unreadable += 1;
                    return;
                }
            },
        };
        self.items.push(Found {
            level,
            kind,
            name,
            path: entry.path.clone(),
            description,
            problem,
            outside,
        });
    }
}
