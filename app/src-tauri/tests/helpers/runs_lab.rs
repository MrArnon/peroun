// Shared by the chat-run tests: a fake sidecar that logs each request, fake row programs in a
// temporary folder, a temporary home, search path and profile store. Nothing real runs.
#![allow(dead_code)]

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use peroun_agents::settings::AgentSettings;
use peroun_lib::agent::commands::start_request_in;
use peroun_lib::agents::{AgentConsent, AgentsState};
use peroun_lib::{
    AccountSignIn, AgentHost, Profile, ProfileKind, ProfileStore, SidecarSpec, StartRequest,
};
use peroun_paths::{Env, Os};
use peroun_secrets::MemoryStore;
use serde_json::{Value, json};

pub const WAIT: Duration = Duration::from_secs(20);
pub const ROWS: [&str; 4] = ["codex-acp", "copilot", "gemini", "kimi"];
pub const FAKE_CLAUDE: &str = "/opt/tools/fake-claude";
pub const OWNER_KEY: &str = "sk-FAKE-owner-0000";
pub const OWNER_GH: &str = "FAKE-owner-gh";

pub const NO_SYSTEM: &str = "This agent has no account connection on this system";
pub const DELETED: &str = "This session's connection was deleted";
pub const DEFAULT_ONLY: &str = "Only the default agent uses connection profiles";
pub const OTHER_AGENT: &str = "This connection is for another agent";
pub const SIGN_IN_HERE: &str = "Sign in to this connection in Settings, under Connections";
pub const NOT_SAFE: &str = "This connection's settings file could not be made safe";

pub fn find_node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join(if cfg!(windows) { "node.exe" } else { "node" }))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

pub fn host_os() -> Os {
    if cfg!(target_os = "macos") {
        Os::Macos
    } else if cfg!(windows) {
        Os::Windows
    } else {
        Os::Linux
    }
}

// Windows keeps the path as given: its canonical form starts with `\\?\`, which is not plain.
pub fn plain(path: &Path) -> PathBuf {
    if cfg!(windows) {
        path.to_path_buf()
    } else {
        fs::canonicalize(path).unwrap()
    }
}

pub fn same(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn write_program(path: &Path) {
    fs::write(
        path,
        "#!/bin/sh\necho fake agent program, never run\nexit 0\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

fn make_private(dir: &Path) {
    fs::create_dir_all(dir).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).unwrap();
    }
}

struct AllowAll;

impl AgentConsent for AllowAll {
    fn ask_start(&self, _command: &str, _program: &Path, _launch: &Path) -> bool {
        true
    }

    fn ask_add(&self, _command_line: &str, _editing: bool, _secret_warning: bool) -> bool {
        false
    }

    fn pick_program(&self) -> Option<PathBuf> {
        None
    }
}

pub struct Lab {
    pub host: AgentHost,
    pub agents: AgentsState,
    pub store: ProfileStore,
    pub path: OsString,
    pub root: PathBuf,
    pub log: PathBuf,
    pub programs: HashMap<&'static str, PathBuf>,
    _dir: tempfile::TempDir,
}

fn owner_env(home: &Path) -> Env {
    let mut vars = HashMap::new();
    vars.insert("OPENAI_API_KEY".to_string(), OWNER_KEY.to_string());
    vars.insert("GH_TOKEN".to_string(), OWNER_GH.to_string());
    vars.insert("PEROUN_FAKE_OWNER".to_string(), "1".to_string());
    if cfg!(windows) {
        for name in ["SystemRoot", "SYSTEMROOT", "windir"] {
            if let Ok(value) = std::env::var(name) {
                vars.insert(name.to_string(), value);
            }
        }
    }
    Env {
        os: host_os(),
        home: home.to_path_buf(),
        vars,
        path: Vec::new(),
    }
}

impl Lab {
    pub fn new() -> Lab {
        let dir = tempfile::tempdir().unwrap();
        let root = plain(dir.path());
        let log = root.join("requests.jsonl");
        let home = root.join("home");
        let bin = root.join("bin");
        let app = root.join("app");
        let config = root.join("agents-config");
        for d in [&home, &bin, &app, &config] {
            fs::create_dir_all(d).unwrap();
        }
        let mut settings = AgentSettings::default();
        let mut programs = HashMap::new();
        for id in ROWS {
            let name = peroun_agents::table::row(id).unwrap().programs[0];
            let file = if cfg!(windows) {
                format!("{name}.exe")
            } else {
                name.to_string()
            };
            let program = bin.join(file);
            write_program(&program);
            settings.chosen.insert(id.to_string(), program.clone());
            settings.consent(&program).unwrap();
            programs.insert(id, program);
        }
        let spec = SidecarSpec {
            node: Some(find_node()),
            searched: vec![],
            script: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-sidecar-acp-host.mjs"),
            env: vec![("FAKE_LOG".to_string(), log.to_string_lossy().into_owned())],
        };
        let host = AgentHost::new(spec, |_, _| {})
            .with_request_timeout(Duration::from_secs(10))
            .with_env(owner_env(&home));
        let agents = AgentsState {
            folder: config,
            settings: Mutex::new(settings),
            notice: Mutex::new(None),
        };
        let store = ProfileStore::new(&app.join("profiles.json"), Box::new(MemoryStore::new()));
        Lab {
            host,
            agents,
            store,
            path: std::env::join_paths([&bin]).unwrap(),
            root,
            log,
            programs,
            _dir: dir,
        }
    }

    pub fn folder_of(&self, id: &str) -> PathBuf {
        self.root.join("app").join("accounts").join(id)
    }

    // An agent connection, its folder private as `save` leaves it.
    pub fn agent_connection(&self, id: &str, agent: &str) -> PathBuf {
        let profile = Profile {
            id: id.into(),
            name: format!("Fake {agent} connection"),
            kind: ProfileKind::AgentAccount {
                agent: agent.into(),
            },
            models: None,
            default_model: None,
            has_secret: false,
        };
        self.store.save(profile, None).unwrap();
        let folder = self.folder_of(id);
        make_private(&folder);
        folder
    }

    pub fn subscription(&self, id: &str) -> PathBuf {
        let profile = Profile {
            id: id.into(),
            name: "Fake subscription".into(),
            kind: ProfileKind::Account {
                sign_in: AccountSignIn::Subscription,
            },
            models: None,
            default_model: None,
            has_secret: false,
        };
        self.store.save(profile, None).unwrap();
        self.store.config_dir_for(id).expect("its folder")
    }

    pub fn helper(&self) -> PathBuf {
        let h = self.root.join("peroun-key");
        fs::write(&h, "").unwrap();
        h
    }

    pub fn work(&self) -> PathBuf {
        let w = self.root.join("work");
        fs::create_dir_all(&w).unwrap();
        w
    }
}

pub fn request(
    cwd: &Path,
    agent: Option<&str>,
    profile: Option<&str>,
    resume: Option<&str>,
) -> StartRequest {
    let mut body = json!({ "cwd": cwd.to_string_lossy() });
    if let Some(a) = agent {
        body["agentId"] = json!(a);
    }
    if let Some(p) = profile {
        body["profileId"] = json!(p);
    }
    if let Some(r) = resume {
        body["resumeId"] = json!(r);
    }
    serde_json::from_value(body).unwrap()
}

pub fn wait_for<T>(limit: Duration, mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + limit;
    while Instant::now() < end {
        if let Some(v) = f() {
            return Some(v);
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    f()
}

impl Lab {
    // A start of another agent through the app's path, on the temporary search path.
    pub fn start(&self, agent: &str, profile: Option<&str>) -> Result<String, String> {
        self.start_with(agent, profile, None, Some(&self.store))
    }

    pub fn start_with(
        &self,
        agent: &str,
        profile: Option<&str>,
        resume: Option<&str>,
        store: Option<&ProfileStore>,
    ) -> Result<String, String> {
        let req = request(&self.work(), Some(agent), profile, resume);
        start_request_in(&self.host, &self.agents, store, &AllowAll, req, &self.path)
    }

    // The default agent's start on one of its own connections, as the app passes its settings.
    pub fn start_default(&self, profile: &str) -> String {
        let settings = self
            .store
            .settings_for_start(profile, &self.helper())
            .unwrap();
        let req = request(&self.work(), None, Some(profile), None);
        self.host
            .start(req, Path::new(FAKE_CLAUDE), settings)
            .unwrap()
    }

    pub fn sent(&self, method: &str) -> Vec<Value> {
        fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| serde_json::from_str::<Value>(l).unwrap())
            .filter(|e| e["kind"] == "request" && e["method"] == method)
            .map(|e| e["params"].clone())
            .collect()
    }

    pub fn start_of(&self, key: &str) -> Value {
        let found = wait_for(WAIT, || {
            self.sent("session/start")
                .into_iter()
                .find(|p| p["sessionKey"] == key)
        });
        let mut params = found.unwrap_or_else(|| panic!("no session/start for {key}"));
        // The host sends a connection's keys inside `agent`; read them at the start's top.
        if let Some(agent) = params.get("agent").cloned() {
            for name in CONNECTION_KEYS {
                if let Some(value) = agent.get(name) {
                    assert!(params.get(name).is_none(), "{name} sent twice: {params}");
                    params[name] = value.clone();
                }
            }
        }
        params
    }

    pub fn ready<S: AsRef<str>>(&self, keys: &[S]) -> bool {
        wait_for(WAIT, || {
            let live = self.host.list();
            keys.iter()
                .all(|k| {
                    live.iter()
                        .any(|s| s.key == k.as_ref() && s.state == "ready")
                })
                .then_some(())
        })
        .is_some()
    }
}

// The four keys a connection adds to a start; none is there for a start in the owner's setup.
pub const CONNECTION_KEYS: [&str; 4] = ["env", "unset", "unsetPrefixes", "connection"];

// The default agent's start names its own `connection` at the top, where it has no `agent`.
pub fn carries_none(params: &Value) -> bool {
    let default_own = |k: &str| k == "connection" && params.get("agent").is_none();
    CONNECTION_KEYS
        .iter()
        .all(|k| (params.get(*k).is_none() || default_own(k)) && params["agent"].get(*k).is_none())
}

pub fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("not a list: {value}"))
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

pub fn plain_clear_env(row_id: &str) -> Vec<&'static str> {
    let spec = peroun_agents::table::row(row_id).unwrap().account.unwrap();
    spec.clear_env
        .iter()
        .copied()
        .filter(|n| !n.ends_with('*'))
        .collect()
}
