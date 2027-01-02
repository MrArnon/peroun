//! Another agent's account in a folder of its own: its environment, status, sign-in tab,
//! sign-out and delete.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use peroun_agents::table::{AccountSpec, AgentRow, StatusProbe, windows_extensions};
use peroun_edit::files::Trash;
use tauri::AppHandle;

use super::account::{AccountState, AccountStatus};
use super::signin::{SignedOut, TerminalOpened};
use crate::editor::consent::EditConsent;
use crate::{ProfileStore, PtySpec};

/// What a connection's runs set and remove over the owner's environment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConnectionEnv {
    pub set: Vec<(String, String)>,
    pub unset: Vec<String>,
    pub unset_prefixes: Vec<String>,
}

pub struct AgentAccountDeps<'a> {
    pub program: &'a Path,
    pub folder: &'a Path,
    pub spec: &'a AccountSpec,
    pub owner_env: &'a [(String, String)],
    pub consent: &'a dyn EditConsent,
    pub trash: &'a dyn Trash,
    /// Whether the program's resolved path is consented, so a status may run it unasked.
    pub consented: bool,
}

pub fn connection_env(
    _folder: &Path,
    _spec: &AccountSpec,
    _owner_env: &[(String, String)],
) -> ConnectionEnv {
    ConnectionEnv::default()
}

/// The environment of a `Command` run for the connection.
pub fn command_env(_env: &ConnectionEnv, _owner_env: &[(String, String)]) -> Vec<(String, String)> {
    Vec::new()
}

/// What the sign-in tab sets over Peroun's own environment.
pub fn tab_env(_env: &ConnectionEnv) -> Vec<(String, String)> {
    Vec::new()
}

pub fn write_fixed_config(_folder: &Path, _spec: &AccountSpec) -> Result<(), String> {
    Err(crate::NOT_AVAILABLE.to_string())
}

pub fn read_answer(_spec: &StatusProbe, _code: i32, _out: &str) -> AccountState {
    AccountState::Unknown
}

/// A spec's companion: beside the row's found program first, then on `path`.
pub fn companion(
    _row: &AgentRow,
    program: &str,
    found: Option<&Path>,
    path: &OsStr,
) -> Option<PathBuf> {
    let extensions = if cfg!(windows) {
        windows_extensions(None)
    } else {
        vec![String::new()]
    };
    // Looked up in the folder itself: a search path would fail on a folder holding its separator.
    let beside = found
        .and_then(Path::parent)
        .filter(|dir| dir.is_absolute())
        .and_then(|dir| {
            extensions
                .iter()
                .map(|ext| dir.join(format!("{program}{ext}")))
                .find(|candidate| runnable(candidate))
        });
    beside.or_else(|| peroun_paths::find_program_as(&[program], path, &extensions))
}

#[cfg(unix)]
fn runnable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn runnable(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file())
}

pub fn status_with(_deps: &AgentAccountDeps<'_>) -> AccountStatus {
    AccountStatus {
        state: AccountState::Unknown,
        kind: None,
        routed: None,
    }
}

pub fn sign_in_tab_spec(_deps: &AgentAccountDeps<'_>) -> PtySpec {
    PtySpec {
        program: PathBuf::new(),
        args: Vec::new(),
        cwd: PathBuf::new(),
        env: Vec::new(),
        cols: 80,
        rows: 24,
    }
}

pub fn sign_out_with(
    _deps: &AgentAccountDeps<'_>,
    _name: &str,
    _live: &dyn Fn(&str) -> bool,
) -> SignedOut {
    SignedOut {
        supported: false,
        done: false,
    }
}

pub fn delete_with(
    _store: &ProfileStore,
    _id: &str,
    _deps: Option<&AgentAccountDeps<'_>>,
    _consent: &dyn EditConsent,
    _live: &dyn Fn(&str) -> bool,
) -> Result<bool, String> {
    Err(crate::NOT_AVAILABLE.to_string())
}

/// `account_auth_status` for a connection of `agent`.
pub(crate) async fn auth_status(
    app: AppHandle,
    connection: String,
    agent: String,
    during: Option<bool>,
    check: Option<bool>,
) -> Result<AccountStatus, String> {
    let _ = (app, connection, agent, during, check);
    Ok(AccountStatus {
        state: AccountState::Unknown,
        kind: None,
        routed: None,
    })
}

/// `account_sign_in_terminal` for a connection of `agent`.
pub(crate) async fn sign_in_terminal(
    app: AppHandle,
    connection: String,
    agent: String,
) -> Result<TerminalOpened, String> {
    let _ = (app, connection, agent);
    Err(crate::NOT_AVAILABLE.to_string())
}

/// `account_sign_out` for a connection of `agent`.
pub(crate) async fn sign_out(
    app: AppHandle,
    connection: String,
    agent: String,
) -> Result<SignedOut, String> {
    let _ = (app, connection, agent);
    Ok(SignedOut {
        supported: false,
        done: false,
    })
}

/// `delete_account` for a connection of `agent`.
pub(crate) async fn delete(app: AppHandle, id: String, agent: String) -> Result<bool, String> {
    let _ = (app, id, agent);
    Err(crate::NOT_AVAILABLE.to_string())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn the_companion_is_found_beside_a_folder_holding_the_path_separator() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("fake:bin");
        std::fs::create_dir_all(&dir).unwrap();
        let write = |name: &str| {
            let file = dir.join(name);
            std::fs::write(&file, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
            file
        };
        let row_program = write("fake-row");
        let near = write("fake-companion");
        let row = peroun_agents::table::row("codex-acp").unwrap();
        let got = companion(row, "fake-companion", Some(&row_program), OsStr::new(""));
        assert_eq!(got, Some(near));
    }
}
