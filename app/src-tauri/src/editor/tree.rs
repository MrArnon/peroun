//! One level of a known folder for the file tree.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use tauri::AppHandle;

use super::{EntryKind, FolderEntry, FolderList};
use crate::known_folder::{check_known, known_folders};
use crate::links::{is_inside, plain_form};

pub const MAX_FOLDER_ENTRIES: usize = 10_000;
pub const CANNOT_LIST: &str = "Peroun cannot open this folder here";

const LINKS_WITHIN: Duration = Duration::from_secs(2);

/// The direct entries of `rel` inside the known, canonical `folder`, without following links
/// except to tell whether they stay inside.
pub fn list_folder_with(folder: &Path, rel: &str) -> Result<FolderList, String> {
    let refused = || CANNOT_LIST.to_string();
    let root = fs::canonicalize(folder).map_err(|_| refused())?;
    let target = if rel.is_empty() {
        root.clone()
    } else {
        let parts = parts(rel).ok_or_else(refused)?;
        let joined = parts.iter().fold(root.clone(), |p, part| p.join(part));
        let real = fs::canonicalize(joined).map_err(|_| refused())?;
        if !real.is_dir() || !is_inside(&real, &root) || in_git_dir(&real, &root) {
            return Err(refused());
        }
        real
    };
    let reader = fs::read_dir(&target).map_err(|_| refused())?;
    let mut kept: Vec<(String, EntryKind)> = Vec::new();
    let mut total = 0u32;
    let mut unreadable = 0u32;
    for entry in reader {
        let Ok(entry) = entry else {
            unreadable += 1;
            continue;
        };
        let Ok(name) = entry.file_name().into_string() else {
            unreadable += 1;
            continue;
        };
        if is_git(&name) {
            continue;
        }
        total += 1;
        if kept.len() >= MAX_FOLDER_ENTRIES {
            continue;
        }
        let kind = match entry.file_type() {
            Ok(t) if t.is_symlink() => EntryKind::Link,
            Ok(t) if t.is_dir() => EntryKind::Folder,
            _ => EntryKind::File,
        };
        kept.push((name, kind));
    }
    let links: Vec<(usize, PathBuf)> = kept
        .iter()
        .enumerate()
        .filter(|(_, (_, kind))| *kind == EntryKind::Link)
        .map(|(i, (name, _))| (i, target.join(name)))
        .collect();
    let resolved = resolve_links(links, root.clone());
    let mut entries: Vec<(FolderEntry, bool)> = kept
        .into_iter()
        .enumerate()
        .map(|(i, (name, kind))| {
            let (inside, folder) = match kind {
                EntryKind::Link => resolved.get(&i).copied().unwrap_or((false, false)),
                EntryKind::Folder => (true, true),
                EntryKind::File => (true, false),
            };
            let repo = kind == EntryKind::Folder && holds_git(&target.join(&name));
            let entry = FolderEntry {
                name,
                kind,
                inside,
                repo,
            };
            (entry, folder)
        })
        .collect();
    // Folders and links to folders first; by name without regard to case, then the exact name.
    entries.sort_by_cached_key(|(e, folder)| (!*folder, e.name.to_lowercase(), e.name.clone()));
    Ok(FolderList {
        root: plain_form(root).to_string_lossy().into_owned(),
        entries: entries.into_iter().map(|(e, _)| e).collect(),
        total,
        unreadable,
    })
}

/// The segments of `rel`, refused on every system when one is empty, `.`, `..` or `.git`, or the
/// path holds a NUL or a backslash or starts with a drive.
fn parts(rel: &str) -> Option<Vec<&str>> {
    let drive = matches!(rel.as_bytes(), [d, b':', ..] if d.is_ascii_alphabetic());
    if drive || rel.contains(['\0', '\\']) || (cfg!(windows) && rel.contains(':')) {
        return None;
    }
    let parts: Vec<&str> = rel.split('/').collect();
    parts
        .iter()
        .all(|p| !matches!(*p, "" | "." | "..") && !is_git(p))
        .then_some(parts)
}

/// Whether `folder` holds a `.git` folder or file itself, not through a link.
fn holds_git(folder: &Path) -> bool {
    fs::symlink_metadata(folder.join(".git")).is_ok_and(|m| m.is_dir() || m.is_file())
}

fn is_git(name: &str) -> bool {
    name.eq_ignore_ascii_case(".git")
}

/// Whether the canonical `real` is a git directory under `root` or inside one, as a link can lead.
fn in_git_dir(real: &Path, root: &Path) -> bool {
    real.strip_prefix(root).map_or(true, |rel| {
        rel.components()
            .any(|c| c.as_os_str().to_str().is_some_and(is_git))
    })
}

/// For each link, whether it leads to a file or folder inside `root` and whether to a folder;
/// on a helper thread, so links still unresolved after [`LINKS_WITHIN`] are left out.
fn resolve_links(
    links: Vec<(usize, PathBuf)>,
    root: PathBuf,
) -> std::collections::HashMap<usize, (bool, bool)> {
    let mut resolved = std::collections::HashMap::new();
    if links.is_empty() {
        return resolved;
    }
    let count = links.len();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for (i, path) in links {
            let answer = fs::canonicalize(&path)
                .ok()
                .and_then(|real| fs::metadata(&real).ok().map(|m| (real, m)))
                .map_or((false, false), |(real, meta)| {
                    let kind = meta.is_file() || meta.is_dir();
                    (kind && is_inside(&real, &root), meta.is_dir())
                });
            if tx.send((i, answer)).is_err() {
                break;
            }
        }
    });
    let deadline = Instant::now() + LINKS_WITHIN;
    while resolved.len() < count {
        let left = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left) {
            Ok((i, answer)) => {
                resolved.insert(i, answer);
            }
            Err(_) => break,
        }
    }
    resolved
}

pub fn files_list_with(cwd: &str, rel: &str, known: &[PathBuf]) -> Result<FolderList, String> {
    let folder = check_known(cwd, known)?;
    if super::save::in_git(&folder) {
        return Err(CANNOT_LIST.to_string());
    }
    list_folder_with(&folder, rel)
}

#[tauri::command]
pub async fn files_list(app: AppHandle, cwd: String, rel: String) -> Result<FolderList, String> {
    tauri::async_runtime::spawn_blocking(move || files_list_with(&cwd, &rel, &known_folders(&app)))
        .await
        .map_err(|_| CANNOT_LIST.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_directories_are_never_listed() {
        let tmp = tempfile::TempDir::new().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        for git_dir in [root.join(".git"), root.join("sub").join(".git")] {
            fs::create_dir_all(git_dir.join("hooks")).unwrap();
            fs::write(git_dir.join("HEAD"), "ref: refs/heads/fake\n").unwrap();
        }
        for rel in [".git", ".GIT", ".git/hooks", "sub/.git", "sub/.Git/hooks"] {
            assert_eq!(
                list_folder_with(&root, rel),
                Err(CANNOT_LIST.to_string()),
                "{rel}"
            );
        }
        assert!(list_folder_with(&root, "sub").is_ok());
        let known = [root.clone()];
        for cwd in [root.join(".git"), root.join("sub/.git/hooks")] {
            let cwd = cwd.to_string_lossy().into_owned();
            for rel in ["", "hooks"] {
                assert_eq!(
                    files_list_with(&cwd, rel, &known),
                    Err(CANNOT_LIST.to_string()),
                    "{cwd} {rel}"
                );
            }
        }
        let sub = root.join("sub").to_string_lossy().into_owned();
        assert!(files_list_with(&sub, "", &known).is_ok());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.join(".git"), root.join("g")).unwrap();
            std::os::unix::fs::symlink(root.join("sub/.git/hooks"), root.join("h")).unwrap();
            for rel in ["g", "h"] {
                assert_eq!(
                    list_folder_with(&root, rel),
                    Err(CANNOT_LIST.to_string()),
                    "{rel}"
                );
            }
        }
    }
}
