use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use peroun_config::applies::Category;
use peroun_config::{ItemKind, Level};
use peroun_lib::config::notice::{announce_with, reach_of, reached};
use peroun_lib::config::provenance::resolve_with;
use peroun_lib::config::types::{
    TEXT_NOT_KNOWN, TEXT_NOTICE_NEW, TEXT_NOTICE_NOW, TEXT_NOTICE_RESTART, Written,
};
use peroun_lib::{AgentHost, LiveSession, SidecarSpec, StartRequest};
use serde_json::Value;

type Events = Arc<Mutex<Vec<Value>>>;

const WAIT: Duration = Duration::from_secs(10);
const NOTICE_PREFIX: &str = "Agent configuration changed";

fn find_node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join(if cfg!(windows) { "node.exe" } else { "node" }))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

fn fake_host(vars: &[(&str, String)]) -> (AgentHost, Events) {
    let events: Events = Arc::default();
    let sink = Arc::clone(&events);
    let spec = SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-sidecar-config.mjs"),
        env: vars
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
    };
    let host = AgentHost::new(spec, move |name, payload| {
        if name == "agent-event" {
            sink.lock().unwrap().push(payload);
        }
    })
    .with_request_timeout(Duration::from_secs(5));
    (host, events)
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

fn state_of(host: &AgentHost, key: &str) -> Option<String> {
    host.list()
        .into_iter()
        .find(|s| s.key == key)
        .map(|s| s.state)
}

fn start(host: &AgentHost, cwd: &Path) -> String {
    let req = StartRequest {
        cwd: cwd.to_string_lossy().into_owned(),
        resume_id: None,
        permission_mode: None,
        profile_id: None,
        agent_id: None,
    };
    let key = host
        .start(req, Path::new("/opt/tools/claude"), None)
        .unwrap();
    wait_until("ready", || state_of(host, &key).as_deref() == Some("ready"));
    key
}

fn calls(log: &Path, method: &str) -> Vec<Value> {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|v| v["method"] == method)
        .collect()
}

fn same_folder(sent: &str, want: &Path) -> bool {
    if cfg!(windows) {
        std::fs::canonicalize(sent).ok() == std::fs::canonicalize(want).ok()
    } else {
        Path::new(sent) == std::fs::canonicalize(want).unwrap()
    }
}

fn notices(host: &AgentHost, key: &str) -> Vec<String> {
    host.history(key)
        .unwrap()
        .iter()
        .filter(|e| e["event"]["kind"] == "notice")
        .filter_map(|e| e["event"]["text"].as_str().map(str::to_string))
        .collect()
}

fn config_notices(host: &AgentHost, key: &str) -> Vec<String> {
    notices(host, key)
        .into_iter()
        .filter(|t| t.starts_with(NOTICE_PREFIX))
        .collect()
}

fn emitted_notices(events: &Events, key: &str, text: &str) -> usize {
    events
        .lock()
        .unwrap()
        .iter()
        .filter(|p| p["sessionKey"] == key)
        .filter(|p| p["event"]["kind"] == "notice" && p["event"]["text"] == text)
        .count()
}

fn line(template: &str, list: &str) -> String {
    template.replace("{list}", list)
}

fn canonical(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap()
}

fn written(level: Level, folder: Option<&Path>, kind: ItemKind, c: Vec<Category>) -> Written {
    Written {
        level,
        folder: folder.map(canonical),
        kind,
        categories: c,
    }
}

fn live(key: &str, cwd: &Path, agent_id: Option<&str>) -> LiveSession {
    LiveSession {
        key: key.to_string(),
        cwd: cwd.to_string_lossy().into_owned(),
        resume_id: None,
        agent_session_id: Some(format!("agent-{key}")),
        profile_id: None,
        permission_mode: None,
        state: "ready".to_string(),
        agent_id: agent_id.map(str::to_string),
        model: None,
    }
}

fn keys(mut found: Vec<String>) -> Vec<String> {
    found.sort();
    found
}

struct Tree {
    _tmp: tempfile::TempDir,
    project: PathBuf,
    sub: PathBuf,
    sibling: PathBuf,
    elsewhere: PathBuf,
}

fn tree() -> Tree {
    let tmp = tempfile::tempdir().unwrap();
    let project = tmp.path().join("beta-project");
    let sub = project.join("sub");
    let sibling = tmp.path().join("beta-project-two");
    let elsewhere = tmp.path().join("gamma");
    for dir in [&sub, &sibling, &elsewhere] {
        std::fs::create_dir_all(dir).unwrap();
    }
    Tree {
        _tmp: tmp,
        project,
        sub,
        sibling,
        elsewhere,
    }
}

#[test]
fn provenance_goes_through_the_sidecar() {
    let t = tree();
    let log = t.elsewhere.join("calls.jsonl");
    let (host, _events) = fake_host(&[
        ("PEROUN_FAKE_PROVENANCE", "levels".to_string()),
        ("PEROUN_FAKE_LOG", log.to_string_lossy().into_owned()),
    ]);
    start(&host, &t.project);

    let answer = resolve_with(&host, &t.sub.join("..")).unwrap();
    let asked = calls(&log, "config/resolve");
    assert_eq!(asked.len(), 1, "{asked:?}");
    let sent = asked[0]["cwd"].as_str().unwrap();
    assert!(same_folder(sent, &t.project), "{sent}");
    assert!(!sent.contains(".."), "{sent}");

    let sources: Vec<&str> = answer.tiers.iter().map(|t| t.source.as_str()).collect();
    assert_eq!(sources, ["user", "project", "local"]);
    assert!(answer.tiers.iter().all(|t| t.path.is_some()));
    assert_eq!(
        answer.tiers[2].keys,
        ["env.SAMPLE_VAR", "env.ANTHROPIC_MODEL", "disableAllHooks"]
    );
    assert_eq!(answer.effective.model.as_deref(), Some("m-project"));
    assert_eq!(answer.effective.env_model.as_deref(), Some("m-env-local"));
    assert_eq!(
        answer.effective.output_style.as_deref(),
        Some("sample-style")
    );
    assert!(!answer.effective.disable_all_hooks);
    assert!(answer.error.is_none());
    host.shutdown();

    let quiet_log = t.elsewhere.join("quiet.jsonl");
    let (quiet, _events) = fake_host(&[
        ("PEROUN_FAKE_SILENT", "1".to_string()),
        ("PEROUN_FAKE_LOG", quiet_log.to_string_lossy().into_owned()),
    ]);
    start(&quiet, &t.project);
    let began = Instant::now();
    let silent = resolve_with(&quiet, &t.project);
    let waited = began.elapsed();
    assert!(silent.is_err());
    assert_eq!(calls(&quiet_log, "config/resolve").len(), 1);
    // The core waits the sidecar's 10 s limit plus 2 s.
    assert!(waited >= Duration::from_secs(11), "{waited:?}");
    assert!(waited < Duration::from_secs(60), "{waited:?}");
    quiet.shutdown();
}

#[test]
fn provenance_needs_an_absolute_folder() {
    let t = tree();
    let log = t.elsewhere.join("calls.jsonl");
    let (host, _events) = fake_host(&[("PEROUN_FAKE_LOG", log.to_string_lossy().into_owned())]);
    start(&host, &t.project);
    let answer = resolve_with(&host, Path::new("beta-project"));
    assert_eq!(answer.err().as_deref(), Some(TEXT_NOT_KNOWN));
    assert!(calls(&log, "config/resolve").is_empty());
    host.shutdown();
}

#[test]
fn sessions_reached_by_level_and_folder() {
    let t = tree();
    let sessions = vec![
        live("s-1", &t.project, None),
        live("s-2", &t.sub, None),
        live("s-3", &t.sibling, None),
        live("s-4", &t.elsewhere, None),
        live("s-5", &t.sub.join(".."), None),
    ];
    let p = Some(t.project.as_path());
    let reach = |w: &Written| keys(reached(w, &sessions));

    let user = written(
        Level::User,
        None,
        ItemKind::Settings,
        vec![Category::Permissions],
    );
    assert_eq!(reach(&user), ["s-1", "s-2", "s-3", "s-4", "s-5"]);

    let project = written(Level::Project, p, ItemKind::Settings, vec![Category::Model]);
    assert_eq!(reach(&project), ["s-1", "s-5"]);

    let local = written(Level::Local, p, ItemKind::Settings, vec![Category::Hooks]);
    assert_eq!(reach(&local), ["s-1", "s-5"]);

    let instructions = written(
        Level::Project,
        p,
        ItemKind::Instructions,
        vec![Category::Instructions],
    );
    assert_eq!(reach(&instructions), ["s-1", "s-2", "s-5"]);
    let memory = written(Level::Project, p, ItemKind::Memory, vec![Category::Memory]);
    assert_eq!(reach(&memory), ["s-1", "s-2", "s-5"]);
    let agent = written(Level::Project, p, ItemKind::Agent, vec![Category::Agents]);
    assert_eq!(reach(&agent), ["s-1", "s-2", "s-5"]);

    let managed = written(
        Level::Managed,
        None,
        ItemKind::Settings,
        vec![Category::Permissions],
    );
    assert!(reached(&managed, &sessions).is_empty());

    std::fs::create_dir(t.project.join(".git")).unwrap();
    assert_eq!(reach(&local), ["s-1", "s-2", "s-5"]);
    assert_eq!(reach(&project), ["s-1", "s-5"]);

    let counted = reach_of(&instructions, &sessions);
    assert_eq!((counted.sessions, counted.restart), (3, 3));
    assert_eq!(counted.categories, ["instructions"]);

    let now = written(
        Level::User,
        None,
        ItemKind::Settings,
        vec![Category::Permissions, Category::Hooks],
    );
    let counted = reach_of(&now, &sessions);
    assert_eq!((counted.sessions, counted.restart), (5, 0));
    assert_eq!(counted.categories, ["permissions", "hooks"]);

    let mixed = written(
        Level::User,
        None,
        ItemKind::Settings,
        vec![Category::Model, Category::StatusLine],
    );
    let counted = reach_of(&mixed, &sessions);
    assert_eq!((counted.sessions, counted.restart), (5, 5));
    assert_eq!(counted.categories, ["model", "status line"]);

    let new_only = written(Level::User, None, ItemKind::Settings, vec![Category::Model]);
    let counted = reach_of(&new_only, &sessions);
    assert_eq!((counted.sessions, counted.restart), (5, 0));

    let counted = reach_of(&managed, &sessions);
    assert_eq!((counted.sessions, counted.restart), (0, 0));
}

#[test]
fn other_agents_get_no_notice() {
    let t = tree();
    std::fs::create_dir(t.project.join(".git")).unwrap();
    let sessions = vec![
        live("s-1", &t.project, Some("fake-acp-agent")),
        live("s-2", &t.sub, Some("fake-acp-agent")),
        live("s-3", &t.project, None),
    ];
    let p = Some(t.project.as_path());
    let writes = [
        written(
            Level::User,
            None,
            ItemKind::Settings,
            vec![Category::Permissions],
        ),
        written(Level::Project, p, ItemKind::Settings, vec![Category::Model]),
        written(Level::Local, p, ItemKind::Settings, vec![Category::Hooks]),
        written(
            Level::Project,
            p,
            ItemKind::Instructions,
            vec![Category::Instructions],
        ),
    ];
    for w in &writes {
        assert_eq!(reached(w, &sessions), ["s-3"]);
        assert_eq!(reach_of(w, &sessions).sessions, 1);
    }
    let only_acp = &sessions[..2];
    for w in &writes {
        assert!(reached(w, only_acp).is_empty());
        let counted = reach_of(w, only_acp);
        assert_eq!((counted.sessions, counted.restart), (0, 0));
    }
}

#[test]
fn one_notice_per_session_per_write() {
    let t = tree();
    let (host, events) = fake_host(&[]);
    let a = start(&host, &t.project);
    let b = start(&host, &t.project);
    let live = host.list();
    let w = written(
        Level::User,
        None,
        ItemKind::Settings,
        vec![
            Category::Permissions,
            Category::Environment,
            Category::Hooks,
        ],
    );
    announce_with(&host, &live, &w);
    let want = line(TEXT_NOTICE_NOW, "permissions, environment, hooks");
    for key in [&a, &b] {
        wait_until("a notice", || !config_notices(&host, key).is_empty());
    }
    std::thread::sleep(Duration::from_millis(300));
    for key in [&a, &b] {
        assert_eq!(
            config_notices(&host, key),
            std::slice::from_ref(&want),
            "{key}"
        );
        assert_eq!(emitted_notices(&events, key, &want), 1, "{key}");
    }
    host.shutdown();
}

#[test]
fn notice_text_says_restart_or_now() {
    let t = tree();
    let (host, _events) = fake_host(&[]);
    let key = start(&host, &t.project);
    let cases = [
        (
            vec![Category::StatusLine, Category::OutputStyle],
            ItemKind::Settings,
            line(TEXT_NOTICE_RESTART, "status line, output style"),
        ),
        (
            vec![Category::Permissions],
            ItemKind::Settings,
            line(TEXT_NOTICE_NOW, "permissions"),
        ),
        (
            vec![Category::Other],
            ItemKind::Settings,
            line(TEXT_NOTICE_RESTART, "other settings"),
        ),
        (
            vec![Category::Model],
            ItemKind::Settings,
            line(TEXT_NOTICE_NEW, "model"),
        ),
        (
            vec![Category::Hooks, Category::Model],
            ItemKind::Settings,
            line(TEXT_NOTICE_NEW, "hooks, model"),
        ),
        (
            vec![Category::Environment, Category::Model, Category::Other],
            ItemKind::Settings,
            line(TEXT_NOTICE_RESTART, "environment, model, other settings"),
        ),
        (
            vec![Category::Instructions],
            ItemKind::Instructions,
            line(TEXT_NOTICE_RESTART, "instructions"),
        ),
    ];
    for (n, (categories, kind, want)) in cases.into_iter().enumerate() {
        let w = written(Level::User, None, kind, categories);
        announce_with(&host, &host.list(), &w);
        wait_until("the notice", || config_notices(&host, &key).len() > n);
        let got = config_notices(&host, &key);
        assert_eq!(got.len(), n + 1, "{got:?}");
        assert_eq!(got[n], want);
        for enum_name in [
            "StatusLine",
            "OutputStyle",
            "Other",
            "Permissions",
            "{list}",
        ] {
            assert!(!got[n].contains(enum_name), "{}", got[n]);
        }
    }
    assert!(TEXT_NOTICE_RESTART.contains("Restart the session"));
    assert!(TEXT_NOTICE_NOW.contains("this session uses it now"));
    host.shutdown();
}

#[test]
fn post_notice_reaches_history_and_webview() {
    let t = tree();
    let (host, events) = fake_host(&[]);
    let key = start(&host, &t.project);
    let text = "Fake notice for the test.";
    host.post_notice(&key, text);
    wait_until("the posted notice", || {
        notices(&host, &key).contains(&text.to_string())
    });
    std::thread::sleep(Duration::from_millis(300));
    let history = host.history(&key).unwrap();
    let recorded: Vec<&Value> = history
        .iter()
        .filter(|e| e["event"]["kind"] == "notice" && e["event"]["text"] == text)
        .collect();
    assert_eq!(recorded.len(), 1);
    assert_eq!(emitted_notices(&events, &key, text), 1);
    let emitted_seq = events
        .lock()
        .unwrap()
        .iter()
        .find(|p| p["event"]["text"] == text)
        .map(|p| p["seq"].clone())
        .unwrap();
    assert_eq!(recorded[0]["seq"], emitted_seq);

    let before = events.lock().unwrap().len();
    host.post_notice("s-404", text);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(events.lock().unwrap().len(), before);
    assert!(host.history("s-404").is_err());

    let w = written(Level::User, None, ItemKind::Settings, vec![Category::Hooks]);
    announce_with(&host, &host.list(), &w);
    let announced = line(TEXT_NOTICE_NOW, "hooks");
    wait_until("the announced notice", || {
        config_notices(&host, &key) == [announced.clone()]
    });
    assert_eq!(emitted_notices(&events, &key, &announced), 1);

    host.close(&key).unwrap();
    wait_until("closed", || {
        state_of(&host, &key).as_deref() == Some("closed")
    });
    let kept = host.history(&key).map(|h| h.len()).unwrap_or(0);
    let before = events.lock().unwrap().len();
    host.post_notice(&key, "Fake notice after close.");
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(events.lock().unwrap().len(), before);
    assert_eq!(host.history(&key).map(|h| h.len()).unwrap_or(0), kept);
    host.shutdown();
}
