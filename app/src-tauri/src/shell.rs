use std::path::{Path, PathBuf};

use peroun_paths::{Env, user_shell};
use peroun_pty::PtySpec;
use tauri::{AppHandle, Manager};

use crate::known_folder::{check_known, known_folders};
use crate::state::AppState;

/// The user's shell in `cwd`, which must be a known folder, or in the home folder for none.
/// The spec adds no variables: the PTY hub already sets the terminal ones and drops the markers.
pub fn shell_spec(
    env: &Env,
    cwd: Option<&str>,
    known: &[PathBuf],
    cols: u16,
    rows: u16,
) -> Result<(PtySpec, String), String> {
    let folder = match cwd {
        Some(cwd) => check_known(cwd, known)?,
        None if env.has_home() => env.home.clone(),
        None => return Err("No home folder".to_string()),
    };
    let name = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| folder.display().to_string());
    let shell = user_shell(env, Path::is_file, is_executable);
    let spec = PtySpec {
        program: shell.program,
        args: shell.args,
        cwd: folder,
        env: Vec::new(),
        cols,
        rows,
    };
    Ok((spec, format!("Terminal — {name}")))
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

#[tauri::command]
pub async fn pty_open_shell(
    app: AppHandle,
    cwd: Option<String>,
    cols: u16,
    rows: u16,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (spec, title) = shell_spec(
            &Env::current(),
            cwd.as_deref(),
            &known_folders(&app),
            cols,
            rows,
        )?;
        let state = app
            .try_state::<AppState>()
            .ok_or_else(|| "Peroun is still starting".to_string())?;
        state
            .ptys()
            .open_command(spec, title, crate::pty::Runs::Shell)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_folder_and_no_home_is_refused() {
        let mut env = Env::current();
        env.home = PathBuf::new();
        assert_eq!(
            shell_spec(&env, None, &[], 80, 24).unwrap_err(),
            "No home folder"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_without_a_name_is_titled_by_its_path() {
        let root = PathBuf::from("/");
        let (spec, title) = shell_spec(&Env::current(), Some("/"), &[root], 80, 24).unwrap();
        assert_eq!(title, "Terminal — /");
        assert_eq!(spec.cwd, PathBuf::from("/"));
    }
}
