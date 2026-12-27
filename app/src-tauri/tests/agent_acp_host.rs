use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use peroun_agents::resolve::{Launch, Resolved, resolve};
use peroun_agents::settings::{AgentSettings, CustomAgent};
use peroun_lib::agent::acp::{
    MAX_ACP_HISTORY_BYTES, MAX_AUTH_METHOD_ID_CHARS, MAX_CONFIG_ID_CHARS, MAX_MODE_OR_VALUE_CHARS,
    end_agent_tree, may_end,
};
use peroun_lib::agent::commands::start_request;
use peroun_lib::agent::host::AgentPid;
use peroun_lib::agents::consent::command_line;
use peroun_lib::agents::settings::ensure_consent;
use peroun_lib::agents::{AgentConsent, AgentsState};
use peroun_lib::{AgentHost, SidecarSpec, StartRequest};
use serde_json::{Value, json};

type Events = Arc<Mutex<Vec<(String, Value)>>>;

const WAIT: Duration = Duration::from_secs(10);
const CLAUDE: &str = "/opt/tools/claude";
const BIG_TEXT: usize = 4096;

fn find_node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join(if cfg!(windows) { "node.exe" } else { "node" }))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

fn script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-sidecar-acp-host.mjs")
}

struct Lab {
    host: AgentHost,
    events: Events,
    big_events: Arc<Mutex<usize>>,
    log: PathBuf,
    dir: tempfile::TempDir,
}

fn lab_with(env: &[(&str, &str)], timeout: Duration) -> Lab {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("requests.jsonl");
    let mut vars = vec![("FAKE_LOG".to_string(), log.to_string_lossy().into_owned())];
    vars.extend(env.iter().map(|(k, v)| (k.to_string(), v.to_string())));
    let spec = SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: script(),
        env: vars,
    };
    let events: Events = Arc::default();
    let big_events = Arc::new(Mutex::new(0));
    let (sink, big) = (Arc::clone(&events), Arc::clone(&big_events));
    let host = AgentHost::new(spec, move |name, payload| {
        let text = payload["event"]["text"].as_str().map_or(0, str::len);
        if text > BIG_TEXT {
            *big.lock().unwrap() += 1;
        } else {
            sink.lock().unwrap().push((name.to_string(), payload));
        }
    })
    .with_request_timeout(timeout);
    Lab {
        host,
        events,
        big_events,
        log,
        dir,
    }
}

fn lab() -> Lab {
    lab_with(&[], Duration::from_secs(5))
}

impl Lab {
    fn entries(&self) -> Vec<Value> {
        fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    fn sent(&self, method: &str) -> Vec<Value> {
        self.entries()
            .into_iter()
            .filter(|e| e["kind"] == "request" && e["method"] == method)
            .map(|e| e["params"].clone())
            .collect()
    }

    fn work(&self, name: &str) -> PathBuf {
        let path = self.dir.path().join(name);
        fs::create_dir_all(&path).unwrap();
        plain(&path)
    }

    fn program(&self) -> PathBuf {
        let bin = self.work("bin");
        let program = bin.join(if cfg!(windows) {
            "fake-agent.exe"
        } else {
            "fake-agent"
        });
        if !program.exists() {
            write_program(&program);
        }
        program
    }

    fn emitted(&self, key: &str) -> Vec<Value> {
        self.events
            .lock()
            .unwrap()
            .iter()
            .filter(|(name, p)| name == "agent-event" && p["sessionKey"] == key)
            .map(|(_, p)| p["event"].clone())
            .collect()
    }

    fn wait_notice(&self, key: &str, text: &str) {
        let seen = wait_for(Duration::from_secs(60), || {
            self.emitted(key)
                .iter()
                .any(|e| e["kind"] == "notice" && e["text"] == text)
                .then_some(())
        });
        assert!(seen.is_some(), "no notice {text:?} for {key}");
    }

    fn wait_state(&self, key: &str, want: &str) {
        let reached = wait_for(WAIT, || {
            self.host
                .list()
                .iter()
                .any(|s| s.key == key && s.state == want)
                .then_some(())
        });
        assert!(reached.is_some(), "{key} never reached {want}");
    }

    fn start_acp(&self, cwd: &Path) -> String {
        let key = self
            .host
            .start_agent(
                request(cwd, json!({ "agentId": "custom-1" })),
                &launch(&self.program()),
            )
            .unwrap();
        self.wait_state(&key, "ready");
        key
    }

    fn start_default(&self, cwd: &Path) -> String {
        let key = self
            .host
            .start(request(cwd, json!({})), Path::new(CLAUDE), None)
            .unwrap();
        self.wait_state(&key, "ready");
        key
    }
}

// Windows keeps the path as given: its canonical form starts with `\\?\`, which is not plain.
fn plain(path: &Path) -> PathBuf {
    if cfg!(windows) {
        path.to_path_buf()
    } else {
        fs::canonicalize(path).unwrap()
    }
}

fn write_program(path: &Path) {
    fs::write(path, "#!/bin/sh\nexit 0\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

fn args() -> Vec<String> {
    vec!["--fake-acp".to_string(), "two words".to_string()]
}

fn launch(program: &Path) -> Launch {
    Launch {
        agent_id: "custom-1".to_string(),
        name: "Fake agent".to_string(),
        program: program.to_path_buf(),
        args: args(),
    }
}

fn agent_json(program: &Path) -> Value {
    json!({ "program": program.to_string_lossy(), "args": args(), "name": "Fake agent" })
}

fn request(cwd: &Path, extra: Value) -> StartRequest {
    let mut body = json!({ "cwd": cwd.to_string_lossy() });
    for (k, v) in extra.as_object().unwrap() {
        body[k] = v.clone();
    }
    serde_json::from_value(body).unwrap()
}

fn wait_for<T>(limit: Duration, mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + limit;
    while Instant::now() < end {
        if let Some(v) = f() {
            return Some(v);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    f()
}

#[derive(Default)]
struct FakeConsent {
    start: Mutex<bool>,
    asked: Mutex<Vec<(String, PathBuf, PathBuf)>>,
}

impl FakeConsent {
    fn answering(start: bool) -> Self {
        let consent = FakeConsent::default();
        *consent.start.lock().unwrap() = start;
        consent
    }

    fn asked(&self) -> Vec<(String, PathBuf, PathBuf)> {
        self.asked.lock().unwrap().clone()
    }
}

impl AgentConsent for FakeConsent {
    fn ask_start(&self, command: &str, program: &Path, launch: &Path) -> bool {
        let call = (
            command.to_string(),
            program.to_path_buf(),
            launch.to_path_buf(),
        );
        self.asked.lock().unwrap().push(call);
        *self.start.lock().unwrap()
    }

    fn ask_add(&self, _command_line: &str, _editing: bool, _secret_warning: bool) -> bool {
        false
    }

    fn pick_program(&self) -> Option<PathBuf> {
        None
    }
}

fn custom(program: &Path, consented: bool) -> AgentSettings {
    let mut settings = AgentSettings {
        custom: vec![CustomAgent {
            id: "custom-1".to_string(),
            name: "Fake agent".to_string(),
            program: program.to_path_buf(),
            args: args(),
        }],
        next_custom: 1,
        consented: BTreeSet::new(),
        ..AgentSettings::default()
    };
    if consented {
        settings.consent(program).unwrap();
    }
    settings
}

fn agents_state(folder: &Path, settings: AgentSettings) -> AgentsState {
    AgentsState {
        folder: folder.to_path_buf(),
        settings: Mutex::new(settings),
        notice: Mutex::new(None),
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

// A process the test owns, in its own group on Unix, with the start time a sidecar would report.
fn sleeper() -> (Child, u64) {
    let started = now_ms();
    #[cfg(unix)]
    let child = {
        use std::os::unix::process::CommandExt;
        Command::new("sleep")
            .arg("300")
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .unwrap()
    };
    #[cfg(windows)]
    let child = Command::new(find_node())
        .args(["-e", "setInterval(() => {}, 1000)"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    (child, started)
}

fn gone_within(child: &mut Child, limit: Duration) -> bool {
    wait_for(limit, || child.try_wait().unwrap().map(|_| ())).is_some()
}

fn end(mut child: Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn processes_env(list: &[(u32, u64)]) -> String {
    let items: Vec<Value> = list
        .iter()
        .map(|(pid, start)| json!({ "pid": pid, "startMs": start }))
        .collect();
    Value::Array(items).to_string()
}

#[cfg(unix)]
fn own_group() -> u32 {
    let out = Command::new("ps")
        .args(["-o", "pgid=", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().parse().unwrap()
}

#[cfg(windows)]
fn own_group() -> u32 {
    0
}

#[test]
fn start_with_an_agent_sends_its_launch() {
    let lab = lab();
    let cwd = lab.work("work");
    let key = lab.start_acp(&cwd);
    let program = lab.program();

    let starts = lab.sent("session/start");
    assert_eq!(starts.len(), 1, "{starts:?}");
    assert_eq!(
        starts[0],
        json!({
            "sessionKey": key,
            "cwd": cwd.to_string_lossy(),
            "agent": agent_json(&program),
        })
    );
    for absent in ["claudePath", "settings", "env", "stripAuthEnv"] {
        assert!(
            starts[0].get(absent).is_none(),
            "{absent} sent: {}",
            starts[0]
        );
    }
    let live = lab.host.list();
    assert_eq!(live.len(), 1);
    assert_eq!(live[0].agent_id.as_deref(), Some("custom-1"));
    assert_eq!(
        live[0].agent_session_id.as_deref(),
        Some(format!("fake-acp-{key}").as_str())
    );
    lab.host.shutdown();
}

#[test]
fn no_agent_starts_without_consent() {
    let lab = lab();
    let cwd = lab.work("work");
    let program = lab.program();
    let folder = lab.work("config");
    let agents = agents_state(&folder, custom(&program, false));
    let req = || request(&cwd, json!({ "agentId": "custom-1" }));

    let cancel = FakeConsent::answering(false);
    let err = start_request(&lab.host, &agents, &cancel, req()).unwrap_err();
    assert_eq!(err, "The agent was not started");
    let asked = cancel.asked();
    assert_eq!(asked.len(), 1, "{asked:?}");
    let (command, recorded, launched) = &asked[0];
    assert_eq!(command, &command_line(&program, &args()));
    assert_eq!(
        fs::canonicalize(recorded).unwrap(),
        fs::canonicalize(&program).unwrap()
    );
    assert_eq!(launched, &program);
    assert!(lab.sent("session/start").is_empty());
    assert!(lab.host.list().is_empty());
    assert!(!agents.settings.lock().unwrap().is_consented(&program));

    let start = FakeConsent::answering(true);
    let key = start_request(&lab.host, &agents, &start, req()).unwrap();
    assert_eq!(start.asked().len(), 1);
    assert!(agents.settings.lock().unwrap().is_consented(&program));
    let (saved, _) = AgentSettings::load(&folder).unwrap();
    assert!(saved.is_consented(&program), "consent was not saved");
    lab.wait_state(&key, "ready");
    let starts = lab.sent("session/start");
    assert_eq!(starts.len(), 1);
    assert_eq!(starts[0]["agent"], agent_json(&program));

    let again = FakeConsent::answering(false);
    start_request(&lab.host, &agents, &again, req()).unwrap();
    assert!(again.asked().is_empty(), "asked again after consent");
    lab.host.shutdown();
}

// The id and hint of a row whose program this computer lacks.
fn missing_row() -> Option<(&'static str, &'static str)> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let pathext = cfg!(windows).then(|| std::ffi::OsStr::new(peroun_agents::table::AGENT_PATHEXT));
    peroun_agents::rows::rows()
        .iter()
        .find(|row| peroun_agents::table::find(row, &path, pathext).is_none())
        .map(|row| (row.id, row.hint))
}

#[test]
fn unknown_missing_or_refused_agents_say_so() {
    let lab = lab();
    let cwd = lab.work("work");
    let folder = lab.work("config");
    let consent = FakeConsent::answering(true);
    let start = |agents: &AgentsState, id: &str| {
        start_request(
            &lab.host,
            agents,
            &consent,
            request(&cwd, json!({ "agentId": id })),
        )
    };

    let none = agents_state(&folder, AgentSettings::default());
    assert_eq!(
        start(&none, "fake-unknown-agent").unwrap_err(),
        "Unknown agent"
    );

    match missing_row() {
        Some((id, hint)) => assert_eq!(
            start(&none, id).unwrap_err(),
            format!("The agent program was not found; install it with {hint}")
        ),
        None => eprintln!("every agent row is installed here; the hint case was not checked"),
    }

    let gone = lab.dir.path().join("gone").join("fake-agent");
    let missing = agents_state(&folder, custom(&gone, false));
    assert_eq!(
        start(&missing, "custom-1").unwrap_err(),
        "The agent program was not found"
    );

    let hidden = lab.work("bin").join("fake\u{202E}tnega");
    write_program(&hidden);
    let refused = agents_state(&folder, custom(&hidden, false));
    assert_eq!(
        start(&refused, "custom-1").unwrap_err(),
        "This program's path holds hidden characters"
    );

    assert!(consent.asked().is_empty(), "{:?}", consent.asked());
    assert!(lab.sent("session/start").is_empty());
    assert!(lab.host.list().is_empty());
    lab.host.shutdown();
}

#[test]
fn agents_take_no_profile_or_permission_mode() {
    let lab = lab();
    let cwd = lab.work("work");
    let program = lab.program();
    let agents = agents_state(&lab.work("config"), custom(&program, true));
    let consent = FakeConsent::answering(true);
    let start = |extra: Value| {
        let mut body = json!({ "agentId": "custom-1" });
        for (k, v) in extra.as_object().unwrap() {
            body[k] = v.clone();
        }
        start_request(&lab.host, &agents, &consent, request(&cwd, body))
    };

    assert_eq!(
        start(json!({ "profileId": "fake-profile-1" })).unwrap_err(),
        "Only the default agent uses connection profiles"
    );
    assert_eq!(
        start(json!({ "permissionMode": "plan" })).unwrap_err(),
        "This agent uses its own modes"
    );
    assert!(lab.sent("session/start").is_empty());
    assert!(lab.host.list().is_empty());

    let key = start(json!({ "profileId": "inherit" })).unwrap();
    lab.wait_state(&key, "ready");
    assert_eq!(lab.sent("session/start").len(), 1);
    lab.host.shutdown();
}

#[test]
fn live_sessions_carry_their_agent() {
    let lab = lab();
    let cwd = lab.work("work");
    let acp = lab.start_acp(&cwd);
    let default = lab.start_default(&cwd);
    let listed: Vec<Value> = lab
        .host
        .list()
        .iter()
        .map(|s| serde_json::to_value(s).unwrap())
        .collect();
    let of = |key: &str| listed.iter().find(|s| s["key"] == key).unwrap().clone();
    assert_eq!(of(&acp)["agentId"], "custom-1");
    let row = of(&default);
    assert!(row.get("agentId").is_some(), "{row}");
    assert_eq!(row["agentId"], Value::Null);
    lab.host.shutdown();
}

#[test]
fn acp_resume_ids_use_the_protocol_pattern() {
    let lab = lab();
    let cwd = lab.work("work");
    let program = lab.program();
    let acp = |id: &str| {
        let req = request(&cwd, json!({ "agentId": "custom-1", "resumeId": id }));
        lab.host.start_agent(req, &launch(&program))
    };
    let default = |id: &str| {
        let req = request(&cwd, json!({ "resumeId": id }));
        lab.host.start(req, Path::new(CLAUDE), None)
    };

    let key = acp("a.b:c-1").unwrap();
    lab.wait_state(&key, "ready");
    let sent = lab.sent("session/start");
    assert_eq!(sent.last().unwrap()["resumeId"], "a.b:c-1");
    let longest = format!("a{}", "b".repeat(127));
    acp(&longest).unwrap();

    let err = default("a.b:c-1").unwrap_err();
    assert!(err.contains("invalid session id"), "{err}");
    let too_long = "a".repeat(129);
    for bad in ["-x", too_long.as_str()] {
        let err = acp(bad).unwrap_err();
        assert!(err.contains("invalid session id"), "acp {bad}: {err}");
        let err = default(bad).unwrap_err();
        assert!(err.contains("invalid session id"), "default {bad}: {err}");
    }
    assert_eq!(lab.sent("session/start").len(), 2);
    lab.host.shutdown();
}

#[test]
fn network_folders_are_refused() {
    let lab = lab();
    let program = lab.program();
    for cwd in [r"\\host\share", r"\\?\UNC\host\x", "//host/x"] {
        let req = request(Path::new(cwd), json!({ "agentId": "custom-1" }));
        let err = lab.host.start_agent(req, &launch(&program)).unwrap_err();
        assert_eq!(err, "This folder is not on this computer", "{cwd}");
    }
    assert!(lab.sent("session/start").is_empty());
    assert!(lab.host.list().is_empty());
    lab.host.shutdown();
}

#[test]
fn acp_requests_have_their_own_time_outs() {
    // Five times the first figures: the base time-out also bounds the sidecar's own start, which
    // a Windows runner can take over 300 ms for.
    let delays = json!({
        "session/start": 1750,
        "agent/describe": 1750,
        "agent/listSessions": 3250,
        "session/setAgentMode": 7500,
    })
    .to_string();
    let lab = lab_with(&[("FAKE_DELAYS", &delays)], Duration::from_millis(1500));
    let cwd = lab.work("work");
    let program = lab.program();

    let req = request(&cwd, json!({ "agentId": "custom-1" }));
    let key = lab.host.start_agent(req, &launch(&program)).unwrap();
    lab.wait_state(&key, "ready");
    let described = lab.host.describe_agent(&launch(&program), &cwd).unwrap();
    assert_eq!(described["agent"]["name"], "Fake agent");
    let listed = lab
        .host
        .list_agent_sessions(&launch(&program), &cwd)
        .unwrap();
    assert_eq!(listed["sessions"][0]["sessionId"], "fake-listed-1");

    let started = Instant::now();
    let err = lab.host.set_agent_mode(&key, "fake-mode").unwrap_err();
    assert!(err.contains("timed out"), "{err}");
    assert!(started.elapsed() < WAIT, "{:?}", started.elapsed());
    lab.host.shutdown();
}

#[test]
fn agent_mode_config_and_sign_in_reach_the_sidecar() {
    let lab = lab();
    let cwd = lab.work("work");
    let key = lab.start_acp(&cwd);

    lab.host.set_agent_mode(&key, "fake-mode").unwrap();
    lab.host
        .set_config(&key, "fake-config", &json!("fake-value"))
        .unwrap();
    lab.host
        .set_config(&key, "fake-switch", &json!(true))
        .unwrap();
    lab.host.authenticate(&key, "fake-method").unwrap();
    assert_eq!(
        lab.sent("session/setAgentMode"),
        vec![json!({ "sessionKey": key, "modeId": "fake-mode" })]
    );
    assert_eq!(
        lab.sent("session/setConfig"),
        vec![
            json!({ "sessionKey": key, "configId": "fake-config", "value": "fake-value" }),
            json!({ "sessionKey": key, "configId": "fake-switch", "value": true }),
        ]
    );
    assert_eq!(
        lab.sent("session/authenticate"),
        vec![json!({ "sessionKey": key, "methodId": "fake-method" })]
    );

    let default = lab.start_default(&cwd);
    let refusal = "This session's agent has no such setting";
    assert_eq!(
        lab.host.set_agent_mode(&default, "fake-mode").unwrap_err(),
        refusal
    );
    assert_eq!(
        lab.host
            .set_config(&default, "fake-config", &json!("fake-value"))
            .unwrap_err(),
        refusal
    );
    assert_eq!(
        lab.host.authenticate(&default, "fake-method").unwrap_err(),
        refusal
    );
    assert_eq!(lab.sent("session/setAgentMode").len(), 1);
    assert_eq!(lab.sent("session/setConfig").len(), 2);
    assert_eq!(lab.sent("session/authenticate").len(), 1);
    lab.host.shutdown();
}

fn set_mode(mode: &str) -> Value {
    json!({ "type": "setMode", "mode": mode, "destination": "session" })
}

fn of_kind(events: &[Value], kind: &str) -> Vec<Value> {
    events
        .iter()
        .filter(|e| e["kind"] == kind)
        .cloned()
        .collect()
}

fn history_events(lab: &Lab, key: &str) -> Vec<Value> {
    lab.host
        .history(key)
        .unwrap()
        .iter()
        .map(|e| e["event"].clone())
        .collect()
}

#[test]
fn mode_filter_applies_to_the_default_agent_only() {
    let lab = lab();
    let cwd = lab.work("work");
    let default = lab.start_default(&cwd);
    lab.host.prompt(&default, "modes").unwrap();
    lab.wait_notice(&default, "modes done");
    for events in [lab.emitted(&default), history_events(&lab, &default)] {
        let requests = of_kind(&events, "permissionRequest");
        assert_eq!(requests.len(), 1, "{events:?}");
        assert_eq!(requests[0]["suggestions"], json!([set_mode("plan")]));
    }

    let acp = lab.start_acp(&cwd);
    lab.host.prompt(&acp, "modes").unwrap();
    lab.wait_notice(&acp, "modes done");
    let modes = json!({
        "kind": "agentModes",
        "current": "bypassPermissions",
        "configId": null,
        "modes": [
            { "id": "bypassPermissions", "name": "Fake bypass", "description": null },
            { "id": "fake-yolo", "name": "Fake yolo", "description": "fake" },
        ],
    });
    for events in [lab.emitted(&acp), history_events(&lab, &acp)] {
        assert_eq!(
            of_kind(&events, "modeChanged"),
            vec![json!({ "kind": "modeChanged", "mode": "bypassPermissions" })]
        );
        assert_eq!(of_kind(&events, "agentModes"), vec![modes.clone()]);
    }
    lab.host.shutdown();
}

// The indexes of the burst's notices a history kept, in order.
fn burst_kept(history: &[Value]) -> Vec<usize> {
    history
        .iter()
        .filter_map(|e| e["event"]["text"].as_str())
        .filter_map(|t| t.strip_prefix("burst-"))
        .map(|t| t[..3].parse().unwrap())
        .collect()
}

fn burst(lab: &Lab, key: &str) -> Vec<Value> {
    lab.host.prompt(key, "burst").unwrap();
    lab.wait_notice(key, "burst done");
    lab.host.history(key).unwrap()
}

#[test]
fn acp_history_is_capped_in_bytes() {
    const MIB: usize = 1024 * 1024;
    let lab = lab();
    let cwd = lab.work("work");

    let acp = lab.start_acp(&cwd);
    let history = burst(&lab, &acp);
    let bytes: usize = history
        .iter()
        .map(|e| serde_json::to_vec(e).unwrap().len())
        .sum();
    assert!(bytes <= MAX_ACP_HISTORY_BYTES, "{bytes} B kept");
    assert!(
        bytes + MIB > MAX_ACP_HISTORY_BYTES,
        "room for another event: {bytes} B"
    );
    let kept = burst_kept(&history);
    assert!(!kept.is_empty() && kept.len() < 100, "{} kept", kept.len());
    let newest: Vec<usize> = (100 - kept.len()..100).collect();
    assert_eq!(kept, newest, "not the newest");
    let last = &history.last().unwrap()["event"];
    assert_eq!(last["kind"], "turnEnd");
    assert_eq!(
        *lab.big_events.lock().unwrap(),
        100,
        "every event is still emitted"
    );

    let default = lab.start_default(&cwd);
    let history = burst(&lab, &default);
    let kept = burst_kept(&history);
    assert!(!kept.is_empty());
    let newest: Vec<usize> = (100 - kept.len()..100).collect();
    assert_eq!(
        kept, newest,
        "the default history drops the oldest first, as before"
    );
    lab.host.shutdown();
}

#[test]
fn agent_process_notifications_are_kept_not_forwarded() {
    let (first, first_ms) = sleeper();
    let (second, second_ms) = sleeper();
    let list = processes_env(&[(first.id(), first_ms), (second.id(), second_ms)]);
    let lab = lab_with(&[("FAKE_PROCESSES", &list)], Duration::from_secs(5));
    let cwd = lab.work("work");
    let default = lab.start_default(&cwd);
    let acp = lab.start_acp(&cwd);
    lab.host.prompt(&acp, "process").unwrap();
    lab.wait_notice(&acp, "process done");

    assert_eq!(
        lab.host.agent_pids(),
        vec![AgentPid {
            pid: second.id(),
            start_ms: second_ms,
        }]
    );
    let leaked = |v: &Value| {
        let text = v.to_string();
        text.contains("startMs") || text.contains("agent/process")
    };
    let emitted = lab.events.lock().unwrap().clone();
    assert!(!emitted.is_empty());
    for (name, payload) in &emitted {
        assert!(!leaked(payload), "{name} emitted {payload}");
    }
    for key in [&default, &acp] {
        for entry in lab.host.history(key).unwrap() {
            assert!(!leaked(&entry), "{key} history holds {entry}");
        }
    }
    lab.host.shutdown();
    end(first);
    end(second);
}

#[test]
fn agent_trees_end_with_the_sidecar() {
    let (mut agent, started) = sleeper();
    let list = processes_env(&[(agent.id(), started)]);
    let env = [
        ("FAKE_PROCESSES", list.as_str()),
        ("FAKE_REPORT_AT_START", "1"),
    ];
    let lab = lab_with(&env, Duration::from_secs(5));
    let key = lab.start_acp(&lab.work("work"));
    let recorded = wait_for(WAIT, || {
        lab.host
            .agent_pids()
            .iter()
            .any(|p| p.pid == agent.id())
            .then_some(())
    });
    assert!(recorded.is_some(), "the pid was never recorded");
    assert!(agent.try_wait().unwrap().is_none());

    let _ = lab.host.prompt(&key, "exit");
    // On Windows the pid guard reads start times through PowerShell before the tree ends.
    let gone = gone_within(&mut agent, Duration::from_secs(10));
    lab.host.shutdown();
    end(agent);
    assert!(gone, "the agent outlived the sidecar");
}

#[test]
fn agent_trees_end_at_quit() {
    let (mut agent, started) = sleeper();
    let list = processes_env(&[(agent.id(), started)]);
    let env = [
        ("FAKE_PROCESSES", list.as_str()),
        ("FAKE_REPORT_AT_START", "1"),
    ];
    let lab = lab_with(&env, Duration::from_secs(5));
    lab.start_acp(&lab.work("work"));
    let recorded = wait_for(WAIT, || {
        lab.host
            .agent_pids()
            .iter()
            .any(|p| p.pid == agent.id())
            .then_some(())
    });
    assert!(recorded.is_some(), "the pid was never recorded");

    lab.host.shutdown();
    let gone = gone_within(&mut agent, Duration::from_secs(10));
    end(agent);
    assert!(gone, "the agent outlived the app");
}

#[test]
fn pid_guards_hold() {
    let own = std::process::id();
    let group = own_group();
    assert!(!may_end(0, own, group));
    assert!(!may_end(1, own, group));
    assert!(!may_end(own, own, group));
    if cfg!(unix) {
        assert!(!may_end(group, own, group));
    }

    let (mut agent, started) = sleeper();
    assert!(may_end(agent.id(), own, group));
    for start_ms in [started - 10_000, started + 10_000] {
        let entry = AgentPid {
            pid: agent.id(),
            start_ms,
        };
        assert!(!end_agent_tree(entry), "ended a process started 10 s away");
    }
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        agent.try_wait().unwrap().is_none(),
        "the skipped process was ended"
    );

    let entry = AgentPid {
        pid: agent.id(),
        start_ms: started,
    };
    assert!(end_agent_tree(entry));
    let gone = gone_within(&mut agent, Duration::from_secs(2));
    end(agent);
    assert!(gone);
}

fn description() -> Value {
    json!({
        "agent": { "name": "Fake agent", "version": "0.0.0-fake" },
        "features": ["images", "listSessions"],
        "authMethods": [
            { "id": "fake-method", "name": "Fake sign-in", "description": null, "terminal": false },
        ],
        "extra": { "nested": [1, "two", null, true] },
    })
}

fn methods(lab: &Lab) -> Vec<String> {
    lab.entries()
        .iter()
        .filter(|e| e["kind"] == "request")
        .map(|e| e["method"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn describe_needs_consent() {
    let lab = lab();
    let program = lab.program();
    let data = lab.work("data");
    let agents = agents_state(&lab.work("config"), custom(&program, false));
    let path = std::env::var_os("PATH").unwrap_or_default();
    let resolved = resolve(&agents.settings.lock().unwrap(), "custom-1", &path, None);
    let launch = match resolved {
        Resolved::NeedsConsent(launch) => launch,
        other => panic!("not waiting for consent: {other:?}"),
    };

    let cancel = FakeConsent::answering(false);
    let err = ensure_consent(&agents, &launch, &cancel).unwrap_err();
    assert_eq!(err, "The agent was not started");
    assert_eq!(cancel.asked().len(), 1);
    assert!(lab.sent("agent/describe").is_empty());

    let start = FakeConsent::answering(true);
    ensure_consent(&agents, &launch, &start).unwrap();
    assert_eq!(start.asked().len(), 1);
    let answer = lab.host.describe_agent(&launch, &data).unwrap();
    assert_eq!(answer, description());
    assert_eq!(
        lab.sent("agent/describe"),
        vec![json!({ "agent": agent_json(&program), "cwd": data.to_string_lossy() })]
    );
    let sent = methods(&lab);
    assert_eq!(
        sent.last().map(String::as_str),
        Some("agent/describe"),
        "{sent:?}"
    );
    assert!(!sent.iter().any(|m| m == "session/start"), "{sent:?}");
    lab.host.shutdown();
}

#[test]
fn listing_goes_through_the_host() {
    let lab = lab();
    let program = lab.program();
    let cwd = lab.work("data");
    let answer = lab
        .host
        .list_agent_sessions(&launch(&program), &cwd)
        .unwrap();
    let folder = cwd.to_string_lossy();
    assert_eq!(
        answer,
        json!({
            "sessions": [{
                "sessionId": "fake-listed-1",
                "cwd": folder,
                "title": "Fake listed session",
                "updatedMs": 1,
            }],
            "truncated": false,
            "dropped": 0,
        })
    );
    assert_eq!(
        lab.sent("agent/listSessions"),
        vec![json!({ "agent": agent_json(&program), "cwd": folder })]
    );
    assert!(lab.host.list().is_empty());
    lab.host.shutdown();
}

#[test]
fn default_agent_start_is_unchanged() {
    const FIRST: &str = "11111111-1111-4111-8111-111111111111";
    const SECOND: &str = "22222222-2222-4222-8222-222222222222";
    let lab = lab();
    let cwd = lab.work("work");
    let start = |resume: &str| {
        let req = request(
            &cwd,
            json!({ "resumeId": resume, "permissionMode": "plan" }),
        );
        let key = lab.host.start(req, Path::new(CLAUDE), None).unwrap();
        lab.wait_state(&key, "ready");
        key
    };
    let first = start(FIRST);
    lab.start_acp(&cwd);
    let second = start(SECOND);

    let starts = lab.sent("session/start");
    assert_eq!(starts.len(), 3);
    let (a, b) = (starts[0].clone(), starts[2].clone());
    for (params, key, resume) in [(&a, &first, FIRST), (&b, &second, SECOND)] {
        assert_eq!(params["sessionKey"], key.as_str());
        assert_eq!(params["cwd"], json!(cwd.to_string_lossy()));
        assert_eq!(params["claudePath"], CLAUDE);
        assert_eq!(params["resumeId"], resume);
        assert_eq!(params["permissionMode"], "plan");
        assert!(params.get("agent").is_none(), "{params}");
        assert!(params.get("agentId").is_none(), "{params}");
    }
    let rest = |mut v: Value| {
        let map = v.as_object_mut().unwrap();
        map.remove("sessionKey");
        map.remove("resumeId");
        v
    };
    assert_eq!(
        rest(a),
        rest(b),
        "an agent session changed the next default start"
    );
    let live = lab.host.list();
    let default = live.iter().find(|s| s.key == first).unwrap();
    assert_eq!(default.agent_id, None);
    lab.host.shutdown();
}

const LOADER_CHILD: &str = "PEROUN_FAKE_LOADER_CHILD";

#[test]
fn the_sidecar_gets_no_loader_variables() {
    if std::env::var_os(LOADER_CHILD).is_none() {
        let name = "the_sidecar_gets_no_loader_variables";
        let out = Command::new(std::env::current_exe().unwrap())
            .args([name, "--exact", "--nocapture", "--test-threads=1"])
            .env(LOADER_CHILD, "1")
            .env("NODE_OPTIONS", "--no-warnings")
            .output()
            .unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.status.success(), "{text}");
        assert!(text.contains("1 passed"), "{text}");
        return;
    }
    assert_eq!(
        std::env::var("NODE_OPTIONS").as_deref(),
        Ok("--no-warnings")
    );
    let lab = lab_with(&[("NODE_OPTIONS", "--no-warnings")], Duration::from_secs(5));
    lab.start_acp(&lab.work("work"));
    let env = lab
        .entries()
        .into_iter()
        .find(|e| e["kind"] == "env")
        .unwrap();
    let vars = env["vars"].as_object().unwrap();
    let named = |name: &str| vars.iter().find(|(k, _)| k.eq_ignore_ascii_case(name));
    assert!(named("NODE_OPTIONS").is_none(), "{vars:?}");
    assert_eq!(
        named("PEROUN_AGENT_ENV_NODE_OPTIONS").map(|(_, v)| v.clone()),
        Some(json!("--no-warnings"))
    );
    lab.host.shutdown();
}

#[test]
fn sidecar_spec_debug_shows_names_only() {
    let spec = SidecarSpec {
        node: Some(PathBuf::from("/opt/fake/node")),
        searched: vec![PathBuf::from("/opt/fake/bin")],
        script: PathBuf::from("/opt/fake/sidecar.mjs"),
        env: vec![("ALPHA_TOKEN".to_string(), "secret-token-x".to_string())],
    };
    let shown = format!("{spec:?}");
    assert!(shown.contains("ALPHA_TOKEN"), "{shown}");
    assert!(!shown.contains("secret-token-x"), "{shown}");
    for part in ["/opt/fake/node", "/opt/fake/bin", "/opt/fake/sidecar.mjs"] {
        assert!(shown.contains(part), "{part} missing: {shown}");
    }
}

#[test]
fn setting_lengths_are_checked() {
    let lab = lab();
    let key = lab.start_acp(&lab.work("work"));
    let word = |c: char, n: usize| c.to_string().repeat(n);
    let refused = |result: Result<(), String>, what: &str| {
        let err = result.unwrap_err();
        assert!(err.contains("invalid params"), "{what}: {err}");
    };

    let mode = word('m', MAX_MODE_OR_VALUE_CHARS);
    lab.host.set_agent_mode(&key, &mode).unwrap();
    refused(
        lab.host
            .set_agent_mode(&key, &word('m', MAX_MODE_OR_VALUE_CHARS + 1)),
        "mode id",
    );

    let config = word('c', MAX_CONFIG_ID_CHARS);
    lab.host
        .set_config(&key, &config, &json!("fake-value"))
        .unwrap();
    let long_config = word('c', MAX_CONFIG_ID_CHARS + 1);
    refused(
        lab.host
            .set_config(&key, &long_config, &json!("fake-value")),
        "config id",
    );

    let value = word('v', MAX_MODE_OR_VALUE_CHARS);
    lab.host
        .set_config(&key, "fake-config", &json!(value))
        .unwrap();
    let long_value = json!(word('v', MAX_MODE_OR_VALUE_CHARS + 1));
    refused(
        lab.host.set_config(&key, "fake-config", &long_value),
        "value",
    );

    let method = word('a', MAX_AUTH_METHOD_ID_CHARS);
    lab.host.authenticate(&key, &method).unwrap();
    refused(
        lab.host
            .authenticate(&key, &word('a', MAX_AUTH_METHOD_ID_CHARS + 1)),
        "method id",
    );

    assert_eq!(
        lab.sent("session/setAgentMode"),
        vec![json!({ "sessionKey": key, "modeId": mode })]
    );
    assert_eq!(
        lab.sent("session/setConfig"),
        vec![
            json!({ "sessionKey": key, "configId": config, "value": "fake-value" }),
            json!({ "sessionKey": key, "configId": "fake-config", "value": value }),
        ]
    );
    assert_eq!(
        lab.sent("session/authenticate"),
        vec![json!({ "sessionKey": key, "methodId": method })]
    );
    lab.host.shutdown();
}
