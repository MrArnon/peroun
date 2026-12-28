//! SQL on a table through the owner's installed query tool, locked before the query runs.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use super::NOT_AVAILABLE;
use super::limits::{QUERY_BAD_PATH, QUERY_TIMEOUT};
use super::tables::{TableInfo, TableSource, TableState};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryTool {
    pub found: bool,
    pub path: Option<String>,
    pub version: Option<String>,
    pub usable: bool,
    pub line: Option<String>,
    pub chosen: bool,
    pub spreadsheet: bool,
}

impl QueryTool {
    fn not_found() -> QueryTool {
        QueryTool {
            found: false,
            path: None,
            version: None,
            usable: false,
            line: None,
            chosen: false,
            spreadsheet: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum QueryOutcome {
    /// A result table, read by `table_rows`.
    Result {
        table: TableInfo,
        cut: bool,
    },
    Error {
        text: String,
    },
    Stopped,
    Refused {
        line: String,
    },
}

#[derive(Debug, Default)]
struct Found {
    chosen: Option<PathBuf>,
}

/// The tool found or chosen, its version and whether it reads spreadsheets.
#[derive(Debug, Default)]
pub struct QueryToolState {
    found: Mutex<Found>,
}

impl QueryToolState {
    /// The state with the owner's saved pick.
    pub fn with_chosen(chosen: Option<PathBuf>) -> QueryToolState {
        QueryToolState {
            found: Mutex::new(Found { chosen }),
        }
    }

    pub fn chosen(&self) -> Option<PathBuf> {
        self.found
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .chosen
            .clone()
    }
}

pub struct QueryDeps<'a> {
    pub tables: &'a TableState,
    pub tool: &'a QueryToolState,
    pub env: &'a [(String, String)],
    pub scratch: &'a Path,
    pub timeout: Duration,
}

pub fn tool_with(
    _state: &QueryToolState,
    _login_path: &OsStr,
    _chosen: Option<&Path>,
    _home: &Path,
) -> QueryTool {
    QueryTool::not_found()
}

/// Stores the canonical pick.
pub fn pick_with(
    _state: &QueryToolState,
    _config_dir: &Path,
    _login_path: &OsStr,
    _home: &Path,
    _pick: &dyn Fn() -> Option<PathBuf>,
) -> QueryTool {
    QueryTool::not_found()
}

/// Clears the pick.
pub fn reset_with(
    _state: &QueryToolState,
    _config_dir: &Path,
    _login_path: &OsStr,
    _home: &Path,
) -> QueryTool {
    QueryTool::not_found()
}

/// `value` in single quotes, each quote doubled.
pub fn quote(value: &str) -> Result<String, &'static str> {
    if value.chars().any(char::is_control) {
        return Err(QUERY_BAD_PATH);
    }
    Ok(format!("'{}'", value.replace('\'', "''")))
}

pub fn query_with(
    _deps: &QueryDeps<'_>,
    _table_id: &str,
    _sql: &str,
) -> Result<QueryOutcome, String> {
    Err(NOT_AVAILABLE.to_string())
}

pub fn stop_with(_deps: &QueryDeps<'_>, _table_id: &str) {}

/// The lines run before the owner's query: the tool's locks, then the table's load.
pub fn prelude(
    _source: &TableSource,
    _scratch: &Path,
    _spreadsheet: bool,
) -> Result<String, &'static str> {
    Err(NOT_AVAILABLE)
}

fn home() -> PathBuf {
    peroun_paths::Env::current().home
}

fn config_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_config_dir().map_err(|e| e.to_string())
}

/// The system's file dialog, opened by the core so the webview never names the program.
fn pick_dialog(app: &AppHandle) -> Option<PathBuf> {
    use tauri_plugin_dialog::DialogExt;
    let mut dialog = app.dialog().file().set_title("Choose a query tool");
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    dialog.blocking_pick_file()?.into_path().ok()
}

async fn blocking<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&AppHandle, &QueryToolState) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || match app.try_state::<QueryToolState>() {
        Some(state) => f(&app, &state),
        None => Err("Peroun is still starting".to_string()),
    })
    .await
    .map_err(|e| e.to_string())?
}

fn with_deps<T>(
    app: &AppHandle,
    tool: &QueryToolState,
    f: impl FnOnce(&QueryDeps<'_>) -> T,
) -> Result<T, String> {
    let tables = app.try_state::<TableState>().ok_or(NOT_AVAILABLE)?;
    let scratch = std::env::temp_dir();
    let deps = QueryDeps {
        tables: &tables,
        tool,
        env: &[],
        scratch: &scratch,
        timeout: QUERY_TIMEOUT,
    };
    Ok(f(&deps))
}

#[tauri::command]
pub async fn table_query(
    app: AppHandle,
    table_id: String,
    sql: String,
) -> Result<QueryOutcome, String> {
    blocking(app, move |app, tool| {
        with_deps(app, tool, |deps| query_with(deps, &table_id, &sql))?
    })
    .await
}

#[tauri::command]
pub async fn table_query_stop(app: AppHandle, table_id: String) -> Result<(), String> {
    blocking(app, move |app, tool| {
        with_deps(app, tool, |deps| stop_with(deps, &table_id))
    })
    .await
}

#[tauri::command]
pub async fn query_tool(app: AppHandle) -> Result<QueryTool, String> {
    blocking(app, |_, state| {
        let login = crate::agents::settings::login_path(false);
        Ok(tool_with(state, &login, state.chosen().as_deref(), &home()))
    })
    .await
}

#[tauri::command]
pub async fn query_tool_pick(app: AppHandle) -> Result<QueryTool, String> {
    blocking(app, |app, state| {
        let login = crate::agents::settings::login_path(false);
        let pick = || pick_dialog(app);
        Ok(pick_with(state, &config_dir(app)?, &login, &home(), &pick))
    })
    .await
}

#[tauri::command]
pub async fn query_tool_reset(app: AppHandle) -> Result<QueryTool, String> {
    blocking(app, |app, state| {
        let login = crate::agents::settings::login_path(false);
        Ok(reset_with(state, &config_dir(app)?, &login, &home()))
    })
    .await
}
