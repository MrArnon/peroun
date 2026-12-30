use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use peroun_agents::resolve::Launch;
use peroun_agents::settings::{AgentSettings, SETTINGS_FILE, canonical};
use peroun_agents::table::AGENT_PATHEXT;
use peroun_index::Store;
use peroun_lib::agent::acp;
use peroun_lib::agent::commands::AgentState;
use peroun_lib::agents::history::{self, refresh_agent};
use peroun_lib::agents::settings as cmd;
use peroun_lib::agents::{AgentConsent, AgentsState};
use peroun_lib::{AgentHost, SidecarSpec};
use serde_json::json;
use tauri::Manager;
use tauri::async_runtime::block_on;
use tauri::test::{mock_builder, mock_context, noop_assets};

const STARTING: &str = "Peroun is still starting";
const UNKNOWN: &str = "Unknown agent";
const NOT_STARTED: &str = "The agent was not started";
const HIDDEN: &str = "This program's path holds hidden characters";

struct Fake {
    start: bool,
    asked: Mutex<u32>,
}

impl Fake {
    fn new(start: bool) -> Self {
        Fake {
            start,
            asked: Mutex::new(0),
        }
    }
}

impl AgentConsent for Fake {
    fn ask_start(&self, _command: &str, _program: &Path, _launch: &Path) -> bool {
        *self.asked.lock().unwrap() += 1;
        self.start
    }

    fn ask_add(&self, _command_line: &str, _editing: bool, _secret_warning: bool) -> bool {
        true
    }

    fn pick_program(&self) -> Option<PathBuf> {
        None
    }
}

fn pathext() -> Option<&'static OsStr> {
    cfg!(windows).then(|| OsStr::new(AGENT_PATHEXT))
}

fn root() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let root = canonical(tmp.path()).unwrap();
    (tmp, root)
}

fn program(dir: &Path, name: &str) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    let file = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    let path = dir.join(file);
    fs::write(&path, b"#!/bin/sh\nexit 0\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    path
}

fn state(folder: &Path) -> AgentsState {
    fs::create_dir_all(folder).unwrap();
    AgentsState::load(folder.to_path_buf())
}

fn custom(st: &AgentsState, name: &str, program: &Path) -> String {
    let mut s = st.settings.lock().unwrap();
    peroun_agents::custom::add_custom(&mut s, name, program.to_path_buf(), vec![]).unwrap()
}

fn find_node() -> PathBuf {
    let name = if cfg!(windows) { "node.exe" } else { "node" };
    let path = std::env::var_os("PATH").expect("PATH is not set; cannot locate node");
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
        .expect("node not found on PATH; install Node.js to run these tests")
}

fn host() -> AgentHost {
    let spec = SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fake-sidecar-acp-host.mjs"),
        env: vec![],
    };
    AgentHost::new(spec, |_, _| {}).with_request_timeout(Duration::from_secs(5))
}

fn index(root: &Path) -> PathBuf {
    let path = root.join("index.db");
    Store::open(&path).unwrap();
    path
}

#[test]
fn loading_settings_starts_empty_or_resets_a_bad_file_once() {
    let (_tmp, root) = root();
    let empty = state(&root.join("empty"));
    assert_eq!(*empty.settings.lock().unwrap(), AgentSettings::default());
    assert_eq!(*empty.notice.lock().unwrap(), None);

    let bad = root.join("bad");
    fs::create_dir_all(&bad).unwrap();
    fs::write(bad.join(SETTINGS_FILE), b"{ not json").unwrap();
    let reset = state(&bad);
    assert_eq!(*reset.settings.lock().unwrap(), AgentSettings::default());
    assert!(reset.notice.lock().unwrap().is_some());
    assert!(bad.join("agents.json.bad").exists());
}

#[test]
fn settings_refuse_what_they_cannot_do() {
    let (_tmp, root) = root();
    let st = state(&root.join("config"));
    let fake = Fake::new(true);
    assert!(cmd::pick_program(&st, &fake, "custom-1").is_err());
    assert_eq!(cmd::pick_program(&st, &fake, "gemini"), Ok(None));
    let none = cmd::add_custom(&st, &fake, "Fake".into(), vec![], OsStr::new(""), pathext());
    assert_eq!(none, Ok(None));
    let missing = cmd::update_custom(
        &st,
        &fake,
        "custom-9",
        "Fake".into(),
        vec![],
        OsStr::new(""),
        pathext(),
    );
    assert!(missing.is_err());
    assert!(cmd::remove_custom(&st, "gemini", |_| Ok(())).is_err());
    assert_eq!(*fake.asked.lock().unwrap(), 0);
}

#[test]
fn forgetting_follows_what_the_id_resolves_to() {
    let (_tmp, root) = root();
    let bin = root.join("bin");
    let st = state(&root.join("config"));
    let id = custom(&st, "Fake agent", &program(&bin, "fake-agent"));
    let launch = Launch {
        agent_id: id.clone(),
        name: "Fake agent".into(),
        program: program(&bin, "fake-agent"),
        args: vec![],
    };
    cmd::ensure_consent(&st, &launch, &Fake::new(true)).unwrap();
    assert!(st.settings.lock().unwrap().is_consented(&launch.program));
    cmd::forget(&st, &id, OsStr::new(""), pathext()).unwrap();
    assert!(!st.settings.lock().unwrap().is_consented(&launch.program));
    assert_eq!(
        cmd::forget(&st, "fake-nobody", OsStr::new(""), pathext()),
        Err("This agent is not known".to_string())
    );
    assert_eq!(
        cmd::forget(&st, "gemini", OsStr::new(""), pathext()),
        Ok(())
    );
}

#[test]
fn consent_is_never_asked_for_a_program_that_cannot_run() {
    let (_tmp, root) = root();
    let st = state(&root.join("config"));
    let fake = Fake::new(true);
    let gone = Launch {
        agent_id: "custom-1".into(),
        name: "Fake".into(),
        program: root.join("bin").join("fake-gone"),
        args: vec![],
    };
    assert!(cmd::ensure_consent(&st, &gone, &fake).is_err());
    let hidden = Launch {
        program: root.join("fake\u{200b}agent"),
        ..gone
    };
    assert_eq!(
        cmd::ensure_consent(&st, &hidden, &fake),
        Err(HIDDEN.to_string())
    );
    assert_eq!(*fake.asked.lock().unwrap(), 0);
}

#[test]
fn a_refresh_says_why_it_could_not_start() {
    let (_tmp, root) = root();
    let st = state(&root.join("config"));
    let host = host();
    let index = index(&root);
    let data = root.join("data");
    let fake = Fake::new(false);
    let refresh = |id: &str| {
        refresh_agent(
            &st,
            &host,
            Some(&index),
            &data,
            &fake,
            id,
            OsStr::new(""),
            pathext(),
        )
    };
    assert_eq!(refresh("fake-nobody"), Err(UNKNOWN.to_string()));
    let row = refresh("gemini").unwrap_err();
    assert!(row.contains("not found; install it with"), "{row}");
    let removed = program(&root.join("bin"), "fake-gone");
    let gone = custom(&st, "Fake gone", &removed);
    fs::remove_file(&removed).unwrap();
    assert_eq!(
        refresh(&gone),
        Err("The agent program was not found".to_string())
    );
    let present = custom(&st, "Fake agent", &program(&root.join("bin"), "fake-agent"));
    assert_eq!(refresh(&present), Err(NOT_STARTED.to_string()));
    assert_eq!(*fake.asked.lock().unwrap(), 1);
    host.shutdown();
}

#[test]
fn a_consented_refresh_that_cannot_read_the_listing_keeps_the_rows() {
    let (_tmp, root) = root();
    let st = state(&root.join("config"));
    let host = host();
    let index = index(&root);
    let data = root.join("data");
    fs::create_dir_all(&data).unwrap();
    let id = custom(&st, "Fake agent", &program(&root.join("bin"), "fake-agent"));
    let fake = Fake::new(true);
    Store::open(&index)
        .unwrap()
        .replace_listed(
            &id,
            &[peroun_index::ListedSession {
                session_id: "fake-kept".into(),
                cwd: "/work/fake".into(),
                title: None,
                updated_ms: Some(1),
            }],
        )
        .unwrap();
    let answer = refresh_agent(
        &st,
        &host,
        Some(&index),
        &data,
        &fake,
        &id,
        OsStr::new(""),
        pathext(),
    );
    assert_eq!(
        answer,
        Err("Could not read the agent's sessions".to_string())
    );
    assert_eq!(*fake.asked.lock().unwrap(), 1);
    assert!(
        st.settings
            .lock()
            .unwrap()
            .is_consented(&root.join("bin").join(if cfg!(windows) {
                "fake-agent.exe"
            } else {
                "fake-agent"
            }))
    );
    let kept = Store::open(&index)
        .unwrap()
        .list(&peroun_index::ListQuery {
            repo: None,
            limit: 10,
            offset: 0,
            agent: Some(id.clone()),
        })
        .unwrap();
    assert_eq!(kept.len(), 1);
    cmd::remove_custom_in(&st, Some(&index), &id).unwrap();
    let gone = Store::open(&index)
        .unwrap()
        .list(&peroun_index::ListQuery {
            repo: None,
            limit: 10,
            offset: 0,
            agent: Some(id.clone()),
        })
        .unwrap();
    assert!(gone.is_empty());
    assert!(history::forget_in(&root.join("no-such").join("index.db"), &id).is_err());
    host.shutdown();
}

#[test]
fn commands_answer_starting_until_their_state_exists() {
    let app = mock_builder().build(mock_context(noop_assets())).unwrap();
    let h = app.handle().clone();
    assert_eq!(
        block_on(cmd::agents_clear_program(h.clone(), "gemini".into())),
        Err(STARTING.to_string())
    );
    assert_eq!(
        block_on(history::agents_refresh_history(h.clone(), "gemini".into())),
        Err(STARTING.to_string())
    );
    assert_eq!(
        block_on(acp::agents_describe(h.clone(), "gemini".into())),
        Err(STARTING.to_string())
    );
    assert_eq!(
        block_on(acp::agent_set_agent_mode(h.clone(), "k".into(), "m".into())),
        Err(STARTING.to_string())
    );
    assert_eq!(
        block_on(acp::agent_set_config(
            h.clone(),
            "k".into(),
            "c".into(),
            json!("v")
        )),
        Err(STARTING.to_string())
    );
    assert_eq!(
        block_on(acp::agent_authenticate(h.clone(), "k".into(), "m".into())),
        Err(STARTING.to_string())
    );
    history::after_event(&h, "fake-key", &json!({ "kind": "turnEnd" }));
}

// Each command here refuses before it would open a dialog, so none can show one.
#[test]
fn agent_setting_commands_refuse_before_asking() {
    const NAME_EMPTY: &str = "The name is empty";
    const ARG_HIDDEN: &str = "An argument holds a hidden or control character";
    const NO_SUCH_CUSTOM: &str = "This custom agent no longer exists";
    const NOT_A_ROW: &str = "Only a listed agent can use a chosen program";
    const NOT_KNOWN: &str = "This agent is not known";

    let (_tmp, root) = root();
    let app = mock_builder().build(mock_context(noop_assets())).unwrap();
    let st = state(&root.join("config"));
    let mine = program(&root.join("bin"), "fake-agent");
    let id = custom(&st, "Fake agent", &mine);
    st.settings.lock().unwrap().consent(&mine).unwrap();
    app.manage(st);
    let h = app.handle().clone();
    let settings = || app.state::<AgentsState>().settings.lock().unwrap().clone();
    let before = settings();

    assert_eq!(
        block_on(cmd::agents_add_custom(h.clone(), "  ".into(), vec![])),
        Err(NAME_EMPTY.to_string())
    );
    assert_eq!(
        block_on(cmd::agents_update_custom(
            h.clone(),
            id.clone(),
            "Fake agent".into(),
            vec!["fake\u{7}bell".into()],
        )),
        Err(ARG_HIDDEN.to_string())
    );
    assert_eq!(
        block_on(cmd::agents_update_custom(
            h.clone(),
            "custom-404".into(),
            "Fake agent".into(),
            vec![],
        )),
        Err(NO_SUCH_CUSTOM.to_string())
    );
    assert_eq!(
        block_on(cmd::agents_pick_program(h.clone(), id.clone())),
        Err(NOT_A_ROW.to_string())
    );
    assert_eq!(
        block_on(cmd::agents_forget(h.clone(), "fake-nobody".into())),
        Err(NOT_KNOWN.to_string())
    );
    assert_eq!(settings(), before, "a refused command changed the settings");

    assert_eq!(block_on(cmd::agents_forget(h, id.clone())), Ok(()));
    let after = settings();
    assert!(!after.is_consented(&mine), "the program is still consented");
    assert_eq!(after.custom, before.custom);
}

#[test]
fn commands_reach_their_state_once_it_exists() {
    let (_tmp, root) = root();
    let app = mock_builder().build(mock_context(noop_assets())).unwrap();
    let st = state(&root.join("config"));
    let id = custom(&st, "Fake agent", &program(&root.join("bin"), "fake-agent"));
    app.manage(st);
    app.manage(AgentState::new(|| (host(), None)));
    let h = app.handle().clone();
    assert_eq!(
        block_on(cmd::agents_clear_program(h.clone(), "gemini".into())),
        Ok(())
    );
    assert_eq!(
        block_on(cmd::agents_remove_custom(h.clone(), id.clone())),
        Ok(())
    );
    assert!(
        app.state::<AgentsState>()
            .settings
            .lock()
            .unwrap()
            .custom
            .is_empty()
    );
    assert_eq!(
        block_on(acp::agents_describe(h.clone(), "fake-nobody".into())),
        Err(UNKNOWN.to_string())
    );
    assert!(
        block_on(acp::agent_set_agent_mode(
            h.clone(),
            "fake-key".into(),
            "m".into()
        ))
        .is_err()
    );
    assert!(
        block_on(acp::agent_set_config(
            h.clone(),
            "fake-key".into(),
            "c".into(),
            json!("v")
        ))
        .is_err()
    );
    assert!(
        block_on(acp::agent_authenticate(
            h.clone(),
            "fake-key".into(),
            "m".into()
        ))
        .is_err()
    );
    assert_eq!(
        block_on(history::agents_refresh_history(h, "gemini".into())),
        Err(STARTING.to_string())
    );
}
