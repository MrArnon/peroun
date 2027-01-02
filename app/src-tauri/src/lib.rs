pub mod activity;
pub mod agent;
pub mod agents;
pub mod attachments;
mod changes;
mod commands;
pub mod config;
pub mod editor;
mod extensions;
pub mod files;
mod guard;
pub mod interrupted;
mod ipc;
pub mod known_folder;
mod links;
mod menu;
pub mod node_check;
mod notify;
mod notify_channel;
pub mod open_with;
pub mod outside;
pub mod power;
mod profiles;
mod pty;
pub mod session_folders;
mod settings;
pub mod shell;
mod state;
pub mod viewer;

use peroun_edit as _;
use peroun_lsp as _;
use tauri::{Emitter, Manager, WebviewWindowBuilder};

pub use agent::valid_mcp_name;
pub use agent::{
    AGENT_NOT_FOUND, AgentHost, AgentStartRequest, ForkAnswer, GitInitGuard, LiveSession,
    PERMISSION_MODES, PromptInput, RewindAnswer, SHOWN_FILES, SidecarSpec, StartRequest,
    agent_not_found_in, drop_disallowed_mode_updates, fork_mode, git_init_notice,
    git_init_notice_with, rewind_body, valid_permission_mode,
};
pub use attachments::{
    AttachError, Attachment, AttachmentKind, AttachmentState, AttachmentStore, DROP_TTL, DropLog,
    Held, ImageInfo, MAX_HELD_IMAGE_BYTES, MAX_IMAGE_BYTES, MAX_IMAGE_SIDE,
    MAX_MESSAGE_IMAGE_BYTES, MAX_PENDING, MAX_PENDING_IMAGE_BYTES, MAX_PER_MESSAGE, Taken,
    check_open, is_message_id, mention, send_prompt, sniff_image,
};
pub use changes::{
    ChangeList, ChangeStatus, ChangedFile, DiffLine, DiffOp, FileDiff, Hunk, git_changes_with,
    git_error_message, git_file_diff_with,
};
pub use commands::{
    LISTED_SESSION, RuleInfo, WorktreeInfo, check_dir, get_transcript, index_status, known_repos,
    list_sessions, resolve_path, search_sessions, session_children, usable_repos, worktree_create,
    worktree_rule,
};
pub use extensions::{
    Changed, ChangedWhat, CliRunner, Clock, Consent, ConsentRequest, CoreConfig, DialogConsent,
    ErrorCode, ExtEvent, ExtensionsCore, HealthCommand, HealthResult, HealthSettings,
    InstallHelper, JobError, JobEvent, JobKind, JobState, KeychainRecord, KnownFolders,
    LoginOpened, LoginTerminal, LoginVia, MarketplaceAction, MarketplaceActionRequest,
    McpAddRequest, McpAddServer, OpenSessions, PickProgram, PluginAction, PluginActionRequest,
    Runner, SecretPair, consent_text, consent_text_saving, needs_terminal,
};
pub use files::{FileListCache, FileMatch, FileMatchKind, FileMatches};
pub use known_folder::{check_known, known_folders};
pub use links::{
    EntryFacts, OpenAction, PathFs, PathRefusal, RESOLVED_PATHS_CAP, ResolvedPaths, entry_facts,
    has_bookmark_magic, is_executable, is_inside, names_a_stream, open_action, resolve_inside,
    resolve_inside_with,
};
pub use menu::{MenuSpec, menu_items};
pub use notify::{
    NOTIFY_TIMEOUT, NOTIFY_TITLE_MAX_BYTES, Notifier, NotifyFailure, NotifyKind, NotifyOutcome,
    Readiness, notify_body, notify_title, notify_with, notify_with_sound, sound_name,
};
pub use peroun_index::SessionMeta;
pub use peroun_index::{ListQuery, MatchField, SearchHit, SessionRow, SyncReport, TranscriptItem};
pub use peroun_pty::PtySpec;
pub use profiles::{
    AccountSignIn, Models, Profile, ProfileKind, ProfileStore, keep_env, key_helper_path,
    notify_helper_path, settings_for,
};
pub use pty::{
    Emit, PtyEvent, PtyHub, PtyInfo, Quoting, ResumeError, Runs, echo_matches, quoting_for,
    resume_spec,
};
pub use settings::load_worktree_rules;
pub use state::{AppState, IndexStatus, Root, read_notify_others};

pub const NOT_AVAILABLE: &str = "Not available yet";

const LOGIN_PATH_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// The reader pool's idle sweep for the app's life and, on Linux, the previewer check.
fn start_viewer_threads(app: tauri::AppHandle) {
    let sweeper = app.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(peroun_reader_protocol::limits::READER_SWEEP);
            if let Some(pool) = sweeper.try_state::<viewer::isolated::ReaderPool>() {
                pool.sweep_idle();
            }
        }
    });
    #[cfg(target_os = "linux")]
    std::thread::spawn(|| {
        let (env, _) =
            peroun_paths::with_login_shell(peroun_paths::Env::current(), LOGIN_PATH_TIMEOUT);
        let login = std::env::join_paths(&env.path).unwrap_or_default();
        viewer::quicklook::start_linux_check(login);
    });
}

/// Keeps paths opened from outside; once the window exists the page is told to take them.
fn record_outside(app: &tauri::AppHandle, found: outside::Found) -> bool {
    let Some(log) = app.try_state::<outside::OutsideLog>() else {
        return false;
    };
    let kept = log.record(found) > 0;
    if kept && app.get_webview_window("main").is_some() {
        let _ = app.emit("outside-files", ());
    }
    kept
}

const POWER_TICK: std::time::Duration = std::time::Duration::from_millis(250);

fn epoch_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// The window reports, the keep-awake hold fed by them and by chat turns, and the turn records.
fn manage_activity(app: &tauri::App, data_dir: &std::path::Path) {
    let events = app.handle().clone();
    app.manage(power::PowerState::new(
        power::system_backend(),
        Box::new(std::time::Instant::now),
        Box::new(move |view| {
            let _ = events.emit(power::POWER_EVENT, view);
        }),
    ));
    if let Some(power) = app.try_state::<power::PowerState>() {
        let counted = app.handle().clone();
        power.chat_source(Box::new(move || {
            counted
                .try_state::<agent::AgentState>()
                .map_or(0, |a| a.running_count())
        }));
    }
    let activity = activity::ActivityState::default();
    let told = app.handle().clone();
    activity.listen(Box::new(move |report| {
        if let Some(power) = told.try_state::<power::PowerState>() {
            power.activity(report);
        }
    }));
    app.manage(activity);
    app.manage(interrupted::InterruptedState::load(
        data_dir,
        Box::new(epoch_ms),
    ));
    let ticked = app.handle().clone();
    std::thread::Builder::new()
        .name("peroun-power-tick".to_string())
        .spawn(move || {
            loop {
                std::thread::sleep(POWER_TICK);
                if let Some(power) = ticked.try_state::<power::PowerState>() {
                    power.tick();
                }
            }
        })
        .ok();
}

fn turn_observer(app: tauri::AppHandle) -> Box<dyn Fn(&agent::host::TurnChange) + Send + Sync> {
    Box::new(move |change| {
        if let Some(power) = app.try_state::<power::PowerState>() {
            let running = app
                .try_state::<agent::AgentState>()
                .map_or(0, |a| a.running_count());
            power.chat_running(running);
        }
        if let Some(interrupted) = app.try_state::<interrupted::InterruptedState>() {
            interrupted.on_turn(change);
        }
    })
}

fn bring_forward(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(outside::OutsideLog::default())
        .plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            // The second launch's arguments come lossy, its program first.
            let args: Vec<std::ffi::OsString> =
                args.iter().skip(1).map(std::ffi::OsString::from).collect();
            record_outside(
                app,
                outside::paths_from_args(&args, std::path::Path::new(&cwd)),
            );
            bring_forward(app);
        }))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .menu(menu::build)
        .on_menu_event(|app, event| menu::on_event(app, event.id().as_ref()))
        .on_window_event(|window, event| {
            attachments::on_window_event(window, event);
            editor::guard::on_window_event(window, event);
            activity::on_window_event(window, event);
        })
        .on_page_load(|webview, payload| {
            if matches!(payload.event(), tauri::webview::PageLoadEvent::Started) {
                editor::guard::on_page_load(webview.app_handle());
                if let Some(activity) = webview.app_handle().try_state::<activity::ActivityState>()
                {
                    activity.reset(webview.label());
                }
            }
        })
        .setup(|app| {
            extensions::record_main_thread();
            // Git, its hooks and other programs Peroun starts need what the login shell adds to PATH.
            peroun_paths::shell::start_programs_path(
                peroun_paths::Env::current(),
                LOGIN_PATH_TIMEOUT,
            );
            let data_dir = app.path().app_data_dir().map_err(|e| e.to_string());
            let config_dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
            let profiles = ProfileStore::new(
                &app.path()
                    .app_data_dir()
                    .map_err(|e| e.to_string())?
                    .join("profiles.json"),
                Box::new(peroun_secrets::KeyringStore),
            );
            let state = AppState::open(
                data_dir,
                &peroun_paths::Env::current(),
                &profiles.account_roots(),
            );
            let notify_others = std::sync::Arc::clone(&state.notify_others);
            notify_others.store(
                read_notify_others(&config_dir),
                std::sync::atomic::Ordering::SeqCst,
            );
            let handle = app.handle().clone();
            state.start_background(move |report| {
                let _ = handle.emit("index-updated", report);
            });
            state
                .ptys()
                .set_command_emit(extensions::commands::pty_emit(app.handle().clone()));
            app.manage(state);
            let ext_app = app.handle().clone();
            app.manage(extensions::commands::ExtState::new(move || {
                extensions::commands::build_core(ext_app.clone())
            }));
            extensions::commands::start_ticks(app.handle().clone());
            let app_data = app.path().app_data_dir().map_err(|e| e.to_string())?;
            let (asked, told, kept) = (
                app.handle().clone(),
                app.handle().clone(),
                app.handle().clone(),
            );
            let channel_dir = app_data.clone();
            std::thread::spawn(move || {
                let known_tab = std::sync::Arc::new(move |tab: &str| {
                    asked
                        .try_state::<AppState>()
                        .is_some_and(|s| s.ptys().has(tab))
                });
                let emit = std::sync::Arc::new(move |call: peroun_notify::Call| {
                    let attention =
                        serde_json::json!({ "tab": call.tab, "kind": call.kind.as_str() });
                    let _ = told.emit("terminal-attention", attention);
                });
                if let Ok(stop) =
                    notify_channel::start(&channel_dir, known_tab, notify_others, emit)
                {
                    kept.manage(stop);
                }
            });
            app.manage(state::config_state(&app_data, &config_dir));
            config::watch::start(app.handle());
            app.manage(agents::AgentsState::load(config_dir.clone()));
            app.manage(ResolvedPaths::new(RESOLVED_PATHS_CAP));
            app.manage(AttachmentState::default());
            app.manage(FileListCache::default());
            app.manage(viewer::access::ViewerState::default());
            app.manage(viewer::quicklook::QuickLookState::default());
            app.manage(viewer::tables::TableState::default());
            app.manage(viewer::isolated::ReaderPool::new(
                viewer::isolated::ReaderSpec {
                    program: viewer::reader_program(),
                    limits_env: None,
                },
                std::sync::Arc::new(std::time::Instant::now),
            ));
            app.manage(viewer::query::QueryToolState::with_chosen(
                viewer::prefs::load(&config_dir).query_tool,
            ));
            start_viewer_threads(app.handle().clone());
            app.manage(editor::guard::GuardState::default());
            manage_activity(app, &app_data);
            app.manage(editor::lsp::LspState::default());
            app.manage(editor::search::SearchRuns::default());
            app.manage(profiles);
            let events = app.handle().clone();
            let observed = app.handle().clone();
            let script = agent::sidecar_script(app.path().resource_dir().ok().as_deref());
            app.manage(agent::AgentState::new(move || {
                let current = peroun_paths::Env::current();
                let terminal = peroun_paths::launched_from_terminal(&current);
                let (env, shell_vars) = peroun_paths::with_login_shell(current, LOGIN_PATH_TIMEOUT);
                let (host, claude) = agent::build_host(&env, script, move |name, payload| {
                    if let Some(state) = events.try_state::<AttachmentState>() {
                        state.store.on_agent_event(name, &payload);
                    }
                    if let Some(key) = payload["sessionKey"].as_str() {
                        agents::history::after_event(&events, key, &payload["event"]);
                    }
                    let _ = events.emit(name, payload);
                });
                // A terminal launch already carries what the shell exports.
                let inherit = if terminal { Vec::new() } else { shell_vars };
                let host = host.with_inherit_env(inherit);
                host.observe(turn_observer(observed.clone()));
                (host, claude)
            }));
            // The window is created only now so the UI's first requests find the state.
            for config in app.config().app.windows.clone() {
                WebviewWindowBuilder::from_config(app.handle(), &config)?.build()?;
            }
            let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
            let cwd = std::env::current_dir().unwrap_or_default();
            record_outside(app.handle(), outside::paths_from_args(&args, &cwd));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ipc::list_sessions,
            ipc::search_sessions,
            ipc::session_children,
            ipc::index_status,
            ipc::get_transcript,
            ipc::pty_open_resume,
            ipc::pty_write,
            ipc::pty_resize,
            ipc::pty_list,
            ipc::pty_close,
            ipc::session_parent,
            ipc::agent_start,
            ipc::agent_prompt,
            ipc::agent_rewind_files,
            ipc::agent_fork,
            ipc::agent_stop_task,
            ipc::agent_background_tasks,
            ipc::agent_interrupt,
            ipc::agent_set_mode,
            ipc::agent_set_model,
            ipc::agent_set_effort,
            ipc::agent_respond,
            ipc::agent_mcp_status,
            ipc::agent_mcp_reconnect,
            ipc::agent_mcp_toggle,
            ipc::agent_reload_plugins,
            ipc::agent_close,
            ipc::agent_list,
            ipc::agent_history,
            activity::activity_report,
            power::power_state,
            node_check::node_status,
            interrupted::interrupted_list,
            interrupted::interrupted_dismiss,
            ipc::known_repos,
            ipc::usable_folders,
            ipc::profiles_list,
            ipc::profile_save,
            ipc::profile_delete,
            agents::account::profiles_default_get,
            agents::account::profiles_default_set,
            agents::account::account_auth_status,
            agents::account::account_sign_in_choices,
            agents::account::account_sign_in,
            agents::account::account_sign_in_cancel,
            agents::account::account_sign_in_url,
            agents::account::account_sign_in_code,
            agents::account::account_sign_in_tab_code,
            agents::account::account_sign_in_tab_state,
            agents::account::account_sign_in_terminal,
            agents::account::account_sign_out,
            ipc::worktree_rule,
            ipc::worktree_create,
            ipc::resolve_path,
            ipc::open_path,
            ipc::reveal_path,
            attachments::attachment_add_image,
            attachments::attachment_add_paths,
            attachments::attachment_pick,
            attachments::attachment_remove,
            attachments::tree::attachment_add_tree_paths,
            outside::outside_files_take,
            outside::viewer_open_outside,
            open_with::open_with_pick,
            files::workspace_files,
            changes::git_changes,
            changes::git_file_diff,
            session_folders::session_folders_state,
            shell::pty_open_shell,
            notify::notify_send,
            extensions::commands::ext_folders,
            extensions::commands::ext_plugins,
            extensions::commands::ext_plugin_details,
            extensions::commands::ext_plugin_action,
            extensions::commands::ext_marketplaces,
            extensions::commands::ext_marketplace_action,
            extensions::commands::ext_install_in_terminal,
            extensions::commands::ext_agent_terminal,
            extensions::commands::ext_mcp_list,
            extensions::commands::ext_mcp_get,
            extensions::commands::ext_mcp_add,
            extensions::commands::ext_mcp_remove,
            extensions::commands::ext_mcp_login,
            extensions::commands::ext_health_settings,
            extensions::commands::ext_health_set_interval,
            extensions::commands::ext_health_watch,
            extensions::commands::ext_health_pick,
            extensions::commands::ext_health_set_args,
            extensions::commands::ext_health_remove,
            extensions::commands::ext_health_run,
            extensions::commands::ext_sessions_in_folder,
            viewer::read::viewer_open,
            viewer::read::viewer_pick,
            viewer::read::viewer_open_relative,
            viewer::read::viewer_text,
            viewer::read::viewer_bytes,
            viewer::read::viewer_stat,
            viewer::read::viewer_close,
            viewer::read::viewer_open_default,
            viewer::read::viewer_reveal,
            viewer::quicklook::viewer_quick_look,
            viewer::diff::git_file_diff_full,
            viewer::tables::table_open,
            viewer::tables::table_status,
            viewer::tables::table_select_sheet,
            viewer::tables::table_rows,
            viewer::tables::table_sort,
            viewer::tables::table_set_header,
            viewer::tables::table_find,
            viewer::tables::table_filter,
            viewer::tables::table_close,
            viewer::query::table_query,
            viewer::query::table_query_stop,
            viewer::query::query_tool,
            viewer::query::query_tool_pick,
            viewer::query::query_tool_reset,
            viewer::hunks::viewer_change_revert,
            viewer::docs::notebook_read,
            viewer::docs::slides_read,
            viewer::docs::slides_layout,
            viewer::docs::slides_media,
            viewer::cmaps::viewer_pdf_cmap,
            viewer::preview::viewer_system_preview,
            viewer::dropped::viewer_open_dropped,
            editor::save::editor_open,
            editor::save::editor_save,
            editor::save::editor_compare,
            editor::save::editor_save_as,
            editor::files::files_create,
            editor::files::files_rename,
            editor::files::files_delete,
            editor::tree::files_list,
            editor::search::files_search,
            editor::git::git_status,
            editor::git::git_file_diff_side,
            editor::scm::git_stage,
            editor::scm::git_unstage,
            editor::scm::git_discard,
            editor::scm::git_stage_hunk,
            editor::scm::git_unstage_hunk,
            editor::scm::git_discard_hunk,
            editor::scm::git_repo_state,
            editor::scm::git_commit,
            editor::scm::git_branches,
            editor::scm::git_switch,
            editor::scm::git_create_branch,
            editor::scm::git_push,
            editor::scm::git_pull,
            editor::scm::git_fetch,
            editor::scm::git_step_cancel,
            editor::lsp::lsp_languages,
            editor::lsp::lsp_folders,
            editor::lsp::lsp_set_folder,
            editor::lsp::lsp_pick_program,
            editor::lsp::lsp_clear_program,
            editor::lsp::lsp_open,
            editor::lsp::lsp_change,
            editor::lsp::lsp_save,
            editor::lsp::lsp_close,
            editor::lsp::lsp_hover,
            editor::lsp::lsp_definition,
            editor::lsp::lsp_complete,
            editor::lsp::lsp_resolve,
            editor::lsp::lsp_restart,
            editor::lsp::lsp_output,
            editor::guard::editor_dirty,
            editor::guard::editor_exit,
            agents::settings::agents_list,
            agents::settings::agents_pick_program,
            agents::settings::agents_clear_program,
            agents::settings::agents_add_custom,
            agents::settings::agents_update_custom,
            agents::settings::agents_remove_custom,
            agents::settings::agents_forget,
            agents::history::agents_refresh_history,
            agent::acp::agents_describe,
            agent::acp::agent_set_agent_mode,
            agent::acp::agent_set_config,
            agent::acp::agent_authenticate,
            agents::signin::agents_auth_status,
            agents::signin::agents_sign_in,
            agents::signin::agents_sign_in_terminal,
            agents::signin::agents_sign_out,
            agents::signin::agent_sign_in_terminal,
            agents::own_sign_in::agents_account_rows,
            agents::own_sign_in::agents_own_sign_in,
            config::config_overview,
            config::config_stamps,
            config::config_preview,
            config::config_save,
            config::config_open,
            config::config_check,
            config::config_new,
            config::config_delete,
            config::config_backups,
            config::config_restore,
            config::config_forget_backups,
            config::config_pick_folder,
            config::config_hook_edit,
            config::config_hook_remove,
            config::config_hook_set_on,
            config::config_hook_sample,
            config::config_hook_run,
            config::config_plugin_items,
            config::config_deleted,
            config::config_restore_deleted,
            config::config_sample_sessions,
            config::config_hook_session_sample,
            config::config_move_key,
            config::config_other_agents,
            config::config_other_text,
            config::notify_hooks::notify_hooks_preview,
            config::notify_hooks::notify_hooks_apply,
            config::notify_hooks::notify_hooks_state,
            config::notify_hooks::notify_others_set
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| match event {
            tauri::RunEvent::ExitRequested { api, .. } => {
                editor::guard::on_exit_requested(app, &api);
            }
            // On a cold launch this can come before setup; only the builder's log exists then.
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Opened { urls } => {
                if record_outside(app, outside::paths_from_urls(&urls)) {
                    bring_forward(app);
                }
            }
            tauri::RunEvent::Exit => {
                if let Some(state) = app.try_state::<AppState>() {
                    state.close_terminals();
                }
                if let Some(interrupted) = app.try_state::<interrupted::InterruptedState>() {
                    interrupted.mark_quit();
                }
                if let Some(agents) = app.try_state::<agent::AgentState>() {
                    agents.shutdown();
                }
                if let Some(power) = app.try_state::<power::PowerState>() {
                    power.release_all();
                }
            }
            _ => {}
        });
}
