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
    let (known_app, emit_app) = (app.clone(), app.clone());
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
    })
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
        .open_command(spec, title)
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
        let opened = core.install_terminal_spec(&id, scope, folder.as_deref(), cols, rows)?;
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
