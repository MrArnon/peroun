mod config_common;

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use config_common::*;
use peroun_lib::activity::{self, ActivityReport, ActivityState, SessionRef};
use peroun_lib::agent::host::TurnChange;
use peroun_lib::editor::guard::GuardState;
use peroun_lib::{AgentHost, MenuSpec, SidecarSpec, StartRequest, menu_items};
use serde_json::{Value, json};
use tauri::Manager;
use tauri::test::{mock_builder, mock_context, noop_assets};

const WAIT: Duration = Duration::from_secs(10);
const CLAUDE: &str = "/opt/tools/claude";
const PROFILE: &str = "fake-profile-1";

type Changes = Arc<Mutex<Vec<Seen>>>;

#[derive(Clone, Debug)]
struct Seen {
    key: String,
    from: String,
    to: String,
    cwd: String,
    profile_id: Option<String>,
    running: Option<u32>,
}

fn find_node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join(if cfg!(windows) { "node.exe" } else { "node" }))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

fn spec(node: PathBuf) -> SidecarSpec {
    SidecarSpec {
        node: Some(node),
        searched: vec![],
        script: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-sidecar.mjs"),
        env: vec![],
    }
}

fn host_with(node: PathBuf) -> AgentHost {
    AgentHost::new(spec(node), |_, _| {}).with_request_timeout(Duration::from_secs(5))
}

fn observed(host: &AgentHost) -> Changes {
    let changes: Changes = Arc::default();
    let sink = Arc::clone(&changes);
    host.observe(Box::new(move |c: &TurnChange| {
        sink.lock().unwrap().push(Seen {
            key: c.key.to_string(),
            from: c.from.to_string(),
            to: c.to.to_string(),
            cwd: c.cwd.clone(),
            profile_id: c.profile_id.clone(),
            running: None,
        });
    }));
    changes
}

fn request(cwd: &Path, profile: Option<&str>) -> StartRequest {
    StartRequest {
        cwd: cwd.to_string_lossy().into_owned(),
        resume_id: None,
        permission_mode: None,
        profile_id: profile.map(str::to_string),
        agent_id: None,
    }
}

fn wait_until(what: &str, mut f: impl FnMut() -> bool) {
    let end = Instant::now() + WAIT;
    while Instant::now() < end {
        if f() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("timed out waiting for {what}");
}

fn state(host: &AgentHost, key: &str) -> String {
    host.list()
        .into_iter()
        .find(|s| s.key == key)
        .map(|s| s.state)
        .unwrap_or_default()
}

fn start(host: &AgentHost, cwd: &Path, profile: Option<&str>) -> String {
    let key = host
        .start(request(cwd, profile), Path::new(CLAUDE), None)
        .unwrap();
    wait_until("ready", || state(host, &key) == "ready");
    key
}

fn count(changes: &Changes, key: &str, from: &str, to: &str) -> usize {
    changes
        .lock()
        .unwrap()
        .iter()
        .filter(|c| c.key == key && c.from == from && c.to == to)
        .count()
}

fn first(changes: &Changes, key: &str, from: &str, to: &str) -> Seen {
    changes
        .lock()
        .unwrap()
        .iter()
        .find(|c| c.key == key && c.from == from && c.to == to)
        .cloned()
        .unwrap_or_else(|| panic!("no {from} -> {to} for {key}: {:?}", changes.lock().unwrap()))
}

#[test]
fn a_prompt_started_turn_is_observed() {
    let work = tempfile::tempdir().unwrap();
    let host = host_with(find_node());
    let changes = observed(&host);
    let key = start(&host, work.path(), Some(PROFILE));
    assert_eq!(host.running_count(), 0);

    host.prompt(&key, "wait").unwrap();
    wait_until("ready -> running", || {
        count(&changes, &key, "ready", "running") == 1
    });
    let began = first(&changes, &key, "ready", "running");
    assert_eq!(began.cwd, work.path().to_string_lossy());
    assert_eq!(began.profile_id.as_deref(), Some(PROFILE));
    assert_eq!(host.running_count(), 1);

    wait_until("running -> ready", || {
        count(&changes, &key, "running", "ready") == 1
    });
    let ended = first(&changes, &key, "running", "ready");
    assert_eq!(ended.cwd, work.path().to_string_lossy());
    assert_eq!(ended.profile_id.as_deref(), Some(PROFILE));
    assert_eq!(host.running_count(), 0);
    host.shutdown();
}

#[test]
fn a_self_started_turn_is_observed() {
    let work = tempfile::tempdir().unwrap();
    let host = host_with(find_node());
    let changes = observed(&host);
    let key = start(&host, work.path(), None);

    host.prompt(&key, "self-turn").unwrap();
    wait_until("the agent's own turn", || {
        count(&changes, &key, "ready", "running") == 2
    });
    let own = first(&changes, &key, "ready", "running");
    assert_eq!(own.profile_id, None);
    wait_until("its end", || count(&changes, &key, "running", "ready") == 2);
    assert_eq!(host.running_count(), 0);
    host.shutdown();
}

#[test]
fn an_answer_resumes_running() {
    let work = tempfile::tempdir().unwrap();
    let host = host_with(find_node());
    let changes = observed(&host);
    let key = start(&host, work.path(), None);

    host.prompt(&key, "ask").unwrap();
    wait_until("running -> waiting", || {
        count(&changes, &key, "running", "waiting") == 1
    });
    host.respond(
        &key,
        "r1",
        json!({ "kind": "permission", "decision": "allowOnce" }),
    )
    .unwrap();
    wait_until("waiting -> running", || {
        count(&changes, &key, "waiting", "running") == 1
    });
    host.shutdown();
}

#[test]
fn a_sidecar_death_closes_every_session() {
    let work = tempfile::tempdir().unwrap();
    let host = host_with(find_node());
    let changes = observed(&host);
    let a = start(&host, work.path(), None);
    let b = start(&host, work.path(), None);

    host.prompt(&a, "crash").unwrap();
    for key in [&a, &b] {
        wait_until("closed", || {
            changes
                .lock()
                .unwrap()
                .iter()
                .any(|c| &c.key == key && c.to == "closed")
        });
    }
    assert_eq!(host.running_count(), 0);
    host.shutdown();
}

#[test]
fn the_observer_runs_outside_the_lock() {
    let work = tempfile::tempdir().unwrap();
    let host = Arc::new(host_with(find_node()));
    let changes: Changes = Arc::default();
    let sink = Arc::clone(&changes);
    let inner = Arc::downgrade(&host);
    host.observe(Box::new(move |c: &TurnChange| {
        let running = inner.upgrade().map(|h| h.running_count());
        sink.lock().unwrap().push(Seen {
            key: c.key.to_string(),
            from: c.from.to_string(),
            to: c.to.to_string(),
            cwd: c.cwd.clone(),
            profile_id: c.profile_id.clone(),
            running,
        });
    }));

    let (done, finished) = mpsc::channel();
    let driver = Arc::clone(&host);
    let cwd = work.path().to_path_buf();
    std::thread::spawn(move || {
        let key = start(&driver, &cwd, None);
        driver.prompt(&key, "wait").unwrap();
        wait_until("the turn's end", || state(&driver, &key) == "ready");
        let _ = done.send(key);
    });
    let key = finished
        .recv_timeout(Duration::from_secs(20))
        .expect("the observer deadlocked the host");
    wait_until("running -> ready", || {
        count(&changes, &key, "running", "ready") == 1
    });
    assert_eq!(first(&changes, &key, "ready", "running").running, Some(1));
    assert_eq!(first(&changes, &key, "running", "ready").running, Some(0));
    host.shutdown();
}

fn session(key: &str, kind: &str, state: &str) -> SessionRef {
    SessionRef {
        key: key.to_string(),
        name: format!("Fake {key}"),
        kind: kind.to_string(),
        state: state.to_string(),
        at: None,
    }
}

fn report(sessions: Vec<SessionRef>, keep_awake: bool, display_sleep: bool) -> ActivityReport {
    ActivityReport {
        sessions,
        keep_awake,
        display_sleep,
        quit_guard: keep_awake,
    }
}

fn keys(r: &ActivityReport) -> Vec<String> {
    let mut out: Vec<String> = r.sessions.iter().map(|s| s.key.clone()).collect();
    out.sort();
    out
}

fn switches(r: &ActivityReport) -> (bool, bool, bool) {
    (r.keep_awake, r.display_sleep, r.quit_guard)
}

#[test]
fn reports_are_kept_per_window() {
    let state = ActivityState::default();
    assert!(state.union().sessions.is_empty());
    assert_eq!(switches(&state.union()), (true, true, true));

    let a = report(vec![session("fake-a", "chat", "working")], true, true);
    let b: ActivityReport = serde_json::from_value(json!({
        "sessions": [
            { "key": "pty-fake-b", "name": "Fake build", "kind": "terminal", "state": "working",
              "at": null },
            { "key": "fake-c", "name": "Fake c", "kind": "chat", "state": "continue",
              "at": 1_800_000_000_000u64 }
        ],
        "keepAwake": false,
        "displaySleep": false,
        "quitGuard": false
    }))
    .expect("a report in camelCase");
    assert_eq!(b.sessions[1].at, Some(1_800_000_000_000));

    state.set("main", a);
    state.set("w2", b);
    let both = state.union();
    assert_eq!(keys(&both), ["fake-a", "fake-c", "pty-fake-b"]);
    assert_eq!(
        switches(&both),
        (false, false, false),
        "the newest report's switches"
    );

    state.reset("w2");
    assert_eq!(keys(&state.union()), ["fake-a"]);
    state.reset("main");
    assert!(state.union().sessions.is_empty());
}

#[test]
fn a_destroyed_window_leaves_the_union() {
    let app = mock_builder()
        .manage(ActivityState::default())
        .build(mock_context(noop_assets()))
        .expect("mock app");
    let window =
        tauri::WebviewWindowBuilder::new(&app, "w2", tauri::WebviewUrl::App("index.html".into()))
            .build()
            .expect("mock window");
    let kept = app.state::<ActivityState>();
    kept.set(
        "main",
        report(vec![session("fake-a", "chat", "working")], true, true),
    );
    kept.set(
        "w2",
        report(
            vec![session("pty-fake-b", "terminal", "working")],
            true,
            true,
        ),
    );
    assert_eq!(keys(&kept.union()), ["fake-a", "pty-fake-b"]);

    activity::on_window_event(&window.as_ref().window(), &tauri::WindowEvent::Destroyed);
    assert_eq!(keys(&kept.union()), ["fake-a"]);
}

#[test]
fn node_helpers_have_their_signatures() {
    use peroun_paths::node;
    let home = tempfile::tempdir().unwrap();
    let env = peroun_paths::Env {
        os: peroun_paths::Os::Linux,
        home: home.path().to_path_buf(),
        vars: Default::default(),
        path: vec![],
    };
    assert_eq!(u64::from(node::NODE_MIN_MAJOR), 22);
    let _dirs = node::node_dirs(&env);
    let _found = node::discover(&env);
    let version = node::parse_version("v22.12.0\n");
    let _until = node::end_of_life(22);
    let _graded: node::NodeState = node::grade(version, true, (2027, 1, 1));
}

#[test]
fn the_working_hook_kind_parses() {
    use peroun_notify::{Kind, decode};
    assert!(matches!(Kind::parse("working"), Some(Kind::Working)));
    let call = decode(b"{\"kind\":\"working\",\"tab\":null}\n").expect("a working call");
    assert!(matches!(call.kind, Kind::Working));

    let w = World::new();
    let helper = w
        .base
        .join("fake-bin")
        .join(format!("peroun-notify{}", std::env::consts::EXE_SUFFIX));
    put(&helper, "fake helper\n");
    let preview = w
        .run(|deps| {
            peroun_lib::config::notify_hooks::notify_hooks_preview_with(deps, &helper, true)
        })
        .map(|p| serde_json::to_value(p).unwrap())
        .unwrap_or_else(|e| panic!("refused: {e}"));
    assert_eq!(w.save(&held_id(&preview))["kind"], "saved");

    let saved: Value = serde_json::from_str(&read(&w.settings_of("user"))).unwrap();
    let entry = |arg: &str| {
        json!([{ "hooks": [{
            "type": "command",
            "command": format!("\"{}\" {arg}", helper.display()),
        }] }])
    };
    let hooks = saved["hooks"].as_object().expect("a hooks object");
    assert_eq!(hooks.len(), 3, "{saved}");
    assert_eq!(hooks["UserPromptSubmit"], entry("working"));
    assert_eq!(hooks["Notification"], entry("waiting"));
    assert_eq!(hooks["Stop"], entry("finished"));
}

#[cfg(unix)]
fn fake_node(dir: &Path, record: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join("node");
    let script = format!(
        "#!/bin/sh\necho \"fake node $*\" >> '{}'\nexit 3\n",
        record.display()
    );
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

#[cfg(unix)]
#[test]
fn set_node_is_refused_while_a_sidecar_runs() {
    let work = tempfile::tempdir().unwrap();
    let bin = tempfile::tempdir().unwrap();
    let record = bin.path().join("started.txt");
    let fake = fake_node(bin.path(), &record);
    let real = find_node();
    let host = host_with(real.clone());

    assert!(host.set_node(&real), "nothing runs yet");
    let a = start(&host, work.path(), None);
    assert!(!host.set_node(&fake), "a sidecar runs");
    let b = start(&host, work.path(), None);
    assert!(!record.exists(), "the refused path was used");

    host.prompt(&a, "crash").unwrap();
    wait_until("both closed", || {
        state(&host, &a) == "closed" && state(&host, &b) == "closed"
    });
    wait_until("the path is taken once the sidecar ended", || {
        host.set_node(&fake)
    });
    let _ = host.start(request(work.path(), None), Path::new(CLAUDE), None);
    wait_until("the fake node's start", || record.exists());
    let started = std::fs::read_to_string(&record).unwrap();
    assert!(started.contains("fake-sidecar.mjs"), "{started}");
    host.shutdown();
}

#[test]
fn a_kept_quit_does_not_hold_a_later_exit() {
    let guard = GuardState::default();
    assert!(!guard.take_user_quit());
    guard.user_quit();
    assert!(guard.take_user_quit());
    assert!(!guard.take_user_quit(), "a quit is taken once");
}

#[test]
fn should_hold_is_unchanged() {
    let guard = GuardState::default();
    guard.user_quit();
    assert!(!guard.should_hold(), "a quit alone never holds");
    guard.set_dirty(1);
    assert!(guard.should_hold());
    guard.set_dirty(0);
    assert!(!guard.should_hold());
    assert!(guard.take_user_quit(), "should_hold does not take the quit");
}

#[test]
fn the_menu_lists_both_rows() {
    let items = menu_items();
    let row = |id: &str| -> &MenuSpec {
        let found: Vec<&MenuSpec> = items.iter().filter(|i| i.id == id).collect();
        assert_eq!(found.len(), 1, "{id}");
        found[0]
    };
    let next = row("nextNeedsYou");
    assert_eq!(next.label.replace('&', ""), "Next Session That Needs You");
    assert_eq!(next.accelerator.as_deref(), Some("CmdOrCtrl+Shift+J"));
    let previous = row("previousNeedsYou");
    assert_eq!(
        previous.label.replace('&', ""),
        "Previous Session That Needs You"
    );
    let want = cfg!(target_os = "macos").then_some("Cmd+Alt+Shift+J");
    assert_eq!(previous.accelerator.as_deref(), want);
}
