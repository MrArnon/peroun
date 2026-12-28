//! The items and hooks installed plugins bring, read-only.

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use peroun_cli::mcp::redact_detail;
use peroun_cli::text::clean_line;
use peroun_cli::{PluginList, PluginScope};
use peroun_config::Level;
use peroun_config::limits::MAX_PLUGINS;
use peroun_config::locations::roots;
use peroun_config::mask::mask_words;
use peroun_config::plugins::{PluginRoot, scan_plugin_files};

use super::overview::{OverviewDeps, checked, hook_row};
use super::types::{ConfigItem, MAX_CONFIG_IDS, PluginItems, TEXT_PLUGIN_READ_ONLY};

const STATUS_LIMIT: usize = 2_000;

/// The plugin folders a listing names for a folder, and how many lie outside it.
pub fn roots_of(
    list: &PluginList,
    folder: Option<&Path>,
    config: &Path,
) -> (Vec<PluginRoot>, usize) {
    let (mut roots, outside) = all_roots(list, folder, config);
    roots.truncate(MAX_PLUGINS);
    (roots, outside)
}

fn all_roots(list: &PluginList, folder: Option<&Path>, config: &Path) -> (Vec<PluginRoot>, usize) {
    let plugins = plugins_folder(config);
    let folder = folder.and_then(|f| fs::canonicalize(f).ok());
    let mut roots = Vec::new();
    let mut outside = 0;
    for p in list.installed.iter().filter(|p| p.enabled) {
        let Some(install) = &p.install_path else {
            continue;
        };
        let (level, shared) = match p.scope {
            PluginScope::User => (Level::User, true),
            PluginScope::Managed => (Level::Managed, true),
            PluginScope::Project => (Level::Project, false),
            PluginScope::Local => (Level::Local, false),
            PluginScope::Other => continue,
        };
        let reaches = shared
            || folder.is_some()
                && p.project_path
                    .as_deref()
                    .and_then(|path| fs::canonicalize(path).ok())
                    == folder;
        if !reaches {
            continue;
        }
        let Ok(real) = fs::canonicalize(install) else {
            continue;
        };
        match &plugins {
            Some(dir) if real.starts_with(dir) && real != *dir => roots.push(PluginRoot {
                id: p.id.clone(),
                level,
                folder: real,
            }),
            _ => outside += 1,
        }
    }
    (roots, outside)
}

/// The `plg-<n>` ids issued for the app's run, each naming a canonical file and its plugin.
#[derive(Default)]
pub struct PluginFiles {
    inner: Mutex<Files>,
}

#[derive(Default)]
struct Files {
    next: u64,
    /// id → (file, plugin id)
    entries: HashMap<String, (PathBuf, String)>,
    by_path: HashMap<PathBuf, String>,
    order: VecDeque<String>,
}

impl PluginFiles {
    fn lock(&self) -> MutexGuard<'_, Files> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The id already issued for the file, or a new one; past the cap the oldest is dropped.
    pub fn issue(&self, path: &Path, plugin: &str) -> String {
        let mut inner = self.lock();
        let entry = (path.to_path_buf(), plugin.to_string());
        if let Some(id) = inner.by_path.get(path).cloned() {
            inner.entries.insert(id.clone(), entry);
            return id;
        }
        inner.next += 1;
        let id = format!("plg-{}", inner.next);
        inner.by_path.insert(path.to_path_buf(), id.clone());
        inner.entries.insert(id.clone(), entry);
        inner.order.push_back(id.clone());
        while inner.entries.len() > MAX_CONFIG_IDS as usize {
            let Some(old) = inner.order.pop_front() else {
                break;
            };
            if let Some((gone, _)) = inner.entries.remove(&old) {
                inner.by_path.remove(&gone);
            }
        }
        id
    }

    /// The file and plugin id an id names.
    pub fn file(&self, id: &str) -> Option<(PathBuf, String)> {
        self.lock().entries.get(id).cloned()
    }

    fn plugin_of(&self, path: &Path) -> Option<String> {
        let inner = self.lock();
        let id = inner.by_path.get(path)?;
        inner.entries.get(id).map(|(_, plugin)| plugin.clone())
    }
}

/// The read-only line of a file a plugin brings.
pub fn read_only_line(files: &PluginFiles, path: &Path) -> Option<String> {
    let real = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let plugin = files.plugin_of(&real).or_else(|| files.plugin_of(path))?;
    Some(read_only_text(&plugin))
}

fn read_only_text(plugin: &str) -> String {
    TEXT_PLUGIN_READ_ONLY.replace("{id}", plugin)
}

/// `<config>/plugins/`, canonical, when it exists.
pub(crate) fn plugins_folder(config: &Path) -> Option<PathBuf> {
    fs::canonicalize(config.join("plugins")).ok()
}

pub fn plugin_items_with(
    deps: &OverviewDeps<'_>,
    files: &PluginFiles,
    list: &dyn Fn(&Path) -> Result<PluginList, String>,
    folder: Option<&str>,
) -> Result<PluginItems, String> {
    let project = checked(deps, folder)?;
    let cwd = project.as_deref().unwrap_or(deps.scratch);
    let listing = match list(cwd) {
        Ok(listing) => listing,
        Err(e) => {
            let why = clean_line(&mask_words(&redact_detail(&e)), STATUS_LIMIT);
            return Ok(PluginItems {
                items: Vec::new(),
                hooks: Vec::new(),
                status: Some(format!("Plugin items could not be read: {why}")),
            });
        }
    };
    let config = roots(deps.env, None).config;
    let (all, outside) = all_roots(&listing, project.as_deref(), &config);
    let more = all.len().saturating_sub(MAX_PLUGINS);
    let mut out = PluginItems {
        items: Vec::new(),
        hooks: Vec::new(),
        status: None,
    };
    let (mut problems, mut truncated) = (Vec::new(), 0);
    for root in all.into_iter().take(MAX_PLUGINS) {
        let (scan, hook_files) = scan_plugin_files(&root);
        let name = root.id.split('@').next().unwrap_or(&root.id);
        for f in scan.items {
            let real = fs::canonicalize(&f.path).unwrap_or_else(|_| f.path.clone());
            out.items.push(ConfigItem {
                id: files.issue(&real, &root.id),
                level: f.level,
                kind: f.kind,
                name: format!("{name}:{}", f.name),
                path: f.path.to_string_lossy().into_owned(),
                description: f.description,
                problem: f.problem,
                read_only: Some(read_only_text(&root.id)),
                shadowed_by: None,
                plugin: Some(root.id.clone()),
                parent: None,
                import_spec: None,
            });
        }
        for (hook, file) in scan.hooks.into_iter().zip(hook_files) {
            let mut row = hook_row(&files.issue(&file, &root.id), root.level, hook, false);
            row.plugin = Some(root.id.clone());
            out.hooks.push(row);
        }
        problems.extend(scan.problems.iter().map(|p| format!("{}: {p}", root.id)));
        truncated += scan.truncated;
    }
    out.status = status(outside, more, truncated, &problems);
    Ok(out)
}

fn status(outside: usize, more: usize, truncated: usize, problems: &[String]) -> Option<String> {
    let mut parts = Vec::new();
    match outside {
        0 => {}
        1 => parts.push("1 plugin folder outside the agent's folders was not read".to_string()),
        n => parts.push(format!(
            "{n} plugin folders outside the agent's folders were not read"
        )),
    }
    if more > 0 {
        parts.push(format!("and {more} more plugins"));
    }
    if truncated > 0 {
        parts.push(format!(
            "{truncated} plugin items past the limits were not listed"
        ));
    }
    parts.extend(problems.iter().cloned());
    (!parts.is_empty()).then(|| clean_line(&mask_words(&parts.join("; ")), STATUS_LIMIT))
}
