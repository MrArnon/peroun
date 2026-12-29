//! The state of each folder the session list groups by: known, temporary, gone or elsewhere.

use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::AppState;
use crate::commands::usable_repos;

pub const SESSION_FOLDERS_MAX: usize = 2_000;
const INDEX_READ_MAX: u32 = 1_000_000;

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

fn is_local(cwd: &str) -> bool {
    !is_remote(cwd) && Path::new(cwd).is_absolute()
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

// Every distinct folder a listed session started in, newest first.
fn session_cwds(state: &AppState) -> Result<Vec<String>, String> {
    let query = peroun_index::ListQuery {
        repo: None,
        limit: INDEX_READ_MAX,
        offset: 0,
        agent: None,
    };
    let rows = state.with_store(|st| st.list(&query))?;
    let mut seen = HashSet::new();
    Ok(rows
        .into_iter()
        .filter_map(|r| r.project_cwd.or(r.cwd))
        .filter(|c| !c.is_empty() && seen.insert(c.clone()))
        .collect())
}

// The known folders as `known_folders` finds them, leaving remote ones untouched.
fn known(app: &AppHandle, cwds: &[String], temp: &[PathBuf]) -> Vec<PathBuf> {
    let local: Vec<String> = cwds.iter().filter(|c| is_local(c)).cloned().collect();
    let mut known: Vec<PathBuf> = usable_repos(&local, temp)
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
        let known = known(&app, &cwds, &temp);
        Ok(session_folders_state_with(cwds, &known, &temp, &|p| {
            p.exists()
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}
