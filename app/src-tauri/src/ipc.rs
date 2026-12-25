use peroun_index::{ListQuery, SearchHit, SessionRow, TranscriptItem};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::agent::{
    AgentStartRequest, AgentState, ForkAnswer, LiveSession, PromptInput, RewindAnswer,
};
use crate::attachments::{
    AttachError, AttachmentState, MAX_PER_MESSAGE, Taken, is_message_id, mention,
};
use crate::commands;
use crate::extensions::DialogConsent;
use crate::profiles::{Profile, ProfileStore, key_helper_path};
use crate::pty::{PtyEvent, PtyInfo};
use crate::state::{AppState, IndexStatus};

// SQLite, file and terminal work blocks, so it runs off the async runtime's worker threads.
async fn blocking<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&AppState) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || match app.try_state::<AppState>() {
        Some(state) => f(&state),
        None => Err("Peroun is still starting".to_string()),
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn list_sessions(app: AppHandle, q: ListQuery) -> Result<Vec<SessionRow>, String> {
    blocking(app, move |s| commands::list_sessions(s, q)).await
}

#[tauri::command]
pub async fn search_sessions(
    app: AppHandle,
    text: String,
    limit: u32,
) -> Result<Vec<SearchHit>, String> {
    blocking(app, move |s| commands::search_sessions(s, text, limit)).await
}

#[tauri::command]
pub async fn session_children(app: AppHandle, id: String) -> Result<Vec<SessionRow>, String> {
    blocking(app, move |s| commands::session_children(s, id)).await
}

#[tauri::command]
pub async fn index_status(app: AppHandle) -> Result<IndexStatus, String> {
    blocking(app, |s| Ok(commands::index_status(s))).await
}

#[tauri::command]
pub async fn get_transcript(app: AppHandle, id: String) -> Result<Vec<TranscriptItem>, String> {
    blocking(app, move |s| commands::get_transcript(s, id)).await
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

#[tauri::command]
pub async fn pty_open_resume(
    app: AppHandle,
    session_id: String,
    cols: u16,
    rows: u16,
) -> Result<String, String> {
    let events = app.clone();
    let emit = Arc::new(move |event: PtyEvent| {
        let _ = match event {
            PtyEvent::Data { id, data_base64 } => {
                events.emit("pty-data", DataPayload { id, data_base64 })
            }
            PtyEvent::Exit { id, code } => events.emit("pty-exit", ExitPayload { id, code }),
        };
    });
    blocking(app, move |s| {
        commands::pty_open_resume(s, session_id, cols, rows, emit)
    })
    .await
}

// Keystrokes stay on the calling task: separate blocking threads could reorder them.
#[tauri::command]
pub async fn pty_write(
    state: State<'_, AppState>,
    id: String,
    data_base64: String,
) -> Result<(), String> {
    commands::pty_write(&state, &id, &data_base64)
}

#[tauri::command]
pub async fn pty_resize(
    state: State<'_, AppState>,
    id: String,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    commands::pty_resize(&state, &id, cols, rows)
}

#[tauri::command]
pub async fn pty_list(app: AppHandle) -> Result<Vec<PtyInfo>, String> {
    blocking(app, |s| Ok(commands::pty_list(s))).await
}

#[tauri::command]
pub async fn pty_close(app: AppHandle, id: String) -> Result<(), String> {
    blocking(app, move |s| {
        commands::pty_close(s, &id);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn session_parent(app: AppHandle, id: String) -> Result<Option<String>, String> {
    blocking(app, move |s| commands::session_parent(s, id)).await
}

async fn agents<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&AgentState) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || match app.try_state::<AgentState>() {
        Some(state) => f(&state),
        None => Err("Peroun is still starting".to_string()),
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn agent_start(app: AppHandle, req: AgentStartRequest) -> Result<String, String> {
    let AgentStartRequest {
        start: req,
        init_git,
    } = req;
    commands::check_dir(&req.cwd)?;
    let settings = match req.profile_id.clone() {
        Some(id) => {
            profile_blocking(app.clone(), move |s| {
                s.settings_for_start(&id, &key_helper_path()?)
            })
            .await?
        }
        None => None,
    };
    agents(app, move |s| s.start(req, settings, init_git)).await
}

#[tauri::command]
pub async fn agent_prompt(
    app: AppHandle,
    key: String,
    text: String,
    uuid: Option<String>,
    attachments: Vec<String>,
) -> Result<(), String> {
    if uuid.as_deref().is_some_and(|id| !is_message_id(id)) {
        return Err(AttachError::InvalidId.into());
    }
    if attachments.len() > MAX_PER_MESSAGE {
        return Err(AttachError::TooMany.into());
    }
    if text.trim().is_empty() && attachments.is_empty() {
        return Err(AttachError::Empty.into());
    }
    let pending = app.clone();
    agents(app, move |s| {
        let host = s.host();
        let cwd = host
            .list()
            .into_iter()
            .find(|l| l.key == key)
            .map(|l| PathBuf::from(l.cwd))
            .ok_or_else(|| format!("unknown session {key}"))?;
        if uuid.as_deref().is_some_and(|id| host.is_used_id(&key, id)) {
            return Err(AttachError::UsedId.into());
        }
        let taken = if attachments.is_empty() {
            Vec::new()
        } else {
            let state = pending
                .try_state::<AttachmentState>()
                .ok_or(AttachError::Unknown)?;
            state.store.take(&key, &attachments)?
        };
        host.prompt_with(&key, prompt_input(&cwd, text, uuid, taken))
    })
    .await
}

fn prompt_input(cwd: &Path, text: String, uuid: Option<String>, taken: Vec<Taken>) -> PromptInput {
    let mut mentions = Vec::new();
    let mut images = Vec::new();
    for item in taken {
        match item {
            Taken::Image {
                name,
                media_type,
                data,
            } => images.push((name, media_type, data)),
            Taken::Path { kind, path } => mentions.push(mention(cwd, kind, &path)),
        }
    }
    let text = match (text.trim().is_empty(), mentions.is_empty()) {
        (_, true) => text,
        (true, false) => mentions.join("\n"),
        (false, false) => format!("{text}\n\n{}", mentions.join("\n")),
    };
    PromptInput { text, uuid, images }
}

// The consent dialog waits for the main thread, so these run on a blocking thread.
#[tauri::command]
pub async fn agent_rewind_files(
    app: AppHandle,
    key: String,
    uuid: String,
) -> Result<RewindAnswer, String> {
    let consent = DialogConsent::new(app.clone());
    agents(app, move |s| s.host().rewind_files(&key, &uuid, &consent)).await
}

#[tauri::command]
pub async fn agent_fork(
    app: AppHandle,
    key: String,
    uuid: String,
    rewind_files: bool,
) -> Result<ForkAnswer, String> {
    let profile_id = app
        .try_state::<AgentState>()
        .and_then(|s| s.list().into_iter().find(|l| l.key == key))
        .ok_or_else(|| format!("unknown session {key}"))?
        .profile_id;
    let settings = match profile_id {
        Some(id) => {
            profile_blocking(app.clone(), move |s| {
                s.settings_for_start(&id, &key_helper_path()?)
            })
            .await?
        }
        None => None,
    };
    let consent = DialogConsent::new(app.clone());
    agents(app, move |s| {
        s.fork(&key, &uuid, rewind_files, &consent, settings)
    })
    .await
}

#[tauri::command]
pub async fn agent_stop_task(app: AppHandle, key: String, task_id: String) -> Result<(), String> {
    agents(app, move |s| s.host().stop_task(&key, &task_id)).await
}

#[tauri::command]
pub async fn agent_background_tasks(
    app: AppHandle,
    key: String,
    tool_use_id: Option<String>,
) -> Result<bool, String> {
    agents(app, move |s| {
        s.host().background_tasks(&key, tool_use_id.as_deref())
    })
    .await
}

#[tauri::command]
pub async fn agent_interrupt(app: AppHandle, key: String) -> Result<(), String> {
    agents(app, move |s| s.host().interrupt(&key)).await
}

#[tauri::command]
pub async fn agent_set_mode(app: AppHandle, key: String, mode: String) -> Result<(), String> {
    if !crate::valid_permission_mode(&mode) {
        return Err(format!("permission mode not allowed: {mode}"));
    }
    agents(app, move |s| s.host().set_mode(&key, &mode)).await
}

#[tauri::command]
pub async fn agent_set_model(app: AppHandle, key: String, model: String) -> Result<(), String> {
    agents(app, move |s| s.host().set_model(&key, &model)).await
}

#[tauri::command]
pub async fn agent_set_effort(app: AppHandle, key: String, level: String) -> Result<(), String> {
    agents(app, move |s| s.host().set_effort(&key, &level)).await
}

#[tauri::command]
pub async fn agent_mcp_status(app: AppHandle, key: String) -> Result<serde_json::Value, String> {
    agents(app, move |s| s.host().mcp_status(&key)).await
}

#[tauri::command]
pub async fn agent_mcp_reconnect(app: AppHandle, key: String, name: String) -> Result<(), String> {
    agents(app, move |s| s.host().mcp_reconnect(&key, &name)).await
}

#[tauri::command]
pub async fn agent_mcp_toggle(
    app: AppHandle,
    key: String,
    name: String,
    enabled: bool,
) -> Result<(), String> {
    agents(app, move |s| s.host().mcp_toggle(&key, &name, enabled)).await
}

#[tauri::command]
pub async fn agent_reload_plugins(
    app: AppHandle,
    key: String,
    force: bool,
) -> Result<serde_json::Value, String> {
    agents(app, move |s| s.host().reload_plugins(&key, force)).await
}

#[tauri::command]
pub async fn agent_respond(
    app: AppHandle,
    key: String,
    request_id: String,
    response: serde_json::Value,
) -> Result<(), String> {
    agents(app, move |s| s.host().respond(&key, &request_id, response)).await
}

#[tauri::command]
pub async fn agent_close(app: AppHandle, key: String) -> Result<(), String> {
    if let Some(state) = app.try_state::<AttachmentState>() {
        state.store.drop_session(&key);
    }
    agents(app, move |s| s.host().close(&key)).await
}

#[tauri::command]
pub async fn agent_list(app: AppHandle) -> Result<Vec<LiveSession>, String> {
    agents(app, |s| Ok(s.list())).await
}

#[tauri::command]
pub async fn agent_history(app: AppHandle, key: String) -> Result<Vec<serde_json::Value>, String> {
    agents(app, move |s| s.history(&key)).await
}

#[tauri::command]
pub async fn known_repos(app: AppHandle) -> Result<Vec<String>, String> {
    blocking(app, |s| {
        let all = commands::known_repos(s)?;
        Ok(commands::usable_repos(&all, &commands::temp_roots()))
    })
    .await
}

#[tauri::command]
pub async fn profiles_list(app: AppHandle) -> Result<Vec<Profile>, String> {
    profile_blocking(app, |s| s.list()).await
}

#[tauri::command]
pub async fn profile_save(
    app: AppHandle,
    profile: Profile,
    secret: Option<String>,
) -> Result<(), String> {
    profile_blocking(app, move |s| s.save(profile, secret)).await
}

#[tauri::command]
pub async fn profile_delete(app: AppHandle, id: String) -> Result<(), String> {
    profile_blocking(app, move |s| s.delete(&id)).await
}

// Keychain access can block on an OS prompt, so it runs off the async runtime's worker threads.
async fn profile_blocking<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&ProfileStore) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || match app.try_state::<ProfileStore>() {
        Some(store) => f(&store),
        None => Err("Peroun is still starting".to_string()),
    })
    .await
    .map_err(|e| e.to_string())?
}

fn worktree_rules(app: &AppHandle) -> Result<Vec<peroun_git::WorktreeRule>, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    crate::settings::load_worktree_rules(&dir)
}

#[tauri::command]
pub async fn worktree_rule(
    app: AppHandle,
    repo: String,
) -> Result<Option<commands::RuleInfo>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        commands::worktree_rule(&repo, &worktree_rules(&app)?)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn worktree_create(
    app: AppHandle,
    repo: String,
    description: String,
    ticket: Option<String>,
) -> Result<commands::WorktreeInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        commands::worktree_create(
            &repo,
            &description,
            ticket.as_deref(),
            &worktree_rules(&app)?,
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn usable_folders(app: AppHandle, paths: Vec<String>) -> Result<Vec<String>, String> {
    blocking(app, move |_| {
        Ok(commands::usable_repos(&paths, &commands::temp_roots()))
    })
    .await
}

async fn links<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&AppHandle, &crate::ResolvedPaths) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || match app.try_state::<crate::ResolvedPaths>() {
        Some(paths) => f(&app, &paths),
        None => Err("Peroun is still starting".to_string()),
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn resolve_path(
    app: AppHandle,
    cwd: String,
    path: String,
) -> Result<Option<String>, String> {
    links(app, move |app, paths| {
        let sessions = app
            .try_state::<AgentState>()
            .map(|s| s.list())
            .unwrap_or_default();
        commands::resolve_path(paths, sessions.iter().map(|s| s.cwd.as_str()), &cwd, &path)
    })
    .await
}

#[tauri::command]
pub async fn open_path(app: AppHandle, path: String) -> Result<(), String> {
    links(app, move |_, paths| commands::open_path(paths, &path)).await
}

#[tauri::command]
pub async fn reveal_path(app: AppHandle, path: String) -> Result<(), String> {
    links(app, move |_, paths| commands::reveal_path(paths, &path)).await
}
