use std::collections::{BTreeSet, HashSet, VecDeque};
use std::path::{Path, PathBuf};

use crate::run::{GitError, Limits, Printed, run_git, run_git_prefix};

pub const MAX_LISTED_FILES: usize = 50_000;
pub const WALK_MAX_ENTRIES: usize = 20_000;
pub const WALK_MAX_DEPTH: usize = 12;
const RANK_MAX: usize = 200;
const NOT_A_REPO: &str = "fatal: not a git repository";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Folder,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub kind: EntryKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FileList {
    pub entries: Vec<Entry>,
    pub truncated: bool,
    pub repo: bool,
}

/// What git tracks or would track under `dir`, or a bounded walk when `dir` is not in a work
/// tree. Paths are relative to `dir` and use `/`.
pub fn list_files(dir: &Path, git: &Path, limits: Limits) -> Result<FileList, GitError> {
    match run_git(git, dir, &["rev-parse", "--is-inside-work-tree"], limits) {
        Ok(out) if String::from_utf8_lossy(&out).trim() == "true" => {}
        Ok(_) | Err(GitError::NotFound) => return walk_files(dir),
        Err(GitError::Failed(reason)) if reason.starts_with(NOT_A_REPO) => return walk_files(dir),
        // A repository git cannot read, such as one it does not trust, is never walked: the
        // walk would list the files it ignores.
        Err(e) => return Err(e),
    }
    let args = [
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
    ];
    match run_git_prefix(git, dir, &args, limits)? {
        Printed::All(out) => Ok(from_git_output(&out, false)),
        Printed::Prefix(mut out) => {
            let whole = out.iter().rposition(|&b| b == 0).unwrap_or(0);
            out.truncate(whole);
            Ok(from_git_output(&out, true))
        }
    }
}

// A double quote would end the `@"..."` mention the picker writes. Names that are not UTF-8 are
// skipped where they are read, as they would name a file that does not exist.
fn mentionable(name: &str) -> bool {
    !name.contains('"')
}

fn from_git_output(out: &[u8], cut: bool) -> FileList {
    let sep = if out.contains(&0) { 0 } else { b'\n' };
    let pieces: Vec<&str> = out
        .split(|&b| b == sep)
        .filter_map(|p| std::str::from_utf8(p).ok())
        .filter(|p| mentionable(p))
        .collect();
    let mut seen = HashSet::new();
    let mut entries = Vec::new();
    let mut folders = BTreeSet::new();
    let mut truncated = cut;
    for piece in pieces {
        let piece = piece.trim_end_matches(['\r', '\n']);
        let path = clean(piece);
        if path.is_empty() || !seen.insert(path.clone()) {
            continue;
        }
        if piece.ends_with('/') {
            add_parents(&mut folders, &path);
            folders.insert(path);
            continue;
        }
        if entries.len() == MAX_LISTED_FILES {
            truncated = true;
            break;
        }
        add_parents(&mut folders, &path);
        entries.push(Entry {
            path,
            kind: EntryKind::File,
        });
    }
    entries.extend(folders.into_iter().map(|path| Entry {
        path,
        kind: EntryKind::Folder,
    }));
    FileList {
        entries,
        truncated,
        repo: true,
    }
}

fn add_parents(folders: &mut BTreeSet<String>, path: &str) {
    let mut parent = path;
    while let Some((up, _)) = parent.rsplit_once('/') {
        folders.insert(up.to_string());
        parent = up;
    }
}

fn clean(path: &str) -> String {
    let mut path = path;
    while let Some(rest) = path.strip_prefix("./") {
        path = rest;
    }
    path.trim_end_matches('/').to_string()
}

/// A breadth-first walk of `dir` that skips hidden names and `node_modules`, lists symlinks
/// without following them and stops at [`WALK_MAX_DEPTH`] levels and [`WALK_MAX_ENTRIES`].
pub fn walk_files(dir: &Path) -> Result<FileList, GitError> {
    let root = std::fs::read_dir(dir)
        .map_err(|_| GitError::Failed("the folder could not be read".to_string()))?;
    let mut list = FileList::default();
    let mut queue: VecDeque<(PathBuf, String, usize)> = VecDeque::new();
    let mut pending = Some(root);
    let mut current = (String::new(), 0);
    loop {
        let reader = match pending.take() {
            Some(reader) => reader,
            None => {
                let Some((path, rel, depth)) = queue.pop_front() else {
                    break;
                };
                current = (rel, depth);
                match std::fs::read_dir(&path) {
                    Ok(reader) => reader,
                    Err(_) => continue,
                }
            }
        };
        let mut children: Vec<_> = reader.filter_map(Result::ok).collect();
        children.sort_by_key(std::fs::DirEntry::file_name);
        let (prefix, depth) = (&current.0, current.1 + 1);
        for child in children {
            let Some(name) = child.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            let Ok(kind) = child.file_type() else {
                continue;
            };
            if !mentionable(&name) {
                continue;
            }
            if name.starts_with('.') || (kind.is_dir() && name == "node_modules") {
                continue;
            }
            if list.entries.len() == WALK_MAX_ENTRIES {
                list.truncated = true;
                return Ok(list);
            }
            let rel = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            let folder = kind.is_dir();
            if folder && depth < WALK_MAX_DEPTH {
                queue.push_back((child.path(), rel.clone(), depth));
            }
            list.entries.push(Entry {
                path: rel,
                kind: if folder {
                    EntryKind::Folder
                } else {
                    EntryKind::File
                },
            });
        }
    }
    Ok(list)
}

/// The best `limit` entries (1 to 200) for `query`; see the tiers in [`tier`].
pub fn rank(list: &FileList, query: &str, limit: usize) -> Vec<Entry> {
    let limit = limit.clamp(1, RANK_MAX);
    let query = query.trim().to_lowercase();
    let query = query.strip_prefix('@').unwrap_or(&query);
    if query.is_empty() {
        let mut all: Vec<&Entry> = list.entries.iter().collect();
        all.sort_by(|a, b| {
            (a.kind != EntryKind::Folder, depth(&a.path), &a.path).cmp(&(
                b.kind != EntryKind::Folder,
                depth(&b.path),
                &b.path,
            ))
        });
        return all.into_iter().take(limit).cloned().collect();
    }
    let mut found: Vec<(u8, usize, &Entry)> = list
        .entries
        .iter()
        .filter_map(|e| tier(&e.path.to_lowercase(), query).map(|t| (t, e.path.chars().count(), e)))
        .collect();
    found.sort_by(|a, b| (a.0, a.1, &a.2.path).cmp(&(b.0, b.1, &b.2.path)));
    found
        .into_iter()
        .take(limit)
        .map(|(_, _, e)| e.clone())
        .collect()
}

/// 0: the base name starts with the query; 1: the base name holds it; 2: the path holds it;
/// 3: its characters appear in order. A query with `/` is matched against the path only.
fn tier(path: &str, query: &str) -> Option<u8> {
    if !query.contains('/') {
        let base = path.rsplit('/').next().unwrap_or(path);
        if base.starts_with(query) {
            return Some(0);
        }
        if base.contains(query) {
            return Some(1);
        }
    }
    if path.contains(query) {
        return Some(2);
    }
    let mut chars = path.chars();
    query.chars().all(|q| chars.any(|c| c == q)).then_some(3)
}

fn depth(path: &str) -> usize {
    path.matches('/').count()
}
