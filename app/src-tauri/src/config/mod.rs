//! The agent's configuration: the view's overview, the config write rule, hooks and their
//! test-runs, and the notices to open sessions. Each command builds its dependencies from the
//! app's state and calls one function of the parts below.

pub mod backups;
pub mod confirm;
pub mod consent;
pub mod deleted;
pub mod diff;
pub mod files;
pub mod hooks;
pub mod ids;
pub mod move_key;
pub mod notice;
pub mod notify_hooks;
pub mod off;
pub mod others;
pub mod overview;
pub mod plugin_items;
pub mod previews;
pub mod provenance;
pub mod rulings;
pub mod run;
pub mod samples;
pub mod types;
pub mod watch;
pub mod write;

use std::path::{Path, PathBuf};

use peroun_config::{ItemKind, Level};
use peroun_paths::Env;
use tauri::{AppHandle, Manager};

use self::types::{
    Backup, ConfigDeps, ConfigOverview, ConfigSaved, ConfigState, ConfigTarget, DeletedFile,
    HookInput, HookRun, KeyStore, NoKeys, OtherAgents, OtherText, PluginItems, Preview,
    ProfileKeys, SampleSession, SessionSample, SettingsEdit,
};
use crate::agent::AgentState;
use crate::agents::AgentsState;
use crate::agents::settings::{agents_infos, login_path, pathext};
use crate::editor::WriteEnds;
use crate::extensions::commands::ExtState;
use crate::viewer::access::{ViewerState, watch_page_loads};
use crate::{NOT_AVAILABLE, ProfileStore, known_folders};

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// The environment the agent starts with: the host's, built on first use.
pub(crate) fn agent_env(app: &AppHandle) -> Result<Env, String> {
    app.try_state::<AgentState>()
        .map(|agents| agents.host().agent_env().clone())
        .ok_or_else(|| NOT_AVAILABLE.to_string())
}

async fn blocking<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&AppHandle) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    watch_page_loads(&app);
    tauri::async_runtime::spawn_blocking(move || f(&app))
        .await
        .map_err(|_| NOT_AVAILABLE.to_string())?
}

/// Runs `f` with the dependencies of a config write, built from the app's state.
pub(crate) fn with_deps<T>(
    app: &AppHandle,
    f: impl FnOnce(&ConfigDeps<'_>) -> Result<T, String>,
) -> Result<T, String> {
    let state = app.try_state::<ConfigState>().ok_or(NOT_AVAILABLE)?;
    let viewer = app.try_state::<ViewerState>().ok_or(NOT_AVAILABLE)?;
    let env = agent_env(app)?;
    let known = known_folders(app);
    let live = app
        .try_state::<AgentState>()
        .map(|a| a.list())
        .unwrap_or_default();
    let consent = consent::NativeConsent(app.clone());
    let announce = |written: &types::Written| notice::announce(app, written);
    let store = app.try_state::<ProfileStore>();
    let profile_keys = store.as_deref().map(|profiles| ProfileKeys { profiles });
    let keys: &dyn KeyStore = match &profile_keys {
        Some(keys) => keys,
        None => &NoKeys,
    };
    let deps = ConfigDeps {
        env: &env,
        known: &known,
        state: &state,
        viewer: &viewer,
        consent: &consent,
        live: &live,
        announce: &announce,
        now_ms: now_ms(),
        keys,
    };
    f(&deps)
}

/// Makes sure the agent's order has been read for the levels it rules out; a path that is no
/// config path never waits for it.
pub(crate) fn ensure_rulings(app: &AppHandle, path: Option<&Path>) {
    let Some(state) = app.try_state::<ConfigState>() else {
        return;
    };
    let Ok(env) = agent_env(app) else {
        return;
    };
    let roots = peroun_config::locations::roots(&env, None);
    if let Some(path) = path
        && write::config_route(path, &roots, &known_folders(app)).is_none()
    {
        return;
    }
    let Ok(scratch) = cache_folder(app, "config-everywhere", true) else {
        return;
    };
    let provenance = |cwd: &Path| provenance::resolve(app, cwd);
    rulings::ensure_with(&state.rulings, &roots, &scratch, &provenance);
}

pub const TEXT_NOT_EMPTY: &str = "The folder that stands for everywhere is not empty";

// A folder of the app's own cache, made on first use.
fn cache_folder(app: &AppHandle, name: &str, empty: bool) -> Result<PathBuf, String> {
    let folder = app
        .path()
        .app_cache_dir()
        .map_err(|_| NOT_AVAILABLE.to_string())?
        .join(name);
    private_folder(&folder, empty)
}

/// `folder` made if missing, open to its owner alone on Unix, canonical; with `empty`, refused
/// when it holds anything.
pub fn private_folder(folder: &Path, empty: bool) -> Result<PathBuf, String> {
    std::fs::create_dir_all(folder).map_err(|_| NOT_AVAILABLE.to_string())?;
    let real = std::fs::canonicalize(folder).map_err(|_| NOT_AVAILABLE.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o700))
            .map_err(|_| NOT_AVAILABLE.to_string())?;
    }
    if empty {
        let mut entries = std::fs::read_dir(&real).map_err(|_| NOT_AVAILABLE.to_string())?;
        if entries.next().is_some() {
            return Err(TEXT_NOT_EMPTY.to_string());
        }
    }
    Ok(real)
}

/// Runs `f` with the dependencies of the overview, built from the app's state.
fn with_overview<T>(
    app: &AppHandle,
    f: impl FnOnce(&overview::OverviewDeps<'_>) -> Result<T, String>,
) -> Result<T, String> {
    let state = app.try_state::<ConfigState>().ok_or(NOT_AVAILABLE)?;
    let env = agent_env(app)?;
    let known = known_folders(app);
    let live = app
        .try_state::<AgentState>()
        .map(|a| a.list())
        .unwrap_or_default();
    let profiles: Vec<(String, String)> = app
        .try_state::<ProfileStore>()
        .and_then(|s| s.names().ok())
        .unwrap_or_default();
    let scratch = cache_folder(app, "config-everywhere", true)?;
    let provenance = |cwd: &Path| provenance::resolve(app, cwd);
    let deps = overview::OverviewDeps {
        env: &env,
        known: &known,
        ids: &state.ids,
        off: &state.off,
        live: &live,
        profiles: &profiles,
        scratch: &scratch,
        provenance: &provenance,
        rulings: Some(&state.rulings),
    };
    f(&deps)
}

#[tauri::command]
pub async fn config_overview(
    app: AppHandle,
    folder: Option<String>,
) -> Result<ConfigOverview, String> {
    blocking(app, move |app| {
        with_overview(app, |d| overview::overview_with(d, folder.as_deref()))
    })
    .await
}

// The stamp reads only the known folders and the files' metadata: no profiles, no keychain.
#[tauri::command]
pub async fn config_stamps(app: AppHandle, folder: Option<String>) -> Result<String, String> {
    blocking(app, move |app| {
        let state = app.try_state::<ConfigState>().ok_or(NOT_AVAILABLE)?;
        let env = agent_env(app)?;
        let known = known_folders(app);
        let never = |_: &Path| Err(NOT_AVAILABLE.to_string());
        let deps = overview::OverviewDeps {
            env: &env,
            known: &known,
            ids: &state.ids,
            off: &state.off,
            live: &[],
            profiles: &[],
            scratch: Path::new(""),
            provenance: &never,
            rulings: None,
        };
        overview::stamps_with(&deps, folder.as_deref())
    })
    .await
}

#[tauri::command]
pub async fn config_preview(
    app: AppHandle,
    target: ConfigTarget,
    edits: Vec<SettingsEdit>,
    base_hash: Option<String>,
) -> Result<Preview, String> {
    blocking(app, move |app| {
        ensure_rulings(app, None);
        with_deps(app, |d| {
            write::preview_with(d, &target, &edits, base_hash.as_deref())
        })
    })
    .await
}

#[tauri::command]
pub async fn config_save(app: AppHandle, preview_id: String) -> Result<ConfigSaved, String> {
    blocking(app, move |app| {
        ensure_rulings(app, None);
        with_deps(app, |d| write::save_with(d, &preview_id))
    })
    .await
}

#[tauri::command]
pub async fn config_open(app: AppHandle, item_id: String) -> Result<String, String> {
    blocking(app, move |app| {
        ensure_rulings(app, None);
        with_deps(app, |d| files::open_with(d, &item_id))
    })
    .await
}

#[tauri::command]
pub async fn config_check(
    app: AppHandle,
    id: String,
    text: String,
    line_ends: WriteEnds,
) -> Result<Preview, String> {
    blocking(app, move |app| {
        ensure_rulings(app, None);
        with_deps(app, |d| write::check_with(d, &id, &text, line_ends))
    })
    .await
}

#[tauri::command]
pub async fn config_new(
    app: AppHandle,
    level: Level,
    folder: Option<String>,
    kind: ItemKind,
    name: String,
) -> Result<Preview, String> {
    let target = ConfigTarget { level, folder };
    blocking(app, move |app| {
        ensure_rulings(app, None);
        with_deps(app, |d| files::new_with(d, &target, kind, &name))
    })
    .await
}

#[tauri::command]
pub async fn config_delete(app: AppHandle, item_id: String) -> Result<Preview, String> {
    blocking(app, move |app| {
        ensure_rulings(app, None);
        with_deps(app, |d| files::delete_with(d, &item_id))
    })
    .await
}

#[tauri::command]
pub async fn config_backups(app: AppHandle, item_id: String) -> Result<Vec<Backup>, String> {
    blocking(app, move |app| {
        with_deps(app, |d| files::backups_with(d, &item_id))
    })
    .await
}

#[tauri::command]
pub async fn config_restore(
    app: AppHandle,
    item_id: String,
    backup_id: String,
) -> Result<Preview, String> {
    blocking(app, move |app| {
        ensure_rulings(app, None);
        with_deps(app, |d| files::restore_with(d, &item_id, &backup_id))
    })
    .await
}

#[tauri::command]
pub async fn config_forget_backups(app: AppHandle, item_id: String) -> Result<(), String> {
    blocking(app, move |app| {
        with_deps(app, |d| files::forget_backups_with(d, &item_id))
    })
    .await
}

#[tauri::command]
pub async fn config_pick_folder(app: AppHandle) -> Result<Option<String>, String> {
    blocking(app, |app| Ok(files::pick_folder(app))).await
}

#[tauri::command]
pub async fn config_hook_edit(
    app: AppHandle,
    target: ConfigTarget,
    hook: HookInput,
    hook_id: Option<String>,
) -> Result<Preview, String> {
    blocking(app, move |app| {
        ensure_rulings(app, None);
        with_deps(app, |d| {
            hooks::hook_edit_with(d, &target, &hook, hook_id.as_deref())
        })
    })
    .await
}

#[tauri::command]
pub async fn config_hook_remove(app: AppHandle, hook_id: String) -> Result<Preview, String> {
    blocking(app, move |app| {
        ensure_rulings(app, None);
        with_deps(app, |d| hooks::hook_remove_with(d, &hook_id))
    })
    .await
}

#[tauri::command]
pub async fn config_hook_set_on(
    app: AppHandle,
    hook_id: String,
    on: bool,
) -> Result<Preview, String> {
    blocking(app, move |app| {
        ensure_rulings(app, None);
        with_deps(app, |d| hooks::hook_set_on_with(d, &hook_id, on))
    })
    .await
}

#[tauri::command]
pub async fn config_hook_sample(app: AppHandle, hook_id: String) -> Result<String, String> {
    blocking(app, move |app| {
        with_deps(app, |d| hooks::hook_sample(d, &hook_id))
    })
    .await
}

#[tauri::command]
pub async fn config_hook_run(
    app: AppHandle,
    hook_id: String,
    sample: String,
) -> Result<Option<HookRun>, String> {
    blocking(app, move |app| {
        let temp = cache_folder(app, "config-runs", false)?;
        with_deps(app, |d| run::hook_run_with(d, &temp, &hook_id, &sample))
    })
    .await
}

#[tauri::command]
pub async fn config_plugin_items(
    app: AppHandle,
    folder: Option<String>,
) -> Result<PluginItems, String> {
    blocking(app, move |app| {
        let state = app.try_state::<ConfigState>().ok_or(NOT_AVAILABLE)?;
        let ext = app.try_state::<ExtState>();
        let filter = folder
            .as_deref()
            .and_then(|f| std::fs::canonicalize(f).ok());
        let list = |cwd: &Path| match ext.as_deref() {
            Some(ext) => ext
                .plugin_list_now(cwd, filter.as_deref())
                .map_err(|e| e.message),
            None => Err(NOT_AVAILABLE.to_string()),
        };
        with_overview(app, |d| {
            plugin_items::plugin_items_with(d, &state.plugin_files, &list, folder.as_deref())
        })
    })
    .await
}

#[tauri::command]
pub async fn config_deleted(app: AppHandle) -> Result<Vec<DeletedFile>, String> {
    blocking(app, move |app| {
        ensure_rulings(app, None);
        with_deps(app, deleted::deleted_with)
    })
    .await
}

#[tauri::command]
pub async fn config_restore_deleted(
    app: AppHandle,
    deleted_id: String,
    backup_id: String,
) -> Result<Preview, String> {
    blocking(app, move |app| {
        ensure_rulings(app, None);
        with_deps(app, |d| {
            deleted::restore_deleted_with(d, &deleted_id, &backup_id)
        })
    })
    .await
}

#[tauri::command]
pub async fn config_sample_sessions(
    app: AppHandle,
    hook_id: String,
) -> Result<Vec<SampleSession>, String> {
    blocking(app, move |app| {
        with_deps(app, |d| samples::sample_sessions_with(d, &hook_id))
    })
    .await
}

#[tauri::command]
pub async fn config_hook_session_sample(
    app: AppHandle,
    hook_id: String,
    session_key: String,
) -> Result<SessionSample, String> {
    blocking(app, move |app| {
        let agent = app.try_state::<AgentState>().ok_or(NOT_AVAILABLE)?;
        let history = |key: &str| agent.history(key);
        with_deps(app, |d| {
            samples::session_sample_with(d, &history, &hook_id, &session_key)
        })
    })
    .await
}

#[tauri::command]
pub async fn config_move_key(
    app: AppHandle,
    item_id: String,
    name: String,
    profile_name: String,
) -> Result<Preview, String> {
    blocking(app, move |app| {
        ensure_rulings(app, None);
        with_deps(app, |d| {
            move_key::move_key_with(d, &item_id, &name, &profile_name)
        })
    })
    .await
}

#[tauri::command]
pub async fn config_other_agents(
    app: AppHandle,
    folder: Option<String>,
) -> Result<OtherAgents, String> {
    blocking(app, move |app| {
        let state = app.try_state::<ConfigState>().ok_or(NOT_AVAILABLE)?;
        let infos = app
            .try_state::<AgentsState>()
            .map(|a| agents_infos(&a, &login_path(false), pathext()))
            .unwrap_or_default();
        let installed = |id: &str| {
            infos
                .iter()
                .any(|i| i.id == id && (i.found.is_some() || i.chosen.is_some()))
        };
        with_overview(app, |d| {
            let system = peroun_config::others::system_root(d.env);
            let ids = &state.other_ids;
            others::other_agents_with(d, ids, &system, &installed, folder.as_deref())
        })
    })
    .await
}

#[tauri::command]
pub async fn config_other_text(app: AppHandle, item_id: String) -> Result<OtherText, String> {
    blocking(app, move |app| {
        let state = app.try_state::<ConfigState>().ok_or(NOT_AVAILABLE)?;
        others::other_text_with(&state.other_ids, &item_id)
    })
    .await
}
