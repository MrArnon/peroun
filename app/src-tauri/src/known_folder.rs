use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};

use crate::commands::{known_repos, temp_roots, usable_repos};
use crate::state::AppState;

pub const NOT_KNOWN: &str = "Not a folder Peroun knows";

/// The canonical folder behind `cwd` when it is, or lies inside, one of the `known` folders.
/// `..` and symlinks are resolved first, so neither can lead out of a known folder.
pub fn check_known(cwd: &str, known: &[PathBuf]) -> Result<PathBuf, String> {
    let refused = || NOT_KNOWN.to_string();
    if cwd.is_empty() {
        return Err(refused());
    }
    let real = std::fs::canonicalize(Path::new(cwd)).map_err(|_| refused())?;
    if !real.is_dir() {
        return Err(refused());
    }
    let inside = known
        .iter()
        .filter_map(|k| std::fs::canonicalize(k).ok())
        .any(|k| real.starts_with(&k));
    if inside { Ok(real) } else { Err(refused()) }
}

/// The known repositories plus the folder of every open agent session.
pub fn known_folders(app: &AppHandle) -> Vec<PathBuf> {
    let mut known: Vec<PathBuf> = app
        .try_state::<AppState>()
        .and_then(|s| known_repos(&s).ok())
        .map(|all| usable_repos(&all, &temp_roots()))
        .unwrap_or_default()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_path_or_a_file_is_not_a_known_folder() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("notes.txt");
        std::fs::write(&file, "x").unwrap();
        let known = vec![dir.path().to_path_buf()];
        assert_eq!(check_known("", &known).unwrap_err(), NOT_KNOWN);
        assert_eq!(
            check_known(&file.to_string_lossy(), &known).unwrap_err(),
            NOT_KNOWN
        );
        let inside = check_known(&dir.path().to_string_lossy(), &known).unwrap();
        assert_eq!(inside, std::fs::canonicalize(dir.path()).unwrap());
    }
}
