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

// `DirEntry::file_type` does not follow symlinks, so links are skipped.
fn children(dir: &Path) -> io::Result<Vec<(PathBuf, fs::FileType)>> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        out.push((entry.path(), entry.file_type()?));
    }
    Ok(out)
}

fn collect_subagents(
    dir: &Path,
    session_dir: &Path,
    parent: &str,
    out: &mut Vec<SessionFile>,
) -> io::Result<()> {
    for (path, ty) in children(dir)? {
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
        for (path, ty) in children(&project)? {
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
