//! End-to-end checks of the extensions manager against the installed agent CLI. Every test is
//! ignored: each runs the real CLI with a fresh temporary config folder, home and scratch git
//! folder, never the user's own configuration, behind a refusing proxy, and makes no model
//! request. Run with `cargo nextest run -p peroun --run-ignored only --test e2e_extensions` after
//! `cargo build -p peroun-secrets`, with Node.js on the login PATH.

use std::fs;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use peroun_cli::command::Scope;
use peroun_lib::{
    CliRunner, Consent, ConsentRequest, CoreConfig, ExtEvent, ExtensionsCore, JobError, JobEvent,
    JobState, MarketplaceAction, MarketplaceActionRequest, McpAddRequest, McpAddServer,
    PluginAction, PluginActionRequest, SecretPair,
};
use peroun_paths::Env;
use peroun_secrets::SecretStore;
use serde_json::{Map, Value};
use tempfile::TempDir;

const SECRET: &str = "fake-token-1234";
const MARKET: &str = "demo-market";
const TOOLS: &str = "demo-tools@demo-market";
const EXTRA: &str = "demo-extra@demo-market";
// Recorded by the CLI probe with agent CLI 2.1.358 and the traffic flag.
const RECORDED_AVAILABLE_ATTEMPTS: usize = 2;
const SEVERAL_SCOPES: &str =
    "This server is set up in more than one scope. Open its details to choose which to remove.";
const NOT_INSTALLED: &str = "This plugin is not installed here";

// The crate is not a dependency of this package, so its helper is compiled in from source.
#[allow(dead_code)]
#[path = "../../../crates/peroun-test-tools/src/agent_env.rs"]
mod agent_env;

/// The isolated home variables this test does not set itself, secure storage in its config
/// folder; no made-up key, since the runs carry their own credentials.
fn isolation_extras(root: &Path, config: &Path, own: &[(String, String)]) -> Vec<(String, String)> {
    agent_env::isolated_agent_env(root)
        .into_iter()
        .filter(|(k, _)| k != agent_env::AGENT_KEY_VAR && !own.iter().any(|(o, _)| o == k))
        .map(|(k, v)| match k.as_str() {
            "CLAUDE_SECURESTORAGE_CONFIG_DIR" => (k, text(config)),
            _ => (k, v.to_string_lossy().into_owned()),
        })
        .collect()
}

#[cfg(windows)]
const HOME_VAR: &str = "USERPROFILE";
#[cfg(not(windows))]
const HOME_VAR: &str = "HOME";

fn report(check: &str, result: &str, evidence: &str) {
    println!("RESULT | {check} | {result} | {evidence}");
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn now_ms() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    u64::try_from(since.as_millis()).unwrap()
}

fn pairs(items: &[(&str, &str)]) -> Vec<SecretPair> {
    items
        .iter()
        .map(|(name, value)| SecretPair {
            name: (*name).to_string(),
            value: (*value).to_string(),
        })
        .collect()
}

fn bearer() -> String {
    format!("Bearer {SECRET}")
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/cli")
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

fn scratch_git(dir: &Path) -> PathBuf {
    for args in [
        &["init", "-q"][..],
        &["config", "user.name", "Peroun Probe"],
        &["config", "user.email", "probe@example.invalid"],
    ] {
        let ok = Command::new("git")
            .args(args)
            .current_dir(dir)
            .status()
            .unwrap()
            .success();
        assert!(ok, "git {args:?} failed");
    }
    fs::canonicalize(dir).unwrap()
}

fn canon_or_same(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Panics unless `config` lies inside `root` and outside every real agent config folder.
fn refuse_real_config(config: &Path, root: &Path) {
    let candidate = canon_or_same(config);
    assert!(
        candidate.starts_with(canon_or_same(root)),
        "refusing to run: {} is not inside the test's temporary folder",
        candidate.display()
    );
    let env = Env::current();
    for real in [peroun_paths::claude_home(&env), env.home.join(".claude")] {
        let real = canon_or_same(&real);
        assert!(
            !candidate.starts_with(&real),
            "refusing to run: {} is inside the real agent config folder {}",
            candidate.display(),
            real.display()
        );
    }
}

fn mcp_env_binary() -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    let name = format!("peroun-mcp-env{}", std::env::consts::EXE_SUFFIX);
    exe.ancestors()
        .map(|dir| dir.join(&name))
        .find(|bin| bin.is_file())
        .expect("build the helper first: cargo build -p peroun-secrets")
}

fn walk(dir: &Path, needle: &[u8], hits: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            walk(&path, needle, hits);
        } else if kind.is_file()
            && fs::read(&path).is_ok_and(|bytes| bytes.windows(needle.len()).any(|w| w == needle))
        {
            hits.push(path);
        }
    }
}

/// The file `PEROUN_KEY_TEST_STORE` names: a JSON object from entry id to the entry's text.
struct FileStore {
    file: PathBuf,
    lock: Mutex<()>,
}

impl FileStore {
    fn read(&self) -> Map<String, Value> {
        fs::read_to_string(&self.file)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    fn write(&self, map: Map<String, Value>) -> Result<(), String> {
        fs::write(&self.file, Value::Object(map).to_string()).map_err(|e| e.to_string())
    }

    fn entries(&self) -> Vec<String> {
        let _held = self.lock.lock().unwrap();
        self.read()
            .keys()
            .filter(|id| id.starts_with("mcp-"))
            .cloned()
            .collect()
    }
}

impl SecretStore for FileStore {
    fn get(&self, id: &str) -> Result<Option<String>, String> {
        let _held = self.lock.lock().unwrap();
        Ok(self
            .read()
            .get(id)
            .and_then(Value::as_str)
            .map(str::to_string))
    }

    fn set(&self, id: &str, secret: &str) -> Result<(), String> {
        let _held = self.lock.lock().unwrap();
        let mut map = self.read();
        map.insert(id.to_string(), Value::String(secret.to_string()));
        self.write(map)
    }

    fn delete(&self, id: &str) -> Result<(), String> {
        let _held = self.lock.lock().unwrap();
        let mut map = self.read();
        map.remove(id);
        self.write(map)
    }
}

struct Yes(Arc<Mutex<Vec<ConsentRequest>>>);

impl Consent for Yes {
    fn confirm(&self, request: &ConsentRequest) -> bool {
        self.0.lock().unwrap().push(request.clone());
        true
    }

    fn confirm_saving(&self, request: &ConsentRequest, _saved: &[String]) -> bool {
        self.0.lock().unwrap().push(request.clone());
        true
    }
}

/// Logs the request line of every connection it accepts and answers 403.
struct Proxy {
    port: u16,
    seen: Arc<Mutex<Vec<String>>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Proxy {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Proxy {
    fn attempts(&self) -> Vec<String> {
        // A refused connection may be logged just after the command that made it exits.
        std::thread::sleep(Duration::from_millis(500));
        self.seen.lock().unwrap().clone()
    }
}

fn read_head(stream: &mut TcpStream) -> Vec<u8> {
    let mut head = Vec::new();
    let mut buf = [0u8; 4096];
    while !head.windows(4).any(|w| w == b"\r\n\r\n") && head.len() < 64 * 1024 {
        match stream.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => head.extend_from_slice(&buf[..n]),
        }
    }
    head
}

fn refusing_proxy() -> Proxy {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen: Arc<Mutex<Vec<String>>> = Arc::default();
    let stop = Arc::new(AtomicBool::new(false));
    let (sink, halt) = (Arc::clone(&seen), Arc::clone(&stop));
    let thread = std::thread::spawn(move || {
        while !halt.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                    let head = read_head(&mut stream);
                    let head = String::from_utf8_lossy(&head);
                    let line = head.lines().next().unwrap_or("(no request line)");
                    let line = line.split('?').next().unwrap_or_default().to_string();
                    sink.lock().unwrap().push(line);
                    let _ = stream.write_all(
                        b"HTTP/1.1 403 Forbidden\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
                    );
                    let _ = stream.shutdown(std::net::Shutdown::Both);
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });
    Proxy {
        port,
        seen,
        stop,
        thread: Some(thread),
    }
}

struct Ext {
    core: ExtensionsCore,
    events: Arc<Mutex<Vec<ExtEvent>>>,
    consents: Arc<Mutex<Vec<ConsentRequest>>>,
    store: Arc<FileStore>,
    proxy: Proxy,
    running: Mutex<Vec<Child>>,
    claude: PathBuf,
    node: PathBuf,
    env: Vec<(String, String)>,
    root: PathBuf,
    config: PathBuf,
    home: PathBuf,
    data: PathBuf,
    work: PathBuf,
    folder: String,
    market: PathBuf,
    server_dir: PathBuf,
    settings: PathBuf,
    _tmp: TempDir,
}

impl Drop for Ext {
    fn drop(&mut self) {
        for child in self.running.lock().unwrap().iter_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Ext {
    fn new() -> Ext {
        let tmp = tempfile::Builder::new()
            .prefix("peroun-e2e-ext-")
            .tempdir()
            .unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        let dir = |name: &str| {
            let dir = root.join(name);
            fs::create_dir_all(&dir).unwrap();
            dir
        };
        let (config, home, data) = (dir("config"), dir("home"), dir("data"));
        refuse_real_config(&config, &root);
        let work = scratch_git(&dir("work"));
        let folder = text(&work);
        let market = root.join("market");
        copy_tree(&fixtures().join("market"), &market);
        let server_dir = root.join("servers");
        copy_tree(&fixtures().join("servers"), &server_dir);
        fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/e2e/mcp-http-server.mjs"),
            server_dir.join("mcp-http-server.mjs"),
        )
        .unwrap();
        let store_file = root.join("test-store.json");
        fs::write(&store_file, "{}").unwrap();

        let login = peroun_paths::with_login_path(Env::current(), Duration::from_secs(5));
        let claude = peroun_paths::find_claude(&login)
            .expect("the agent CLI was not found on the login PATH");
        let node = peroun_paths::find_node(&login).expect("Node.js not found on the login PATH");
        let path = std::env::join_paths(&login.path).expect("PATH entries cannot be joined");
        let proxy = refusing_proxy();
        let proxy_url = format!("http://127.0.0.1:{}", proxy.port);
        let mut env: Vec<(String, String)> = vec![
            ("PATH".into(), path.to_string_lossy().into_owned()),
            ("CLAUDE_CONFIG_DIR".into(), text(&config)),
            (HOME_VAR.into(), text(&home)),
            ("PEROUN_KEY_TEST_STORE".into(), text(&store_file)),
        ];
        let extras = isolation_extras(&root, &config, &env);
        env.extend(extras);
        for name in ["HTTPS_PROXY", "HTTP_PROXY", "https_proxy", "http_proxy"] {
            env.push((name.into(), proxy_url.clone()));
        }
        for name in ["NO_PROXY", "no_proxy"] {
            env.push((name.into(), "127.0.0.1,localhost".into()));
        }

        let events: Arc<Mutex<Vec<ExtEvent>>> = Arc::default();
        let consents: Arc<Mutex<Vec<ConsentRequest>>> = Arc::default();
        let store = Arc::new(FileStore {
            file: store_file,
            lock: Mutex::new(()),
        });
        let sink = Arc::clone(&events);
        let known = vec![work.clone()];
        let settings = data.join("extensions.json");
        let core = ExtensionsCore::new(CoreConfig {
            program: Some(claude.clone()),
            home: home.clone(),
            env_extra: env.clone(),
            runner: Arc::new(CliRunner),
            consent: Arc::new(Yes(Arc::clone(&consents))),
            known: Arc::new(move || known.clone()),
            emit: Arc::new(move |e| sink.lock().unwrap().push(e)),
            secrets: store.clone(),
            mcp_helper: mcp_env_binary(),
            settings_file: settings.clone(),
            pick_program: Arc::new(|| None),
            clock: Arc::new(now_ms),
            sessions: Arc::new(Vec::new),
        });
        Ext {
            core,
            events,
            consents,
            store,
            proxy,
            running: Mutex::new(Vec::new()),
            claude,
            node,
            env,
            root,
            config,
            home,
            data,
            work,
            folder,
            market,
            server_dir,
            settings,
            _tmp: tmp,
        }
    }

    fn here(&self, here: bool) -> Option<String> {
        here.then(|| self.folder.clone())
    }

    fn finish(&self, id: &str) -> JobEvent {
        self.core.wait_idle();
        self.events
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find_map(|e| match e {
                ExtEvent::Job(j)
                    if j.job_id == id && matches!(j.state, JobState::Done | JobState::Failed) =>
                {
                    Some(j.clone())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("job {id} did not finish"))
    }

    fn done(&self, check: &str, submitted: Result<String, JobError>) -> Value {
        let id = submitted.unwrap_or_else(|e| panic!("{check}: refused before it ran: {e:?}"));
        let job = self.finish(&id);
        assert!(
            job.state == JobState::Done,
            "{check}: {id} ended {:?} with {:?}",
            job.state,
            job.error
        );
        report(check, "done", &id);
        job.result.unwrap_or(Value::Null)
    }

    fn failed(&self, check: &str, submitted: Result<String, JobError>) -> JobError {
        let id = submitted.unwrap_or_else(|e| panic!("{check}: refused before it ran: {e:?}"));
        let job = self.finish(&id);
        assert!(
            job.state == JobState::Failed,
            "{check}: {id} ended {:?} with {:?}",
            job.state,
            job.result
        );
        let error = job.error.expect("failed without an error");
        report(check, "failed", &error.message);
        error
    }
}

impl Ext {
    fn add_market(&self) {
        let request = MarketplaceActionRequest {
            action: MarketplaceAction::Add,
            name: None,
            source: Some(text(&self.market)),
        };
        self.done("marketplace add", self.core.marketplace_action(request));
    }

    fn plugin(
        &self,
        action: PluginAction,
        id: &str,
        scope: Option<Scope>,
        here: bool,
    ) -> Result<String, JobError> {
        self.core.plugin_action(PluginActionRequest {
            action,
            id: id.to_string(),
            scope,
            folder: self.here(here),
        })
    }

    fn install(&self, id: &str, scope: Scope, here: bool) {
        let check = format!("install {id} at {}", scope.as_arg());
        let job = self.plugin(PluginAction::Install, id, Some(scope), here);
        self.done(&check, job);
    }

    fn installed(&self, check: &str, here: bool) -> Vec<Value> {
        let list = self.done(check, self.core.plugins(self.here(here).as_deref(), false));
        list["installed"].as_array().cloned().unwrap_or_default()
    }

    fn consents(&self) -> Vec<ConsentRequest> {
        self.consents.lock().unwrap().clone()
    }

    fn agent_version(&self) -> String {
        let mut cmd = Command::new(&self.claude);
        cmd.arg("--version")
            .current_dir(&self.home)
            .stdin(Stdio::null());
        for name in peroun_paths::NESTED_SESSION_VARS {
            cmd.env_remove(name);
        }
        cmd.envs(self.env.iter().map(|(k, v)| (k.as_str(), v.as_str())));
        cmd.output().map_or_else(
            |e| format!("unknown ({e})"),
            |o| String::from_utf8_lossy(&o.stdout).trim().to_string(),
        )
    }
}

fn at<'a>(rows: &'a [Value], id: &str, scope: &str) -> Option<&'a Value> {
    rows.iter().find(|r| r["id"] == id && r["scope"] == scope)
}

/// The enabled state at the narrowest scope that holds the id, as the folder sees it.
fn effective(rows: &[Value], id: &str) -> Option<bool> {
    ["local", "project", "user"]
        .iter()
        .find_map(|scope| at(rows, id, scope))
        .and_then(|row| row["enabled"].as_bool())
}

fn from_market(rows: &[Value]) -> Vec<String> {
    rows.iter()
        .filter(|r| r["marketplace"] == MARKET)
        .map(|r| format!("{} ({})", r["id"], r["scope"]))
        .collect()
}

impl Ext {
    fn log(&self, name: &str) -> PathBuf {
        self.root.join(format!("{name}.log"))
    }

    fn read_log(&self, name: &str) -> String {
        fs::read_to_string(self.log(name)).unwrap_or_default()
    }

    fn stdio_server(&self) -> McpAddServer {
        let log = text(&self.log("stdio"));
        McpAddServer::Stdio {
            command: text(&self.node),
            args: vec![text(&self.server_dir.join("stdio-server.mjs"))],
            env: pairs(&[("FAKE_LOG", log.as_str()), ("FAKE_SECRET", SECRET)]),
        }
    }

    fn http_server(url: &str) -> McpAddServer {
        McpAddServer::Http {
            url: url.to_string(),
            headers: pairs(&[("Authorization", bearer().as_str())]),
        }
    }

    /// Starts the local HTTP MCP server and returns its address.
    fn start_http(&self) -> String {
        let mut child = Command::new(&self.node)
            .arg(self.server_dir.join("mcp-http-server.mjs"))
            .arg("0")
            .env("FAKE_LOG", self.log("http"))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        self.running.lock().unwrap().push(child);
        let port: u16 = line
            .trim()
            .parse()
            .expect("the HTTP server printed no port");
        format!("http://127.0.0.1:{port}/mcp")
    }

    fn add(&self, name: &str, scope: Scope, here: bool, server: McpAddServer) {
        let check = format!("add {name} at {}", scope.as_arg());
        let request = McpAddRequest {
            name: name.to_string(),
            scope,
            folder: self.here(here),
            server,
        };
        self.done(&check, self.core.mcp_add(request));
    }

    fn listed(&self, check: &str) -> Vec<Value> {
        let result = self.done(check, self.core.mcp_list(Some(&self.folder)));
        result["servers"].as_array().cloned().unwrap_or_default()
    }

    fn records(&self) -> Vec<Value> {
        fs::read_to_string(&self.settings)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v["keychainEntries"].as_array().cloned())
            .unwrap_or_default()
    }

    /// Ids of the saved entries that the record names for `server`.
    fn saved_for(&self, server: &str) -> Vec<String> {
        let saved = self.store.entries();
        self.records()
            .iter()
            .filter(|r| r["server"] == server)
            .filter_map(|r| r["entry"].as_str().map(str::to_string))
            .filter(|entry| saved.contains(entry))
            .collect()
    }

    fn files_holding(&self, needle: &str) -> Vec<PathBuf> {
        let mut hits = Vec::new();
        for dir in [&self.config, &self.home, &self.work, &self.data] {
            walk(dir, needle.as_bytes(), &mut hits);
        }
        hits
    }
}

fn row<'a>(rows: &'a [Value], name: &str) -> Option<&'a Value> {
    rows.iter().find(|r| r["name"] == name)
}

type ReadJob<'a> = Box<dyn Fn() -> Result<String, JobError> + 'a>;

fn boxed<'a>(read: impl Fn() -> Result<String, JobError> + 'a) -> ReadJob<'a> {
    Box::new(read)
}

#[test]
#[ignore = "drives the installed agent"]
fn lists_installs_and_uninstalls_from_a_local_marketplace() {
    let x = Ext::new();
    x.add_market();
    let markets = x.done("marketplace list", x.core.marketplaces());
    assert!(
        markets
            .as_array()
            .is_some_and(|m| m.iter().any(|r| r["name"] == MARKET)),
        "{markets}"
    );
    let all = x.done("available list", x.core.plugins(None, true));
    let available = all["available"].as_array().cloned().unwrap_or_default();
    assert!(available.iter().any(|r| r["id"] == TOOLS), "{all}");

    x.install(TOOLS, Scope::User, false);
    assert_eq!(
        x.consents(),
        vec![ConsentRequest::InstallPlugin {
            id: TOOLS.to_string(),
            scope: Scope::User,
        }]
    );
    let rows = x.installed("list after install", false);
    let installed = at(&rows, TOOLS, "user").unwrap_or_else(|| panic!("not listed: {rows:?}"));
    assert_eq!(installed["enabled"], true, "{installed}");

    for (action, enabled) in [(PluginAction::Disable, false), (PluginAction::Enable, true)] {
        let check = format!("{action:?}");
        x.done(&check, x.plugin(action, TOOLS, Some(Scope::User), false));
        let rows = x.installed(&format!("list after {check}"), false);
        assert_eq!(effective(&rows, TOOLS), Some(enabled), "{rows:?}");
    }
    let turn_on = ConsentRequest::TurnOnPlugin {
        id: TOOLS.to_string(),
        scope: Some(Scope::User),
    };
    assert_eq!(
        x.consents().iter().filter(|c| **c == turn_on).count(),
        1,
        "{:?}",
        x.consents()
    );

    x.done(
        "uninstall",
        x.plugin(PluginAction::Uninstall, TOOLS, Some(Scope::User), false),
    );
    let rows = x.installed("list after uninstall", false);
    assert!(from_market(&rows).is_empty(), "{rows:?}");
    report(
        "lists_installs_and_uninstalls_from_a_local_marketplace",
        "pass",
        &format!("{} available", available.len()),
    );
}

#[test]
#[ignore = "drives the installed agent"]
fn stdio_server_receives_keychain_env() {
    let x = Ext::new();
    // Local scope: the agent starts local stdio servers even in a folder it does not trust.
    x.add("demo-stdio", Scope::Local, true, x.stdio_server());
    assert!(
        x.consents().iter().any(
            |c| matches!(c, ConsentRequest::AddProgramServer { name, .. } if name == "demo-stdio")
        ),
        "{:?}",
        x.consents()
    );
    assert_eq!(x.saved_for("demo-stdio").len(), 1, "{:?}", x.records());
    let leaks = x.files_holding(SECRET);
    assert!(leaks.is_empty(), "the value reached {leaks:?}");

    let rows = x.listed("mcp list");
    let listed = row(&rows, "demo-stdio").unwrap_or_else(|| panic!("not listed: {rows:?}"));
    let log = x.read_log("stdio");
    assert_eq!(listed["status"], "connected", "{listed}; server log: {log}");
    assert_eq!(listed["inKeychain"], true, "{listed}");
    assert!(
        log.lines()
            .any(|l| l.contains(&format!("FAKE_SECRET={SECRET}"))),
        "server log: {log}"
    );
    let leaks = x.files_holding(SECRET);
    assert!(leaks.is_empty(), "the value reached {leaks:?}");
    report("stdio_server_receives_keychain_env", "pass", "connected");
}

#[test]
#[ignore = "drives the installed agent"]
fn http_server_receives_keychain_header() {
    let x = Ext::new();
    let url = x.start_http();
    x.add("demo-http", Scope::User, false, Ext::http_server(&url));
    assert_eq!(x.saved_for("demo-http").len(), 1, "{:?}", x.records());
    let leaks = x.files_holding(SECRET);
    assert!(leaks.is_empty(), "the value reached {leaks:?}");

    let rows = x.listed("mcp list");
    let listed = row(&rows, "demo-http").unwrap_or_else(|| panic!("not listed: {rows:?}"));
    let log = x.read_log("http");
    assert_eq!(listed["status"], "connected", "{listed}; server log: {log}");
    assert!(
        log.lines()
            .any(|l| l.ends_with(&format!("Authorization={}", bearer()))),
        "server log: {log}"
    );
    let leaks = x.files_holding(SECRET);
    assert!(leaks.is_empty(), "the value reached {leaks:?}");
    report("http_server_receives_keychain_header", "pass", "connected");
}

#[test]
#[ignore = "drives the installed agent"]
fn remove_deletes_the_entry() {
    let x = Ext::new();
    let url = x.start_http();
    x.add("demo-stdio", Scope::Local, true, x.stdio_server());
    x.add("demo-http", Scope::User, false, Ext::http_server(&url));
    assert_eq!(x.store.entries().len(), 2, "{:?}", x.records());

    let folder = x.folder.clone();
    let job = x
        .core
        .mcp_remove("demo-stdio", Scope::Local, Some(&folder), true);
    x.done("remove stdio", job);
    assert!(x.saved_for("demo-stdio").is_empty(), "{:?}", x.records());
    assert_eq!(x.store.entries().len(), 1);

    let job = x.core.mcp_remove("demo-http", Scope::User, None, true);
    x.done("remove http", job);
    assert!(x.store.entries().is_empty(), "{:?}", x.store.entries());
    assert!(x.records().is_empty(), "{:?}", x.records());

    let rows = x.listed("mcp list after remove");
    assert!(row(&rows, "demo-stdio").is_none(), "{rows:?}");
    assert!(row(&rows, "demo-http").is_none(), "{rows:?}");
    report("remove_deletes_the_entry", "pass", "both entries deleted");
}

#[test]
#[ignore = "drives the installed agent"]
fn remove_without_scope_wording() {
    let x = Ext::new();
    x.add(
        "demo-once",
        Scope::User,
        false,
        Ext::http_server("http://127.0.0.1:9/mcp"),
    );
    assert_eq!(x.saved_for("demo-once").len(), 1, "{:?}", x.records());

    let result = x.done(
        "remove without a scope",
        x.core.mcp_remove("demo-once", None::<Scope>, None, true),
    );
    // The values go only when the agent's success line names the scope it removed from.
    assert!(
        x.store.entries().is_empty(),
        "values kept; the agent said: {result}"
    );
    assert!(x.records().is_empty(), "{:?}", x.records());
    report("remove_without_scope_wording", "pass", &result.to_string());
}

#[test]
#[ignore = "drives the installed agent"]
fn remove_in_several_scopes_reports_it() {
    let x = Ext::new();
    let server = || Ext::http_server("http://127.0.0.1:9/mcp");
    x.add("demo-twice", Scope::User, false, server());
    x.add("demo-twice", Scope::Local, true, server());
    let before = x.saved_for("demo-twice");
    assert_eq!(before.len(), 2, "{:?}", x.records());

    let folder = x.folder.clone();
    let job = x
        .core
        .mcp_remove("demo-twice", None::<Scope>, Some(&folder), true);
    let error = x.failed("remove without a scope", job);
    assert_eq!(error.message, SEVERAL_SCOPES);
    assert_eq!(x.saved_for("demo-twice"), before, "{:?}", x.records());
    for entry in &before {
        let value = x.store.get(entry).unwrap().unwrap_or_default();
        assert!(value.contains(SECRET), "entry {entry} lost its value");
    }
    report(
        "remove_in_several_scopes_reports_it",
        "pass",
        &error.message,
    );
}

#[test]
#[ignore = "drives the installed agent"]
fn no_outbound_connection_from_reads() {
    let x = Ext::new();
    let url = x.start_http();
    x.add_market();
    x.install(TOOLS, Scope::User, false);
    x.add("demo-stdio", Scope::Local, true, x.stdio_server());
    x.add("demo-http", Scope::User, false, Ext::http_server(&url));

    let folder = x.folder.clone();
    let here = Some(folder.as_str());
    let reads: Vec<(&str, ReadJob<'_>)> = vec![
        ("plugin list", boxed(|| x.core.plugins(None, false))),
        (
            "plugin list in the folder",
            boxed(|| x.core.plugins(here, false)),
        ),
        (
            "plugin details",
            boxed(|| x.core.plugin_details(TOOLS, None)),
        ),
        ("marketplace list", boxed(|| x.core.marketplaces())),
        ("mcp list", boxed(|| x.core.mcp_list(here))),
        (
            "mcp get stdio",
            boxed(|| x.core.mcp_get("demo-stdio", here)),
        ),
        ("mcp get http", boxed(|| x.core.mcp_get("demo-http", None))),
    ];
    let mut tried = Vec::new();
    for (check, read) in &reads {
        let before = x.proxy.attempts().len();
        x.done(check, read());
        let attempts = x.proxy.attempts();
        if attempts.len() > before {
            tried.push(format!("{check}: {:?}", &attempts[before..]));
        }
    }
    report(
        "no_outbound_connection_from_reads",
        if tried.is_empty() { "pass" } else { "fail" },
        &format!("{tried:?}"),
    );
    assert!(tried.is_empty(), "reads tried to connect: {tried:?}");
    let http_log = x.read_log("http");
    assert!(!http_log.is_empty(), "the HTTP server was never reached");
}

#[test]
#[ignore = "drives the installed agent"]
fn available_read_attempts_recorded() {
    let x = Ext::new();
    x.add_market();
    let before = x.proxy.attempts().len();
    let all = x.done("available list", x.core.plugins(None, true));
    let attempts = x.proxy.attempts();
    let new = &attempts[before..];
    let version = x.agent_version();
    report(
        "available_read_attempts_recorded",
        &format!("{} attempt(s)", new.len()),
        &format!("agent CLI {version}: {new:?}"),
    );
    assert_eq!(
        new.len(),
        RECORDED_AVAILABLE_ATTEMPTS,
        "agent CLI {version} made {new:?}; revisit the probe's record and the available-list note"
    );
    let available = all["available"].as_array().cloned().unwrap_or_default();
    assert!(available.iter().any(|r| r["id"] == TOOLS), "{all}");
}

#[test]
#[ignore = "drives the installed agent"]
fn enable_and_disable_relisted() {
    let x = Ext::new();
    x.add_market();
    x.install(TOOLS, Scope::User, false);
    for (action, enabled) in [(PluginAction::Disable, false), (PluginAction::Enable, true)] {
        let check = format!("{action:?} at the row's scope");
        x.done(&check, x.plugin(action, TOOLS, Some(Scope::User), false));
        let rows = x.installed(&format!("list after {check}"), false);
        assert_eq!(effective(&rows, TOOLS), Some(enabled), "{rows:?}");
    }
    let error = x.failed(
        "enable a plugin that is not installed",
        x.plugin(PluginAction::Enable, EXTRA, Some(Scope::User), false),
    );
    assert_eq!(error.message, NOT_INSTALLED);
    assert!(
        !x.consents()
            .iter()
            .any(|c| matches!(c, ConsentRequest::TurnOnPlugin { id, .. } if id == EXTRA)),
        "{:?}",
        x.consents()
    );
    let rows = x.installed("list after the refused enable", false);
    assert!(at(&rows, EXTRA, "user").is_none(), "{rows:?}");
}

#[test]
#[ignore = "drives the installed agent"]
fn turn_off_for_me_disables_a_project_plugin_locally() {
    let x = Ext::new();
    x.add_market();
    x.install(TOOLS, Scope::Project, true);
    let rows = x.installed("list after the project install", true);
    assert_eq!(effective(&rows, TOOLS), Some(true), "{rows:?}");

    x.done(
        "turn off for me",
        x.plugin(PluginAction::Disable, TOOLS, Some(Scope::Local), true),
    );
    let rows = x.installed("list after turning it off", true);
    report(
        "turn_off_for_me_disables_a_project_plugin_locally",
        "done",
        &format!("{rows:?}"),
    );
    assert_eq!(effective(&rows, TOOLS), Some(false), "{rows:?}");
    assert!(at(&rows, TOOLS, "project").is_some(), "{rows:?}");
}

#[test]
#[ignore = "drives the installed agent"]
fn marketplace_remove_lists_every_scope() {
    let x = Ext::new();
    x.add_market();
    x.install(TOOLS, Scope::User, false);
    x.install(TOOLS, Scope::Project, true);
    x.install(TOOLS, Scope::Local, true);
    let rows = x.installed("list before the remove", true);
    for scope in ["user", "project", "local"] {
        assert!(at(&rows, TOOLS, scope).is_some(), "{scope}: {rows:?}");
    }

    let request = MarketplaceActionRequest {
        action: MarketplaceAction::Remove,
        name: Some(MARKET.to_string()),
        source: None,
    };
    x.done("marketplace remove", x.core.marketplace_action(request));
    let asked: Vec<Vec<String>> = x
        .consents()
        .into_iter()
        .filter_map(|c| match c {
            ConsentRequest::RemoveMarketplace { name, plugins } if name == MARKET => Some(plugins),
            _ => None,
        })
        .collect();
    assert_eq!(asked.len(), 1, "{:?}", x.consents());
    let lines = &asked[0];
    report(
        "marketplace_remove_lists_every_scope",
        "asked",
        &format!("{lines:?}"),
    );
    assert_eq!(lines.len(), 3, "{lines:?}");
    let prefix = format!("{TOOLS}: ");
    assert!(lines.iter().all(|l| l.starts_with(&prefix)), "{lines:?}");
    for phrase in [
        "you, everywhere",
        "everyone in this folder",
        "you, in this folder",
    ] {
        assert!(
            lines.iter().any(|l| l.contains(phrase)),
            "{phrase}: {lines:?}"
        );
    }
    let in_folder = format!("({})", x.folder);
    assert_eq!(
        lines.iter().filter(|l| l.ends_with(&in_folder)).count(),
        2,
        "{lines:?}"
    );

    for here in [false, true] {
        let rows = x.installed("list after the remove", here);
        assert!(from_market(&rows).is_empty(), "{rows:?}");
    }
}
