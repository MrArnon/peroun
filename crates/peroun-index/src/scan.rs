use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileRole {
    Session,
    Subagent { parent_session_id: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionFile {
    pub path: PathBuf,
    pub id: String,
    pub role: FileRole,
}

fn is_jsonl(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "jsonl")
}

fn is_vanished(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied
    )
}

// Below the root, entries and directories that vanish or are unreadable are skipped.
fn tolerant_children(dir: &Path) -> io::Result<Vec<(PathBuf, fs::FileType)>> {
    match children(dir) {
        Err(e) if is_vanished(&e) => Ok(Vec::new()),
        other => other,
    }
}

// `DirEntry::file_type` does not follow symlinks, so links are skipped.
fn children(dir: &Path) -> io::Result<Vec<(PathBuf, fs::FileType)>> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = match entry {
            Ok(e) => e,
            Err(e) if is_vanished(&e) => continue,
            Err(e) => return Err(e),
        };
        match entry.file_type() {
            Ok(ty) => out.push((entry.path(), ty)),
            Err(e) if is_vanished(&e) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(out)
}

fn collect_subagents(
    dir: &Path,
    session_dir: &Path,
    parent: &str,
    out: &mut Vec<SessionFile>,
) -> io::Result<()> {
    for (path, ty) in tolerant_children(dir)? {
        if ty.is_dir() {
            collect_subagents(&path, session_dir, parent, out)?;
        } else if ty.is_file()
            && is_jsonl(&path)
            && let Ok(rel) = path.strip_prefix(session_dir)
        {
            let parts: Vec<String> = rel
                .with_extension("")
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect();
            out.push(SessionFile {
                path,
                id: format!("{parent}/{}", parts.join("/")),
                role: FileRole::Subagent {
                    parent_session_id: parent.to_string(),
                },
            });
        }
    }
    Ok(())
}

// Maps one path to its identity by layout alone; the file need not exist.
pub(crate) fn classify(projects_dir: &Path, path: &Path) -> Option<SessionFile> {
    if !is_jsonl(path) {
        return None;
    }
    let parts: Vec<String> = path
        .strip_prefix(projects_dir)
        .ok()?
        .with_extension("")
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    let (id, role) = match parts.as_slice() {
        [_, id] => (id.clone(), FileRole::Session),
        [_, parent, sub, rest @ ..] if sub == "subagents" && !rest.is_empty() => (
            format!("{parent}/{sub}/{}", rest.join("/")),
            FileRole::Subagent {
                parent_session_id: parent.clone(),
            },
        ),
        _ => return None,
    };
    Some(SessionFile {
        path: path.to_path_buf(),
        id,
        role,
    })
}

pub fn discover(projects_dir: &Path) -> io::Result<Vec<SessionFile>> {
    let top = match children(projects_dir) {
        Ok(c) => c,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut out = Vec::new();
    for (project, ty) in top {
        if !ty.is_dir() {
            continue;
        }
        for (path, ty) in tolerant_children(&project)? {
            let Some(stem) = path.file_stem().map(|s| s.to_string_lossy().into_owned()) else {
                continue;
            };
            if ty.is_file() && is_jsonl(&path) {
                out.push(SessionFile {
                    path,
                    id: stem,
                    role: FileRole::Session,
                });
            } else if ty.is_dir() {
                let subagents = path.join("subagents");
                if fs::symlink_metadata(&subagents).is_ok_and(|m| m.is_dir()) {
                    let name = path.file_name().map(|s| s.to_string_lossy().into_owned());
                    if let Some(name) = name {
                        collect_subagents(&subagents, &path, &name, &mut out)?;
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn unreadable_project_dir_is_skipped() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir_all(tmp.path().join("ok")).unwrap();
        fs::write(tmp.path().join("ok/a.jsonl"), "{}\n").unwrap();
        let locked = tmp.path().join("locked");
        fs::create_dir_all(&locked).unwrap();
        fs::write(locked.join("b.jsonl"), "{}\n").unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();

        let still_readable = fs::read_dir(&locked).is_ok();
        let found = discover(tmp.path());
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        if still_readable && nix::unistd::geteuid().is_root() {
            return;
        }

        let ids: Vec<_> = found.unwrap().into_iter().map(|f| f.id).collect();
        assert_eq!(ids, vec!["a"]);
    }
}
