//! The state of each folder the session list groups by: known, temporary, gone or elsewhere.

use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::AppState;
use crate::commands::{known_repos, usable_repos};

pub const SESSION_FOLDERS_MAX: usize = 2_000;
const INDEX_PAGE: u32 = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FolderState {
    Known,
    Temporary,
    Gone,
    Elsewhere,
}

/// The state from the path alone: `Elsewhere` until a local folder is checked for existence.
pub fn folder_state(cwd: &str, known: &[PathBuf], temp_roots: &[PathBuf]) -> FolderState {
    if is_remote(cwd) || !Path::new(cwd).is_absolute() {
        return FolderState::Elsewhere;
    }
    let here = parts(Path::new(cwd));
    let inside = |roots: &[PathBuf]| roots.iter().any(|r| here.starts_with(&parts(r)));
    if inside(known) {
        FolderState::Known
    } else if inside(temp_roots) {
        FolderState::Temporary
    } else {
        FolderState::Elsewhere
    }
}

pub fn session_folders_state_with(
    cwds: impl IntoIterator<Item = String>,
    known: &[PathBuf],
    temp_roots: &[PathBuf],
    exists: &dyn Fn(&Path) -> bool,
) -> HashMap<String, FolderState> {
    let mut out = HashMap::new();
    for cwd in cwds {
        if out.contains_key(&cwd) {
            continue;
        }
        let state = if out.len() >= SESSION_FOLDERS_MAX {
            FolderState::Elsewhere
        } else {
            match folder_state(&cwd, known, temp_roots) {
                FolderState::Elsewhere if is_local(&cwd) && !exists(Path::new(&cwd)) => {
                    FolderState::Gone
                }
                state => state,
            }
        };
        out.insert(cwd, state);
    }
    out
}

// UNC and device paths, and automounted network folders, are answered without touching them.
fn is_remote(cwd: &str) -> bool {
    if let Some(rest) = cwd.strip_prefix(r"\\?\") {
        return rest
            .get(..4)
            .is_some_and(|p| p.eq_ignore_ascii_case(r"UNC\"));
    }
    cwd.starts_with("//")
        || cwd.starts_with(r"\\")
        || cwd.starts_with(r"\/")
        || cwd.starts_with(r"/\")
        || cwd == "/net"
        || cwd.starts_with("/net/")
}

// A mounted volume may be a network share that stalls when touched, and its path cannot tell.
fn is_local(cwd: &str) -> bool {
    let mounted = cfg!(target_os = "macos") && cwd.starts_with("/Volumes/");
    !is_remote(cwd) && !mounted && Path::new(cwd).is_absolute()
}

// Lexical components: `.` dropped, `..` applied, compared without case on Windows.
fn parts(path: &Path) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut base = 0;
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if out.len() > base {
                    out.pop();
                }
            }
            Component::Prefix(p) => {
                out.push(fold(&plain_prefix(p.as_os_str())));
                base += 1;
            }
            Component::RootDir => {
                out.push(String::from("/"));
                base += 1;
            }
            Component::Normal(n) => out.push(fold(&n.to_string_lossy())),
        }
    }
    out
}

// `\\?\C:` and `C:` name the same drive.
fn plain_prefix(prefix: &std::ffi::OsStr) -> String {
    let text = prefix.to_string_lossy();
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_string()
}

fn fold(text: &str) -> String {
    if cfg!(windows) {
        text.to_lowercase()
    } else {
        text.to_string()
    }
}

fn temp_roots() -> Vec<PathBuf> {
    let mut roots = vec![std::env::temp_dir()];
    if cfg!(windows) {
        roots.extend(std::env::var_os("TEMP").map(PathBuf::from));
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            roots.push(PathBuf::from(local).join("Temp"));
        }
    } else {
        let system = [
            "/tmp",
            "/private/tmp",
            "/var/tmp",
            "/var/folders",
            "/private/var/folders",
        ];
        roots.extend(system.map(PathBuf::from));
    }
    roots
}

// Every distinct folder a listed session started in, newest first, read a page at a time and
// no further than one past the cap: the folders after it are answered as not known.
fn session_cwds(state: &AppState) -> Result<Vec<String>, String> {
    distinct_cwds(|offset| {
        let query = peroun_index::ListQuery {
            repo: None,
            limit: INDEX_PAGE,
            offset,
            agent: None,
        };
        let rows = state.with_store(|st| st.list(&query))?;
        Ok(rows.into_iter().map(|r| r.project_cwd.or(r.cwd)).collect())
    })
}

fn distinct_cwds(
    mut page: impl FnMut(u32) -> Result<Vec<Option<String>>, String>,
) -> Result<Vec<String>, String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut offset = 0;
    loop {
        let rows = page(offset)?;
        let full = rows.len() == INDEX_PAGE as usize;
        for cwd in rows.into_iter().flatten() {
            if !cwd.is_empty() && seen.insert(cwd.clone()) {
                out.push(cwd);
            }
        }
        if !full || out.len() > SESSION_FOLDERS_MAX {
            return Ok(out);
        }
        offset += INDEX_PAGE;
    }
}

// Only local project folders are resolved on disk, at most the cap of them; remote and mounted
// ones never are.
fn known_candidates(repos: Vec<String>) -> Vec<String> {
    repos
        .into_iter()
        .filter(|r| is_local(r))
        .take(SESSION_FOLDERS_MAX)
        .collect()
}

fn known(app: &AppHandle, temp: &[PathBuf]) -> Vec<PathBuf> {
    let repos = app
        .try_state::<AppState>()
        .and_then(|s| known_repos(&s).ok())
        .unwrap_or_default();
    let mut known: Vec<PathBuf> = usable_repos(&known_candidates(repos), temp)
        .into_iter()
        .map(PathBuf::from)
        .collect();
    if let Some(agents) = app.try_state::<crate::agent::AgentState>() {
        known.extend(
            agents
                .list()
                .into_iter()
                .filter(|s| s.state != "closed")
                .map(|s| PathBuf::from(s.cwd)),
        );
    }
    known
}

#[tauri::command]
pub async fn session_folders_state(app: AppHandle) -> Result<HashMap<String, FolderState>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let cwds = session_cwds(&app.state::<AppState>())?;
        let temp = temp_roots();
        let known = known(&app, &temp);
        Ok(session_folders_state_with(cwds, &known, &temp, &|p| {
            p.exists()
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_index_is_read_no_further_than_the_cap() {
        let rows: Vec<Option<String>> = (0..10_000)
            .map(|i| (i % 7 != 0).then(|| format!("/fake/folder-{}", i / 2)))
            .collect();
        let mut asked = Vec::new();
        let got = distinct_cwds(|offset| {
            asked.push(offset);
            let at = (offset as usize).min(rows.len());
            Ok(rows[at..(at + INDEX_PAGE as usize).min(rows.len())].to_vec())
        })
        .unwrap();
        assert_eq!(got.len(), 2_500);
        assert_eq!(got[0], "/fake/folder-0");
        assert_eq!(asked, [0, 1_000, 2_000, 3_000, 4_000]);
        let few = distinct_cwds(|_| Ok(vec![Some("/fake/a".into()), None, Some(String::new())]));
        assert_eq!(few.unwrap(), ["/fake/a"]);
    }

    #[test]
    fn only_local_project_folders_are_resolved() {
        let mut repos: Vec<String> = [
            r"\\fake-server\share\work",
            r"\\?\UNC\fake-server\share",
            "//fake-server/share",
            "/net/fake-host/work",
            "relative/work",
        ]
        .map(String::from)
        .to_vec();
        repos.extend((0..SESSION_FOLDERS_MAX + 5).map(local_fake));
        let got = known_candidates(repos);
        assert_eq!(got.len(), SESSION_FOLDERS_MAX);
        assert_eq!(got[0], local_fake(0));
        assert!(got.iter().all(|r| is_local(r)));
        #[cfg(target_os = "macos")]
        assert!(known_candidates(vec!["/Volumes/fake-share/work".into()]).is_empty());
    }

    fn local_fake(i: usize) -> String {
        if cfg!(windows) {
            format!(r"C:\fake\repo-{i}")
        } else {
            format!("/fake/repo-{i}")
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn mounted_volumes_are_never_touched() {
        let known = [PathBuf::from("/Volumes/fake-disk/known")];
        let cwds = ["/Volumes/fake-share/gone", "/Volumes/fake-disk/known/web"].map(String::from);
        let got = session_folders_state_with(cwds, &known, &[], &|p| {
            panic!("{} was touched", p.display())
        });
        assert_eq!(got["/Volumes/fake-share/gone"], FolderState::Elsewhere);
        assert_eq!(got["/Volumes/fake-disk/known/web"], FolderState::Known);
    }
}
