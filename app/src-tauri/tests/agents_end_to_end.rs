use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use peroun_agents::resolve::{Resolved, resolve};
use peroun_agents::settings::canonical;
use peroun_agents::table::AGENT_PATHEXT;
use peroun_index::{ListQuery, Store};
use peroun_lib::agent::commands::start_request;
use peroun_lib::agents::history::{after_event_with, refresh_agent};
use peroun_lib::agents::settings::{add_custom, remove_custom_in};
use peroun_lib::agents::types::HistoryReport;
use peroun_lib::agents::{AgentConsent, AgentsState};
use peroun_lib::{AgentHost, LiveSession, SidecarSpec, StartRequest};
use serde_json::{Value, json};

type Events = Arc<Mutex<Vec<(String, Value)>>>;

const WAIT: Duration = Duration::from_secs(10);
const NOT_STARTED: &str = "The agent was not started";
const LISTED: [&str; 2] = ["fake-e2e-1", "fake-e2e-2"];

struct Fake {
    start: bool,
    program: Option<PathBuf>,
    asked: Mutex<u32>,
}

impl Fake {
    fn answering(start: bool) -> Self {
        Fake {
            start,
            program: None,
            asked: Mutex::new(0),
        }
    }

    fn picking(program: &Path) -> Self {
        Fake {
            start: false,
            program: Some(program.to_path_buf()),
            asked: Mutex::new(0),
        }
    }

    fn asked(&self) -> u32 {
        *self.asked.lock().unwrap()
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
        self.program.clone()
    }
}

fn find_node() -> PathBuf {
    let name = if cfg!(windows) { "node.exe" } else { "node" };
    let path = std::env::var_os("PATH").expect("PATH is not set; cannot locate node");
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
        .expect("node not found on PATH; install Node.js to run these tests")
}

fn pathext() -> Option<&'static OsStr> {
    cfg!(windows).then(|| OsStr::new(AGENT_PATHEXT))
}

fn no_path() -> &'static OsStr {
    OsStr::new("")
}

struct Lab {
    _tmp: tempfile::TempDir,
    root: PathBuf,
    agents: AgentsState,
    host: AgentHost,
    events: Events,
    log: PathBuf,
    index: PathBuf,
    data: PathBuf,
}

impl Lab {
    fn new() -> Lab {
        let tmp = tempfile::tempdir().unwrap();
        let root = canonical(tmp.path()).unwrap();
        let config = root.join("config");
        let data = root.join("data");
        fs::create_dir_all(&config).unwrap();
        fs::create_dir_all(&data).unwrap();
        let log = root.join("requests.jsonl");
        let spec = SidecarSpec {
            node: Some(find_node()),
            searched: vec![],
            script: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-sidecar-acp-host.mjs"),
            env: vec![
                ("FAKE_LOG".into(), log.to_string_lossy().into_owned()),
                ("FAKE_LISTED".into(), json!(LISTED).to_string()),
            ],
        };
        let events: Events = Arc::default();
        let sink = Arc::clone(&events);
        let host = AgentHost::new(spec, move |name, payload| {
            sink.lock().unwrap().push((name.to_string(), payload));
        })
        .with_request_timeout(Duration::from_secs(5));
        let index = root.join("index.db");
        Store::open(&index).unwrap();
        Lab {
            agents: AgentsState::load(config),
            _tmp: tmp,
            root,
            host,
            events,
            log,
            index,
            data,
        }
    }

    fn program(&self, name: &str) -> PathBuf {
        let bin = self.root.join("bin");
        fs::create_dir_all(&bin).unwrap();
        let file = if cfg!(windows) {
            format!("{name}.exe")
        } else {
            name.to_string()
        };
        let path = bin.join(file);
        fs::write(&path, b"#!/bin/sh\nexit 0\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        path
    }

    /// Adds a custom agent the way Settings does; it is not consented yet.
    fn custom(&self, name: &str) -> String {
        let program = self.program(name);
        let picker = Fake::picking(&program);
        let args = vec!["--fake-acp".to_string(), "two words".to_string()];
        add_custom(
            &self.agents,
            &picker,
            name.to_string(),
            args,
            no_path(),
            pathext(),
        )
        .unwrap()
        .expect("the custom agent was not added")
        .id
    }

    fn sent(&self, method: &str) -> usize {
        self.requests().iter().filter(|m| *m == method).count()
    }

    fn requests(&self) -> Vec<String> {
        fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| serde_json::from_str::<Value>(l).unwrap())
            .filter(|e| e["kind"] == "request")
            .map(|e| e["method"].as_str().unwrap_or_default().to_string())
            .collect()
    }

    fn rows(&self, agent: &str) -> Vec<String> {
        let query = ListQuery {
            repo: None,
            limit: 100,
            offset: 0,
            agent: Some(agent.to_string()),
        };
        let mut ids: Vec<String> = Store::open(&self.index)
            .unwrap()
            .list(&query)
            .unwrap()
            .into_iter()
            .map(|r| r.id)
            .collect();
        ids.sort();
        ids
    }

    fn refresh(&self, consent: &Fake, id: &str) -> Result<HistoryReport, String> {
        refresh_agent(
            &self.agents,
            &self.host,
            Some(&self.index),
            &self.data,
            consent,
            id,
            no_path(),
            pathext(),
        )
    }

    fn request(&self, id: &str) -> StartRequest {
        serde_json::from_value(json!({ "cwd": self.data.to_string_lossy(), "agentId": id }))
            .unwrap()
    }

    /// Starts a session, closes it and answers what the host lists and emitted at its close.
    fn closed(&self, key: &str) -> (LiveSession, Value) {
        wait(|| self.live(key).filter(|s| s.state == "ready").map(drop));
        self.host.close(key).unwrap();
        let event = wait(|| {
            self.events
                .lock()
                .unwrap()
                .iter()
                .find(|(name, p)| {
                    name == "agent-event"
                        && p["sessionKey"] == key
                        && p["event"]["kind"] == "closed"
                })
                .map(|(_, p)| p["event"].clone())
        });
        let live = wait(|| self.live(key).filter(|s| s.state == "closed"));
        (live, event)
    }

    fn live(&self, key: &str) -> Option<LiveSession> {
        self.host.list().into_iter().find(|s| s.key == key)
    }
}

fn wait<T>(mut f: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + WAIT;
    loop {
        if let Some(v) = f() {
            return v;
        }
        assert!(Instant::now() < end, "timed out");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn expected_rows(agent: &str) -> Vec<String> {
    LISTED.iter().map(|s| format!("acp:{agent}:{s}")).collect()
}

fn listed_report() -> HistoryReport {
    HistoryReport {
        supported: true,
        count: 2,
        truncated: false,
        dropped: 0,
    }
}

#[test]
fn refresh_needs_consent_end_to_end() {
    let lab = Lab::new();
    let id = lab.custom("fake-e2e-agent");

    let cancel = Fake::answering(false);
    assert_eq!(lab.refresh(&cancel, &id), Err(NOT_STARTED.to_string()));
    assert_eq!(cancel.asked(), 1);
    assert_eq!(lab.sent("agent/listSessions"), 0);
    assert!(lab.rows(&id).is_empty());

    let start = Fake::answering(true);
    assert_eq!(lab.refresh(&start, &id), Ok(listed_report()));
    assert_eq!(start.asked(), 1);
    assert_eq!(lab.sent("agent/listSessions"), 1);
    assert_eq!(lab.rows(&id), expected_rows(&id));
    lab.host.shutdown();
}

#[test]
fn closed_without_consent_lists_nothing() {
    let lab = Lab::new();
    let id = lab.custom("fake-e2e-agent");
    let launch = match resolve(
        &lab.agents.settings.lock().unwrap(),
        &id,
        no_path(),
        pathext(),
    ) {
        Resolved::NeedsConsent(launch) => launch,
        other => panic!("not waiting for consent: {other:?}"),
    };
    let never = Fake::answering(true);

    let key = lab.host.start_agent(lab.request(&id), &launch).unwrap();
    let (live, closed) = lab.closed(&key);
    assert_eq!(live.agent_id.as_deref(), Some(id.as_str()));
    let before = lab.requests();
    let answer = after_event_with(
        &lab.agents,
        &lab.host,
        Some(&lab.index),
        &lab.data,
        &live,
        &closed,
    );
    assert!(answer.is_none(), "{answer:?}");
    assert_eq!(lab.requests(), before);
    assert_eq!(never.asked(), 0);
    assert!(lab.rows(&id).is_empty());

    let start = Fake::answering(true);
    let key = start_request(&lab.host, &lab.agents, &start, lab.request(&id)).unwrap();
    assert_eq!(start.asked(), 1);
    let (live, closed) = lab.closed(&key);
    let answer = after_event_with(
        &lab.agents,
        &lab.host,
        Some(&lab.index),
        &lab.data,
        &live,
        &closed,
    );
    assert_eq!(answer, Some(Ok(listed_report())));
    assert_eq!(start.asked(), 1);
    assert_eq!(lab.sent("agent/listSessions"), 1);
    assert_eq!(lab.rows(&id), expected_rows(&id));
    lab.host.shutdown();
}

#[test]
fn removing_a_custom_agent_removes_its_rows() {
    let lab = Lab::new();
    let gone = lab.custom("fake-e2e-gone");
    let kept = lab.custom("fake-e2e-kept");
    let start = Fake::answering(true);
    assert_eq!(lab.refresh(&start, &gone), Ok(listed_report()));
    assert_eq!(lab.refresh(&start, &kept), Ok(listed_report()));
    assert_eq!(lab.rows(&gone), expected_rows(&gone));

    assert_eq!(
        remove_custom_in(&lab.agents, Some(&lab.index), &gone),
        Ok(())
    );

    assert!(lab.rows(&gone).is_empty());
    assert_eq!(lab.rows(&kept), expected_rows(&kept));
    let settings = lab.agents.settings.lock().unwrap();
    assert!(matches!(
        resolve(&settings, &gone, no_path(), pathext()),
        Resolved::Unknown
    ));
    drop(settings);
    lab.host.shutdown();
}
