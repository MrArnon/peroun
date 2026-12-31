use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use peroun_cli::command::Scope;
use peroun_cli::run::RunError;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use super::consent::DialogConsent;
use super::core::{
    CliRunner, CoreConfig, ExtensionsCore, MarketplaceActionRequest, PluginActionRequest,
};
use super::errors::{ErrorCode, JobError};
use super::jobs::ExtEvent;
use super::mcp::{LoginOpened, McpAddRequest};
use super::settings::{HealthCommand, HealthSettings};
use crate::pty::{Emit, PtyEvent};
use crate::state::AppState;

type Make = Box<dyn Fn() -> ExtensionsCore + Send + Sync>;

/// Builds the core on first use, because reading the login shell can take a moment. A build that
/// panics leaves the cell empty, so the next call tries again.
pub struct ExtState {
    make: Make,
    built: OnceLock<ExtensionsCore>,
}

impl ExtState {
    pub fn new(make: impl Fn() -> ExtensionsCore + Send + Sync + 'static) -> ExtState {
        ExtState {
            make: Box::new(make),
            built: OnceLock::new(),
        }
    }

    fn get(&self) -> &ExtensionsCore {
        self.built.get_or_init(|| (self.make)())
    }

    /// The plugin listing for a config command, already on a blocking thread.
    pub(crate) fn plugin_list_now(
        &self,
        cwd: &std::path::Path,
        folder: Option<&std::path::Path>,
    ) -> Result<peroun_cli::PluginList, JobError> {
        self.get().plugin_list_now(cwd, folder)
    }

    /// Timed checks need a watched folder, which only a built core can have.
    pub fn tick(&self) {
        if let Some(core) = self.built.get() {
            core.tick();
        }
    }
}

const TICK: std::time::Duration = std::time::Duration::from_secs(60);

/// The one timer thread of the health schedule.
pub fn start_ticks(app: AppHandle) {
    let _ = std::thread::Builder::new()
        .name("peroun-ext-tick".into())
        .spawn(move || {
            loop {
                std::thread::sleep(TICK);
                if let Some(state) = app.try_state::<ExtState>() {
                    state.tick();
                }
            }
        });
}

const LOGIN_SHELL_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// The app's core: the agent CLI and environment as sessions get them (ADR 0009), native consent,
/// and the known repositories plus the folder of every live session.
pub fn build_core(app: AppHandle) -> ExtensionsCore {
    let current = peroun_paths::Env::current();
    let terminal = peroun_paths::launched_from_terminal(&current);
    let (env, shell_vars) = peroun_paths::with_login_shell(current, LOGIN_SHELL_TIMEOUT);
    let mut env_extra: Vec<(String, String)> = std::env::join_paths(&env.path)
        .map(|p| vec![("PATH".to_string(), p.to_string_lossy().into_owned())])
        .unwrap_or_default();
    if !terminal {
        env_extra.extend(shell_vars);
    }
    let (known_app, emit_app, pick_app, sessions_app) =
        (app.clone(), app.clone(), app.clone(), app.clone());
    // Local, like the keychain entries and the helper it points to: never a roaming profile.
    let settings_file = app
        .path()
        .app_local_data_dir()
        .map(|dir| dir.join(SETTINGS_FILE))
        .unwrap_or_default();
    let mcp_helper = stable_helper(&app).unwrap_or_default();
    let install_app = app.clone();
    ExtensionsCore::new(CoreConfig {
        program: peroun_paths::find_claude(&env),
        home: env.home,
        env_extra,
        runner: Arc::new(CliRunner),
        consent: Arc::new(DialogConsent::new(app)),
        known: Arc::new(move || known_folders(&known_app)),
        emit: Arc::new(move |event| {
            let _ = match event {
                ExtEvent::Job(job) => emit_app.emit("ext-job", job),
                ExtEvent::Changed(changed) => emit_app.emit("ext-changed", changed),
            };
        }),
        secrets: Arc::new(peroun_secrets::KeyringStore),
        mcp_helper,
        settings_file,
        pick_program: Arc::new(move || pick_program(&pick_app)),
        clock: Arc::new(now_ms),
        sessions: Arc::new(move || open_sessions(&sessions_app)),
    })
    .with_helper_install(Arc::new(move || stable_helper(&install_app)))
}

const SETTINGS_FILE: &str = "extensions.json";

/// The agent's configuration keeps the helper's path for good, so it gets a copy in the local
/// (on Windows, non-roaming) data folder rather than the bundled one, which can move. Refreshing
/// it on every start keeps servers added earlier on the current helper. A failure is tried
/// again by the next add that saves values.
fn stable_helper(app: &AppHandle) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|_| "Peroun could not find its own program")?;
    let source = exe
        .parent()
        .ok_or("Peroun could not find its own folder")?
        .join(format!(
            "{}{}",
            peroun_secrets::MCP_HELPER,
            std::env::consts::EXE_SUFFIX
        ));
    let data = app
        .path()
        .app_local_data_dir()
        .map_err(|_| "Peroun has no local data folder")?;
    peroun_secrets::install_helper(&source, &data).map_err(|e| e.to_string())
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// The system's file dialog, opened by the core so the webview never names the program.
fn pick_program(app: &AppHandle) -> Option<PathBuf> {
    use tauri_plugin_dialog::DialogExt;
    if super::consent::on_main_thread() {
        return None;
    }
    let mut dialog = app.dialog().file().set_title("Choose a health command");
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    dialog.blocking_pick_file()?.into_path().ok()
}

fn open_sessions(app: &AppHandle) -> Vec<(String, PathBuf)> {
    app.try_state::<crate::agent::AgentState>()
        .map(|agents| agents.list())
        .unwrap_or_default()
        .into_iter()
        .filter(|s| s.state != "closed")
        .map(|s| (s.key, PathBuf::from(s.cwd)))
        .collect()
}

fn known_folders(app: &AppHandle) -> Vec<PathBuf> {
    let mut known: Vec<PathBuf> = app
        .try_state::<AppState>()
        .and_then(|s| crate::commands::known_repos(&s).ok())
        .map(|all| crate::commands::usable_repos(&all, &crate::commands::temp_roots()))
        .unwrap_or_default()
        .into_iter()
        .map(PathBuf::from)
        .collect();
    if let Some(agents) = app.try_state::<crate::agent::AgentState>() {
        known.extend(agents.list().into_iter().map(|s| PathBuf::from(s.cwd)));
    }
    known
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DataPayload {
    id: String,
    data_base64: String,
}

#[derive(Clone, Serialize)]
struct ExitPayload {
    id: String,
    code: Option<i32>,
}

/// Sends a command terminal's output as the same events resumed terminals use.
pub fn pty_emit(app: AppHandle) -> Emit {
    Arc::new(move |event: PtyEvent| {
        let _ = match event {
            PtyEvent::Data { id, data_base64 } => {
                app.emit("pty-data", DataPayload { id, data_base64 })
            }
            PtyEvent::Exit { id, code } => app.emit("pty-exit", ExitPayload { id, code }),
        };
    })
}

fn starting() -> JobError {
    JobError::new(ErrorCode::Failed, "Peroun is still starting")
}

// Building the core and validating folders block, so they run off the async runtime's threads.
async fn with_core<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&AppHandle, &ExtensionsCore) -> Result<T, JobError> + Send + 'static,
) -> Result<T, JobError> {
    tauri::async_runtime::spawn_blocking(move || match app.try_state::<ExtState>() {
        Some(state) => f(&app, state.get()),
        None => Err(starting()),
    })
    .await
    .map_err(|_| starting())?
}

fn open_terminal(
    app: &AppHandle,
    (spec, title): (peroun_pty::PtySpec, String),
) -> Result<String, JobError> {
    let state = app.try_state::<AppState>().ok_or_else(starting)?;
    state
        .ptys()
        .open_command(spec, title, crate::pty::Runs::Agent)
        .map_err(|_| JobError::from(RunError::Spawn))
}

#[tauri::command]
pub async fn ext_folders(app: AppHandle) -> Result<Vec<String>, JobError> {
    with_core(app, |_, core| Ok(core.folders())).await
}

#[tauri::command]
pub async fn ext_plugins(
    app: AppHandle,
    folder: Option<String>,
    available: bool,
) -> Result<String, JobError> {
    with_core(app, move |_, core| {
        core.plugins(folder.as_deref(), available)
    })
    .await
}

#[tauri::command]
pub async fn ext_plugin_details(
    app: AppHandle,
    id: String,
    folder: Option<String>,
) -> Result<String, JobError> {
    with_core(app, move |_, core| {
        core.plugin_details(&id, folder.as_deref())
    })
    .await
}

#[tauri::command]
pub async fn ext_plugin_action(
    app: AppHandle,
    req: PluginActionRequest,
) -> Result<String, JobError> {
    with_core(app, move |_, core| core.plugin_action(req)).await
}

#[tauri::command]
pub async fn ext_marketplaces(app: AppHandle) -> Result<String, JobError> {
    with_core(app, |_, core| core.marketplaces()).await
}

#[tauri::command]
pub async fn ext_marketplace_action(
    app: AppHandle,
    req: MarketplaceActionRequest,
) -> Result<String, JobError> {
    with_core(app, move |_, core| core.marketplace_action(req)).await
}

#[tauri::command]
pub async fn ext_install_in_terminal(
    app: AppHandle,
    id: String,
    scope: Scope,
    folder: Option<String>,
    cols: u16,
    rows: u16,
) -> Result<String, JobError> {
    with_core(app, move |app, core| {
        let opened = core.install_terminal(&id, scope, folder.as_deref(), cols, rows)?;
        open_terminal(app, opened)
    })
    .await
}

#[tauri::command]
pub async fn ext_agent_terminal(
    app: AppHandle,
    folder: Option<String>,
    cols: u16,
    rows: u16,
) -> Result<String, JobError> {
    with_core(app, move |app, core| {
        open_terminal(
            app,
            core.agent_terminal_spec(folder.as_deref(), cols, rows)?,
        )
    })
    .await
}

#[tauri::command]
pub async fn ext_mcp_list(app: AppHandle, folder: Option<String>) -> Result<String, JobError> {
    with_core(app, move |_, core| core.mcp_list(folder.as_deref())).await
}

#[tauri::command]
pub async fn ext_mcp_get(
    app: AppHandle,
    name: String,
    folder: Option<String>,
) -> Result<String, JobError> {
    with_core(app, move |_, core| core.mcp_get(&name, folder.as_deref())).await
}

#[tauri::command]
pub async fn ext_mcp_add(app: AppHandle, req: McpAddRequest) -> Result<String, JobError> {
    with_core(app, move |_, core| core.mcp_add(req)).await
}

#[tauri::command]
pub async fn ext_mcp_remove(
    app: AppHandle,
    name: String,
    scope: Option<Scope>,
    folder: Option<String>,
    in_keychain: bool,
) -> Result<String, JobError> {
    with_core(app, move |_, core| {
        core.mcp_remove(&name, scope, folder.as_deref(), in_keychain)
    })
    .await
}

#[tauri::command]
pub async fn ext_mcp_login(
    app: AppHandle,
    name: String,
    folder: Option<String>,
    cols: u16,
    rows: u16,
    agent: Option<bool>,
) -> Result<LoginOpened, JobError> {
    with_core(app, move |app, core| {
        let open = |spec, title| open_terminal(app, (spec, title));
        let live = |pty_id: &str| {
            app.try_state::<AppState>().is_some_and(|state| {
                state
                    .ptys()
                    .list()
                    .into_iter()
                    .any(|info| info.id == pty_id && info.exited.is_none())
            })
        };
        let agent = agent.unwrap_or(false);
        core.open_login(&name, folder.as_deref(), cols, rows, agent, &open, &live)
    })
    .await
}

#[tauri::command]
pub async fn ext_health_settings(app: AppHandle) -> Result<HealthSettings, JobError> {
    with_core(app, |_, core| Ok(core.health_settings().redacted())).await
}

#[tauri::command]
pub async fn ext_health_set_interval(app: AppHandle, minutes: u32) -> Result<(), JobError> {
    with_core(app, move |_, core| core.health_set_interval(minutes)).await
}

#[tauri::command]
pub async fn ext_health_watch(
    app: AppHandle,
    on: bool,
    folder: Option<String>,
    seq: Option<u64>,
) -> Result<(), JobError> {
    with_core(app, move |_, core| {
        core.health_watch_seq(on, folder.as_deref(), seq)
    })
    .await
}

#[tauri::command]
pub async fn ext_health_pick(
    app: AppHandle,
    server: String,
) -> Result<Option<HealthCommand>, JobError> {
    with_core(app, move |_, core| {
        Ok(core.health_pick(&server)?.map(|c| c.redacted()))
    })
    .await
}

#[tauri::command]
pub async fn ext_health_set_args(
    app: AppHandle,
    server: String,
    args: Vec<String>,
) -> Result<(), JobError> {
    with_core(app, move |_, core| core.health_set_args(&server, args)).await
}

#[tauri::command]
pub async fn ext_health_remove(app: AppHandle, server: String) -> Result<(), JobError> {
    with_core(app, move |_, core| core.health_remove(&server)).await
}

#[tauri::command]
pub async fn ext_health_run(app: AppHandle, folder: Option<String>) -> Result<String, JobError> {
    with_core(app, move |_, core| core.health_run(folder.as_deref())).await
}

#[tauri::command]
pub async fn ext_sessions_in_folder(
    app: AppHandle,
    folder: String,
) -> Result<Vec<String>, JobError> {
    with_core(app, move |_, core| core.sessions_in_folder(&folder)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extensions::consent::ConsentRequest;
    use crate::extensions::core::Consent;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Refuse;

    impl Consent for Refuse {
        fn confirm(&self, _: &ConsentRequest) -> bool {
            false
        }
    }

    #[test]
    fn a_build_that_panics_is_tried_again() {
        let tries = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&tries);
        let state = ExtState::new(move || {
            if counted.fetch_add(1, Ordering::SeqCst) == 0 {
                panic!("first build fails");
            }
            ExtensionsCore::new(CoreConfig {
                program: None,
                home: std::env::temp_dir(),
                env_extra: Vec::new(),
                runner: Arc::new(CliRunner),
                consent: Arc::new(Refuse),
                known: Arc::new(Vec::new),
                emit: Arc::new(|_| {}),
                secrets: Arc::new(peroun_secrets::MemoryStore::new()),
                mcp_helper: PathBuf::new(),
                settings_file: PathBuf::new(),
                pick_program: Arc::new(|| None),
                clock: Arc::new(|| 0),
                sessions: Arc::new(Vec::new),
            })
        });
        let first = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            state.get();
        }));
        assert!(first.is_err());
        assert!(state.get().folders().is_empty());
        assert_eq!(tries.load(Ordering::SeqCst), 2);
    }
}
