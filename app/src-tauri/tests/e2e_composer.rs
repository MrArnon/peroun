//! End-to-end checks of the composer and session features against the installed agent CLI.
//! Every test is ignored: each runs the real sidecar and agent with a temporary config folder,
//! home, agent temp folder and scratch git repository, behind a refusing proxy, through a gateway
//! profile whose model service is the local scripted fake, so no model is called. Run with
//! `npm run --workspace sidecar build && cargo build -p peroun-secrets && cargo nextest run -p
//! peroun --run-ignored only --test e2e_composer`.
// The fixtures are POSIX shell commands.
#![cfg(unix)]

use std::fs;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use peroun_lib::{
    AgentHost, AttachmentKind, AttachmentStore, Consent, ConsentRequest, Emit, FileListCache,
    ForkAnswer, Profile, ProfileKind, ProfileStore, PromptInput, PtyEvent, PtyHub, RewindAnswer,
    Runs, SidecarSpec, StartRequest, Taken, git_changes_with, git_file_diff_with, mention,
};
use peroun_paths::Env;
use peroun_secrets::MemoryStore;
use serde_json::{Value, json};
use tempfile::TempDir;

const BUDGET: Duration = Duration::from_secs(90);
const FAKE_KEY: &str = "sk-peroun-e2e-fake-key";
const PROFILE: &str = "e2e-gateway";

type Events = Arc<Mutex<Vec<(String, Value)>>>;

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

fn report(check: &str, result: &str, evidence: &str) {
    println!("RESULT | {check} | {result} | {evidence}");
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn canon_or_same(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Panics unless `dir` lies inside `root` and outside the real home and agent config folders.
fn refuse_real(dir: &Path, root: &Path) {
    let candidate = canon_or_same(dir);
    assert!(
        candidate.starts_with(canon_or_same(root)),
        "refusing to run: {} is not inside the test's temporary folder",
        candidate.display()
    );
    let env = Env::current();
    for real in [
        env.home.clone(),
        env.home.join(".claude"),
        peroun_paths::claude_home(&env),
    ] {
        let real = canon_or_same(&real);
        assert!(
            !candidate.starts_with(&real),
            "refusing to run: {} is inside the real folder {}",
            candidate.display(),
            real.display()
        );
    }
}

/// A random-looking lowercase version 4 UUID, unique within the run.
fn message_id() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let mixed = nanos ^ (u128::from(std::process::id()) << 64) ^ (u128::from(n) << 96);
    let hex = format!("{mixed:032x}");
    format!(
        "{}-{}-4{}-a{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[13..16],
        &hex[17..20],
        &hex[20..32]
    )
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

/// The scripted model service, run by Node on a free port; every request lands in `log`.
struct FakeModel {
    child: Child,
    port: u16,
    log: PathBuf,
}

impl Drop for FakeModel {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl FakeModel {
    fn start(node: &Path, root: &Path) -> FakeModel {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/e2e/fake-model-service.mjs");
        let log = root.join("model-requests.jsonl");
        let mut child = Command::new(node)
            .arg(&script)
            .arg("0")
            .env("FAKE_MODEL_LOG", &log)
            .current_dir(root)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("the fake model service did not start");
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let port = line
            .trim()
            .parse()
            .expect("the fake model service printed no port");
        FakeModel { child, port, log }
    }

    /// The tool-offering message requests so far, in arrival order.
    fn requests(&self) -> Vec<Value> {
        fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter(|e| e["path"] == "/v1/messages")
            .map(|e| e["body"].clone())
            .filter(|b| b["tools"].as_array().is_some_and(|t| !t.is_empty()))
            .collect()
    }

    fn paths(&self) -> Vec<String> {
        fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .map(|e| {
                format!(
                    "{} {}",
                    e["method"].as_str().unwrap_or("?"),
                    e["path"].as_str().unwrap_or("?")
                )
            })
            .collect()
    }
}

fn blocks(message: &Value) -> Vec<Value> {
    match &message["content"] {
        Value::String(s) => vec![json!({ "type": "text", "text": s })],
        Value::Array(list) => list.clone(),
        _ => Vec::new(),
    }
}

fn all_text(request: &Value) -> String {
    let mut out = String::new();
    for m in request["messages"].as_array().into_iter().flatten() {
        for b in blocks(m) {
            if let Some(t) = b["text"].as_str() {
                out.push_str(t);
                out.push('\n');
            }
        }
    }
    out
}

/// The message of `request` with `needle` in a text block.
fn prompt_message(request: &Value, needle: &str) -> Value {
    request["messages"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|m| {
            blocks(m)
                .iter()
                .any(|b| b["text"].as_str().is_some_and(|t| t.contains(needle)))
        })
        .cloned()
        .unwrap_or_else(|| panic!("no message holds {needle}"))
}

/// The first request whose messages hold `needle` in a text block.
fn request_with(requests: &[Value], needle: &str) -> Option<Value> {
    requests
        .iter()
        .find(|r| all_text(r).contains(needle))
        .cloned()
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&u32::try_from(data.len()).unwrap().to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// A decodable RGB PNG of a synthetic gradient, its pixel data in one stored deflate block.
fn synthetic_png(width: u32, height: u32) -> Vec<u8> {
    let mut raw = Vec::new();
    for y in 0..height {
        raw.push(0);
        for x in 0..width {
            raw.extend_from_slice(&[(x * 7) as u8, (y * 11) as u8, ((x + y) * 3) as u8]);
        }
    }
    let len = u16::try_from(raw.len()).expect("keep the image within one stored block");
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in &raw {
        a = (a + u32::from(byte)) % 65521;
        b = (b + a) % 65521;
    }
    let mut zlib = vec![0x78, 0x01, 0x01];
    zlib.extend_from_slice(&len.to_le_bytes());
    zlib.extend_from_slice(&(!len).to_le_bytes());
    zlib.extend_from_slice(&raw);
    zlib.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    png_chunk(&mut out, b"IHDR", &ihdr);
    png_chunk(&mut out, b"IDAT", &zlib);
    png_chunk(&mut out, b"IEND", &[]);
    out
}

/// SHA-256 of `text` in hex, by the same Node the fake service runs on.
fn sha256_hex(node: &Path, text: &str) -> String {
    let mut child = Command::new(node)
        .args([
            "-e",
            "let d='';process.stdin.on('data',c=>d+=c).on('end',()=>process.stdout.write(\
             require('crypto').createHash('sha256').update(d).digest('hex')))",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    String::from_utf8(out.stdout).unwrap()
}

fn key_helper_binary() -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    let name = format!("peroun-key{}", std::env::consts::EXE_SUFFIX);
    exe.ancestors()
        .map(|dir| dir.join(&name))
        .find(|bin| bin.is_file())
        .expect("build the key helper first: cargo build -p peroun-secrets")
}

fn sidecar_script() -> PathBuf {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sidecar/dist/main.js");
    assert!(
        script.is_file(),
        "build the sidecar first: npm run --workspace sidecar build"
    );
    script
}

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("HOME", dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .stdout(Stdio::null())
        .status()
        .unwrap()
        .success();
    assert!(ok, "git {args:?} failed");
}

/// A scratch git repository with one commit of `README.md`, `notes/` and `dir with space/`.
fn scratch_repo(dir: &Path) -> PathBuf {
    fs::create_dir_all(dir.join("notes")).unwrap();
    fs::create_dir_all(dir.join("dir with space")).unwrap();
    fs::write(dir.join("README.md"), "# Demo repo\n\nline one\nline two\n").unwrap();
    fs::write(dir.join("notes/plan.md"), "first invented note\n").unwrap();
    fs::write(dir.join("dir with space/gamma.txt"), "gamma line\n").unwrap();
    git(dir, &["init", "-q"]);
    git(dir, &["config", "user.name", "Peroun Probe"]);
    git(dir, &["config", "user.email", "probe@example.invalid"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", "seed"]);
    fs::canonicalize(dir).unwrap()
}

enum Answer {
    Allow,
    Deny(String),
}

/// What the scripted turns may do: write or edit inside the repository, or run `sleep`.
fn judge(repo: &Path, request: &Value) -> Answer {
    let tool = request["toolName"].as_str().unwrap_or_default();
    let input = &request["input"];
    let inside = input["file_path"]
        .as_str()
        .map(Path::new)
        .is_some_and(|p| p.starts_with(repo) && !p.components().any(|c| c.as_os_str() == ".."));
    let sleep = input["command"]
        .as_str()
        .is_some_and(|c| c.starts_with("sleep ") && c[6..].chars().all(|ch| ch.is_ascii_digit()));
    match tool {
        "Write" | "Edit" | "Read" if inside => Answer::Allow,
        "Bash" if sleep => Answer::Allow,
        _ => Answer::Deny(format!("{tool} is not part of the script")),
    }
}

struct Rig {
    host: AgentHost,
    events: Events,
    claude: PathBuf,
    node: PathBuf,
    settings: Value,
    keys: Mutex<Vec<String>>,
    model: FakeModel,
    proxy: Proxy,
    repo: PathBuf,
    home: PathBuf,
    agent_tmp: PathBuf,
    root: PathBuf,
    _tmp: TempDir,
}

impl Drop for Rig {
    fn drop(&mut self) {
        for key in self.keys.lock().unwrap().iter() {
            let _ = self.host.close(key);
        }
        self.host.shutdown();
    }
}

impl Rig {
    fn new() -> Rig {
        let tmp = tempfile::Builder::new()
            .prefix("peroun-e2e-composer-")
            .tempdir()
            .unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        let dir = |name: &str| {
            let dir = root.join(name);
            fs::create_dir_all(&dir).unwrap();
            dir
        };
        let (config, home, agent_tmp) = (dir("config"), dir("home"), dir("tmp"));
        for d in [&config, &home, &agent_tmp] {
            refuse_real(d, &root);
        }
        let repo = scratch_repo(&dir("repo"));
        refuse_real(&repo, &root);

        let login = peroun_paths::with_login_path(Env::current(), Duration::from_secs(5));
        let node = peroun_paths::find_node(&login).expect("Node.js not found on the login PATH");
        let claude = peroun_paths::find_claude(&login).expect("the agent CLI was not found");
        let model = FakeModel::start(&node, &root);
        let proxy = refusing_proxy();
        let settings = gateway_settings(&root, model.port, &agent_tmp);
        let store_file = root.join("keys.json");
        fs::write(&store_file, json!({ PROFILE: FAKE_KEY }).to_string()).unwrap();

        let path = std::env::join_paths(&login.path).expect("PATH entries cannot be joined");
        let proxy_url = format!("http://127.0.0.1:{}", proxy.port);
        let mut env: Vec<(String, String)> = vec![
            ("PATH".into(), text(Path::new(&path))),
            ("HOME".into(), text(&home)),
            ("CLAUDE_CONFIG_DIR".into(), text(&config)),
            ("CLAUDE_CODE_TMPDIR".into(), text(&agent_tmp)),
            ("TMPDIR".into(), text(&agent_tmp)),
            ("PEROUN_KEY_TEST_STORE".into(), text(&store_file)),
            ("DISABLE_AUTOUPDATER".into(), "1".into()),
        ];
        let extras = isolation_extras(&root, &config, &env);
        env.extend(extras);
        for name in ["HTTPS_PROXY", "HTTP_PROXY", "https_proxy", "http_proxy"] {
            env.push((name.into(), proxy_url.clone()));
        }
        for name in ["NO_PROXY", "no_proxy"] {
            env.push((name.into(), "127.0.0.1,localhost".into()));
        }
        let spec = SidecarSpec {
            node: Some(node.clone()),
            searched: login.path.clone(),
            script: sidecar_script(),
            env,
        };
        let events: Events = Arc::default();
        let sink = Arc::clone(&events);
        let host = AgentHost::new(spec, move |name, payload| {
            if name == "agent-event" {
                let key = payload["sessionKey"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string();
                sink.lock().unwrap().push((key, payload["event"].clone()));
            }
        })
        .with_request_timeout(Duration::from_secs(45));
        Rig {
            host,
            events,
            claude,
            node,
            settings,
            keys: Mutex::new(Vec::new()),
            model,
            proxy,
            repo,
            home,
            agent_tmp,
            root,
            _tmp: tmp,
        }
    }

    fn start(&self, resume: Option<&str>) -> String {
        let req = StartRequest {
            cwd: text(&self.repo),
            resume_id: resume.map(str::to_string),
            permission_mode: Some("default".to_string()),
            profile_id: Some(PROFILE.to_string()),
            agent_id: None,
        };
        let key = self
            .host
            .start(req, &self.claude, Some(self.settings.clone()))
            .unwrap_or_else(|e| panic!("start failed: {e}"));
        self.keys.lock().unwrap().push(key.clone());
        key
    }

    /// Fails the check if anything tried the proxy, and says what the fake service saw.
    fn finish(&self, check: &str, evidence: &str) {
        std::thread::sleep(Duration::from_millis(500));
        let seen = self.proxy.seen.lock().unwrap().clone();
        assert!(
            seen.is_empty(),
            "{check}: outside connections tried: {seen:?}"
        );
        let mut paths = self.model.paths();
        paths.sort();
        paths.dedup();
        report(
            check,
            "pass",
            &format!("{evidence}; proxy attempts 0; fake service paths {paths:?}"),
        );
    }
}

/// Start settings of a gateway profile on the fake service, with the agent's temp folder there.
fn gateway_settings(root: &Path, port: u16, agent_tmp: &Path) -> Value {
    let profiles = ProfileStore::new(&root.join("profiles.json"), Box::new(MemoryStore::new()));
    profiles
        .save(
            Profile {
                id: PROFILE.into(),
                name: "Fake gateway".into(),
                kind: ProfileKind::Gateway {
                    base_url: format!("http://127.0.0.1:{port}"),
                },
                models: None,
                default_model: None,
                has_secret: false,
            },
            Some(FAKE_KEY.into()),
        )
        .unwrap();
    let mut settings = profiles
        .settings_for_start(PROFILE, &key_helper_binary())
        .unwrap()
        .expect("a gateway profile has start settings");
    // A profile drops the agent variables Peroun inherits, so the temp folder goes in here.
    settings["env"]["CLAUDE_CODE_TMPDIR"] = json!(text(agent_tmp));
    settings["model"] = json!("haiku");
    settings
}

impl Rig {
    fn next_event(&self, key: &str, cursor: &mut usize, deadline: Instant) -> Option<Value> {
        loop {
            {
                let events = self.events.lock().unwrap();
                while *cursor < events.len() {
                    let (k, e) = &events[*cursor];
                    *cursor += 1;
                    if k == key {
                        return Some(e.clone());
                    }
                }
            }
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Answers permission requests on the way, and returns the first event `want` accepts.
    fn wait_for(
        &self,
        key: &str,
        cursor: &mut usize,
        what: &str,
        want: impl Fn(&Value) -> bool,
    ) -> Value {
        let deadline = Instant::now() + BUDGET;
        while let Some(e) = self.next_event(key, cursor, deadline) {
            if e["kind"] == "permissionRequest" {
                let id = e["requestId"].as_str().unwrap_or_default().to_string();
                let response = match judge(&self.repo, &e) {
                    Answer::Allow => json!({ "kind": "permission", "decision": "allowOnce" }),
                    Answer::Deny(why) => {
                        json!({ "kind": "permission", "decision": "deny", "message": why })
                    }
                };
                self.host
                    .respond(key, &id, response)
                    .expect("respond failed");
            }
            if want(&e) {
                return e;
            }
            for bad in ["closed", "error", "promptBlocked"] {
                assert!(e["kind"] != bad, "{what}: got {e}");
            }
        }
        panic!("{what}: nothing within {BUDGET:?}");
    }

    fn turn_end(&self, key: &str, cursor: &mut usize, what: &str) -> Value {
        let end = self.wait_for(key, cursor, what, |e| e["kind"] == "turnEnd");
        assert_eq!(end["isError"], false, "{what}: the turn failed: {end}");
        end
    }

    /// Sends `text` with a fresh message id and waits for its turn to end; returns the id.
    fn send(&self, key: &str, cursor: &mut usize, text: &str) -> String {
        let id = message_id();
        let input = PromptInput {
            text: text.to_string(),
            uuid: Some(id.clone()),
            images: Vec::new(),
        };
        self.host.prompt_with(key, input).expect("prompt failed");
        self.turn_end(key, cursor, text);
        id
    }

    fn state(&self, key: &str) -> String {
        self.host
            .list()
            .into_iter()
            .find(|l| l.key == key)
            .map(|l| l.state)
            .unwrap_or_default()
    }
}

/// Records each consent request and answers it with `grant`.
struct Answering {
    grant: bool,
    seen: Mutex<Vec<ConsentRequest>>,
}

impl Answering {
    fn new(grant: bool) -> Answering {
        Answering {
            grant,
            seen: Mutex::new(Vec::new()),
        }
    }
}

impl Consent for Answering {
    fn confirm(&self, request: &ConsentRequest) -> bool {
        self.seen.lock().unwrap().push(request.clone());
        self.grant
    }

    fn confirm_saving(&self, request: &ConsentRequest, _saved: &[String]) -> bool {
        self.confirm(request)
    }
}

#[test]
#[ignore = "drives the installed agent"]
fn image_reaches_the_model_request() {
    let check = "image reaches the model request";
    let rig = Rig::new();
    let png = synthetic_png(64, 48);
    assert!(png.len() < 400 * 1024);
    let store = AttachmentStore::default();
    let key = rig.start(None);
    let added = store.add_image(&key, png.clone(), "synthetic.png").unwrap();
    let taken = store.take(&key, &[added.id]).unwrap();
    let images: Vec<_> = taken
        .into_iter()
        .map(|t| match t {
            Taken::Image {
                name,
                media_type,
                data,
            } => (name, media_type, data),
            other => panic!("not an image: {other:?}"),
        })
        .collect();
    let prompt = "describe the picture marker-img-7731";
    let mut cursor = 0;
    let input = PromptInput {
        text: prompt.to_string(),
        uuid: Some(message_id()),
        images,
    };
    rig.host.prompt_with(&key, input).expect("prompt failed");
    rig.turn_end(&key, &mut cursor, check);

    let requests = rig.model.requests();
    let request = request_with(&requests, "marker-img-7731").expect("no request held the prompt");
    let list = blocks(&prompt_message(&request, "marker-img-7731"));
    let image_at = list
        .iter()
        .position(|b| b["type"] == "image")
        .expect("no image block in the prompt");
    let text_at = list
        .iter()
        .position(|b| {
            b["text"]
                .as_str()
                .is_some_and(|t| t.contains("marker-img-7731"))
        })
        .expect("no prompt text block");
    assert!(image_at < text_at, "the image block comes after the prompt");
    let data = &list[image_at]["source"]["data"];
    let encoded = STANDARD.encode(&png);
    assert_eq!(list[image_at]["source"]["media_type"], "image/png");
    assert_eq!(data["length"], encoded.len());
    assert_eq!(data["sha256"], sha256_hex(&rig.node, &encoded));
    assert_eq!(
        (data["width"].clone(), data["height"].clone()),
        (json!(64), json!(48))
    );
    let kinds: Vec<String> = list
        .iter()
        .map(|b| b["type"].as_str().unwrap_or("?").to_string())
        .collect();
    let stray = stray_agent_temp(&rig);
    assert!(
        stray.is_empty(),
        "the agent wrote outside the scratch: {stray:?}"
    );
    rig.finish(
        check,
        &format!(
            "blocks {kinds:?}, image at {image_at} before prompt text at {text_at}; image/png 64x48, \
             base64 length {} and SHA-256 equal; agent temp copies only under the scratch ({} entries)",
            encoded.len(),
            count_files(&rig.agent_tmp)
        ),
    );
}

fn count_files(dir: &Path) -> usize {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => count_files(&e.path()),
            Ok(_) => 1,
            Err(_) => 0,
        })
        .sum()
}

/// Entries under the system temp folder's agent folder that name this test's scratch.
fn stray_agent_temp(rig: &Rig) -> Vec<PathBuf> {
    let name = rig.root.file_name().unwrap().to_string_lossy().into_owned();
    let mut hits = Vec::new();
    let Ok(entries) = fs::read_dir("/tmp") else {
        return hits;
    };
    for agent_dir in entries
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("claude-"))
    {
        for entry in fs::read_dir(agent_dir.path())
            .into_iter()
            .flatten()
            .flatten()
        {
            if entry.file_name().to_string_lossy().contains(&name) {
                hits.push(entry.path());
            }
        }
    }
    hits
}

#[test]
#[ignore = "drives the installed agent"]
fn mention_text_reaches_the_request() {
    let check = "mention text reaches the request";
    let rig = Rig::new();
    let target = rig.repo.join("notes/mention-target.md");
    fs::write(
        &target,
        "invented mention body 4417\nsecond invented line\n",
    )
    .unwrap();
    let store = AttachmentStore::default();
    let key = rig.start(None);
    let ids: Vec<String> = [target.clone(), rig.repo.join("dir with space/gamma.txt")]
        .iter()
        .map(|p| store.add_path(&key, p).unwrap().id)
        .collect();
    let mentions: Vec<String> = store
        .take(&key, &ids)
        .unwrap()
        .into_iter()
        .map(|t| match t {
            Taken::Path { kind, path } => {
                assert_eq!(kind, AttachmentKind::File);
                mention(&rig.repo, kind, &path)
            }
            other => panic!("not a path: {other:?}"),
        })
        .collect();
    // The message text as the core builds it: the typed text, a blank line, one mention a line.
    let typed = "summarise these marker-men-5520";
    let sent = format!("{typed}\n\n{}", mentions.join("\n"));
    let mut cursor = 0;
    let input = PromptInput {
        text: sent.clone(),
        uuid: Some(message_id()),
        images: Vec::new(),
    };
    rig.host.prompt_with(&key, input).expect("prompt failed");
    rig.turn_end(&key, &mut cursor, check);

    let requests = rig.model.requests();
    let request = request_with(&requests, "marker-men-5520").expect("no request held the prompt");
    let body = all_text(&request);
    for m in ["@notes/mention-target.md", "@\"dir with space/gamma.txt\""] {
        assert!(
            mentions.iter().any(|x| x == m),
            "the core wrote {mentions:?}"
        );
        assert!(body.contains(m), "the request lacks {m}");
    }
    let reminders: Vec<String> = request["messages"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(blocks)
        .filter_map(|b| b["text"].as_str().map(str::to_string))
        .filter(|t| !t.contains("marker-men-5520"))
        .collect();
    let expanded = reminders
        .iter()
        .any(|t| t.contains("invented mention body 4417"));
    let spaced = reminders.iter().any(|t| t.contains("gamma line"));
    assert!(expanded, "no block holds the mentioned file's content");
    assert!(spaced, "no block holds the quoted mention's content");
    rig.finish(
        check,
        &format!(
            "request text holds {mentions:?}; separate blocks hold both files' content \
             (\"invented mention body 4417\", \"gamma line\")"
        ),
    );
}

#[test]
#[ignore = "drives the installed agent"]
fn queued_message_runs_after_the_turn() {
    let check = "queued message runs after the turn";
    let rig = Rig::new();
    let key = rig.start(None);
    let mut cursor = 0;
    let first = PromptInput {
        text: "%%slow|3000\n%%text|first answer\nfirst marker-q1-9001".to_string(),
        uuid: Some(message_id()),
        images: Vec::new(),
    };
    rig.host.prompt_with(&key, first).expect("prompt failed");
    // The window holds a message while the session runs and sends it once the turn is over.
    let busy = rig.state(&key);
    assert_eq!(
        busy, "running",
        "the session is not running during its turn"
    );
    let held_at = rig.model.requests().len();
    rig.turn_end(&key, &mut cursor, "first turn");
    let deadline = Instant::now() + Duration::from_secs(10);
    while rig.state(&key) != "ready" && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(
        rig.state(&key),
        "ready",
        "the session did not go idle after its turn"
    );
    let queued_id = rig.send(
        &key,
        &mut cursor,
        "%%text|second answer\nqueued marker-q2-9002",
    );

    let requests = rig.model.requests();
    let first_at = requests
        .iter()
        .position(|r| all_text(r).contains("marker-q1-9001"))
        .expect("no request for the first message");
    let queued_at = requests
        .iter()
        .position(|r| all_text(r).contains("marker-q2-9002"))
        .expect("no request for the queued message");
    assert!(queued_at > first_at && queued_at >= held_at);
    let queued = &requests[queued_at];
    let answered_first =
        queued["messages"].as_array().unwrap().iter().any(|m| {
            m["role"] == "assistant" && blocks(m).iter().any(|b| b["text"] == "first answer")
        });
    assert!(
        answered_first,
        "the queued request lacks the first turn's answer"
    );
    let ended = rig
        .events
        .lock()
        .unwrap()
        .iter()
        .filter(|(k, e)| *k == key && e["kind"] == "turnEnd")
        .count();
    assert_eq!(ended, 2, "expected one turn per message");
    rig.finish(
        check,
        &format!(
            "state running during turn 1, ready after its turnEnd; queued message {queued_id} sent \
             then, its request (#{queued_at}) after the first (#{first_at}) and holding its answer; \
             2 turnEnd events"
        ),
    );
}

#[test]
#[ignore = "drives the installed agent"]
fn rewind_restores_a_scripted_edit() {
    let check = "rewind restores a scripted edit";
    let rig = Rig::new();
    let key = rig.start(None);
    let mut cursor = 0;
    let (alpha, readme) = (rig.repo.join("alpha.txt"), rig.repo.join("README.md"));
    let before = fs::read_to_string(&readme).unwrap();
    let script = format!(
        "%%write|{}|alpha v1\n%%edit|{}|line one|line ONE\n%%text|edited\nedit marker-rw-6201",
        alpha.display(),
        readme.display()
    );
    let id = rig.send(&key, &mut cursor, &script);
    assert!(alpha.is_file(), "the scripted Write did not run");
    assert_ne!(
        fs::read_to_string(&readme).unwrap(),
        before,
        "the scripted Edit did not run"
    );

    let refuse = Answering::new(false);
    let dry = rig
        .host
        .rewind_files(&key, &id, &refuse)
        .expect("rewind failed");
    assert!(
        matches!(dry, RewindAnswer::Cancelled),
        "a refused rewind answered {dry:?}"
    );
    let asked = refuse.seen.lock().unwrap().clone();
    let listed = match asked.as_slice() {
        [
            ConsentRequest::RewindFiles {
                files,
                insertions,
                deletions,
                ..
            },
        ] => (files.clone(), *insertions, *deletions),
        other => panic!("the dry run asked {other:?}"),
    };
    let mut files = listed.0.clone();
    files.sort();
    assert_eq!(
        files,
        ["README.md", "alpha.txt"],
        "the consent listed {listed:?}"
    );
    assert!(alpha.is_file(), "a cancelled rewind changed files");

    let grant = Answering::new(true);
    let real = rig
        .host
        .rewind_files(&key, &id, &grant)
        .expect("rewind failed");
    let RewindAnswer::Rewound { files_changed, .. } = &real else {
        panic!("a granted rewind answered {real:?}");
    };
    let mut rewound = files_changed.clone();
    rewound.sort();
    assert_eq!(
        rewound, files,
        "the answer names other files than the dialog"
    );
    assert!(!alpha.exists(), "alpha.txt is still there after the rewind");
    assert_eq!(
        fs::read_to_string(&readme).unwrap(),
        before,
        "README.md was not restored"
    );
    rig.finish(
        check,
        &format!(
            "dry run with a refusing consent: Cancelled, it listed {files:?} (+{} \u{2212}{}), files \
             untouched; granted: Rewound {files_changed:?}; alpha.txt gone, README.md as committed",
            listed.1, listed.2
        ),
    );
}

#[test]
#[ignore = "drives the installed agent"]
fn fork_resumes_before_the_message() {
    let check = "fork resumes before the message";
    let rig = Rig::new();
    let key = rig.start(None);
    let mut cursor = 0;
    rig.send(&key, &mut cursor, "%%text|answer one\nfirst marker-f1-3101");
    let second = rig.send(
        &key,
        &mut cursor,
        "%%text|answer two\nsecond marker-f2-3102",
    );
    let source_id = rig
        .events
        .lock()
        .unwrap()
        .iter()
        .find(|(k, e)| *k == key && e["kind"] == "ready")
        .and_then(|(_, e)| e["agentSessionId"].as_str().map(str::to_string))
        .expect("no ready event with a session id");

    let consent = Answering::new(false);
    let answer = rig
        .host
        .fork(
            &key,
            &second,
            false,
            &consent,
            &rig.claude,
            Some(rig.settings.clone()),
        )
        .expect("fork failed");
    let ForkAnswer::Forked { session, rewound } = answer else {
        panic!("fork answered {answer:?}");
    };
    assert!(rewound.is_none() && consent.seen.lock().unwrap().is_empty());
    rig.keys.lock().unwrap().push(session.key.clone());
    let fork_id = session
        .resume_id
        .clone()
        .expect("the fork has no session id");
    assert_ne!(fork_id, source_id, "the fork reuses the source's session");
    let mut fork_cursor = 0;
    rig.send(
        &session.key,
        &mut fork_cursor,
        "%%text|fork answer\nthird marker-f3-3103",
    );

    let requests = rig.model.requests();
    let first_fork = request_with(&requests, "marker-f3-3103").expect("no request from the fork");
    let seen = all_text(&first_fork);
    assert!(seen.contains("marker-f1-3101"), "the fork lost message 1");
    assert!(!seen.contains("marker-f2-3102"), "the fork kept message 2");
    rig.finish(
        check,
        &format!(
            "fork at message 2 started a new session (resumed {} chars of id, not the source's); \
             its first request holds message 1 and the new text, not message 2",
            fork_id.len()
        ),
    );
}

#[test]
#[ignore = "drives the installed agent"]
fn background_task_is_stopped() {
    let check = "background task is stopped";
    let rig = Rig::new();
    let key = rig.start(None);
    let mut cursor = 0;
    let input = PromptInput {
        text: "%%bash|sleep 30|1\n%%text|started\nbackground marker-bg-8801".to_string(),
        uuid: Some(message_id()),
        images: Vec::new(),
    };
    rig.host.prompt_with(&key, input).expect("prompt failed");
    let running = rig.wait_for(&key, &mut cursor, "task running", |e| {
        e["kind"] == "task" && e["task"]["status"] == "running"
    });
    let task = running["task"].clone();
    assert_eq!(task["kind"], "shell", "{task}");
    assert_eq!(task["backgrounded"], true, "{task}");
    let task_id = task["taskId"].as_str().expect("no task id").to_string();
    rig.turn_end(&key, &mut cursor, "the turn that started the task");

    rig.host.stop_task(&key, &task_id).expect("stopTask failed");
    let mut between = Vec::new();
    let stopped = rig.wait_for(&key, &mut cursor, "task stopped", |e| {
        e["kind"] == "task"
            && e["task"]["taskId"] == task_id.as_str()
            && e["task"]["status"] == "stopped"
    });
    for (k, e) in rig.events.lock().unwrap().iter() {
        if *k == key && e["kind"] == "task" && e["task"]["taskId"] == task_id.as_str() {
            between.push(e["task"]["status"].as_str().unwrap_or("?").to_string());
        }
    }
    assert_eq!(between.first().map(String::as_str), Some("running"));
    assert_eq!(between.last().map(String::as_str), Some("stopped"));
    let allowed = ["running", "killed", "stopped"];
    assert!(
        between.iter().all(|s| allowed.contains(&s.as_str())),
        "{between:?}"
    );
    rig.finish(
        check,
        &format!(
            "task kind shell, backgrounded, statuses {between:?}; summary {:?}",
            stopped["task"]["summary"]
        ),
    );
}

#[test]
#[ignore = "drives the installed agent"]
fn changes_list_and_diff_for_a_scratch_repo() {
    let check = "changes list and diff for a scratch repo";
    let rig = Rig::new();
    fs::write(rig.repo.join(".gitignore"), "build/\n").unwrap();
    git(&rig.repo, &["add", ".gitignore"]);
    git(&rig.repo, &["commit", "-q", "-m", "ignore build"]);
    fs::create_dir_all(rig.repo.join("build")).unwrap();
    fs::write(rig.repo.join("build/out.txt"), "generated\n").unwrap();
    let key = rig.start(None);
    let mut cursor = 0;
    let script = format!(
        "%%edit|{}|line two|line two changed\n%%write|{}|fresh file\\nsecond\n%%text|done\nchanges marker-ch-4401",
        rig.repo.join("README.md").display(),
        rig.repo.join("notes/new.md").display()
    );
    rig.send(&key, &mut cursor, &script);

    let gitbin = peroun_git::git_program(&Env::current().path).expect("git not found");
    let known = vec![rig.repo.clone()];
    let cwd = text(&rig.repo);
    let list = git_changes_with(&cwd, None, &known, &gitbin).expect("changes failed");
    assert!(list.repo);
    let find = |p: &str| list.files.iter().find(|f| f.path == p).cloned();
    let readme = find("README.md").expect("README.md is not listed");
    let added = find("notes/new.md").expect("notes/new.md is not listed");
    assert_eq!(
        (readme.additions, readme.deletions),
        (Some(1), Some(1)),
        "{readme:?}"
    );
    assert!(
        list.files.iter().all(|f| !f.path.starts_with("build/")),
        "an ignored file is listed: {:?}",
        list.files
    );
    let asked = vec!["README.md".to_string(), "build/out.txt".to_string()];
    let some = git_changes_with(&cwd, Some(asked), &known, &gitbin).expect("changes failed");
    assert_eq!(some.ignored, ["build/out.txt"], "{some:?}");
    assert_eq!(some.files.len(), 1, "{some:?}");
    let diff = git_file_diff_with(&cwd, "README.md", &known, &gitbin).expect("diff failed");
    let lines: Vec<String> = diff
        .hunks
        .iter()
        .flat_map(|h| &h.lines)
        .map(|l| format!("{:?} {}", l.op, l.text))
        .collect();
    assert!(lines.iter().any(|l| l == "Removed line two"), "{lines:?}");
    assert!(
        lines.iter().any(|l| l == "Added line two changed"),
        "{lines:?}"
    );
    let outside = git_changes_with("/", None, &known, &gitbin);
    assert!(outside.is_err(), "a folder Peroun does not know was read");
    rig.finish(
        check,
        &format!(
            "after the agent's Edit and Write: README.md {:?} +1 \u{2212}1, notes/new.md {:?}, \
             build/ not listed, asked for it is named ignored {:?}; README.md diff {lines:?}; an \
             unknown folder refused",
            readme.status, added.status, some.ignored
        ),
    );
}

#[test]
#[ignore = "drives the installed agent"]
fn git_aware_file_list() {
    let check = "git-aware file list";
    let rig = Rig::new();
    fs::write(rig.repo.join(".gitignore"), "build/\n*.log\n").unwrap();
    fs::create_dir_all(rig.repo.join("build")).unwrap();
    fs::write(rig.repo.join("build/out.txt"), "generated\n").unwrap();
    fs::write(rig.repo.join("notes/debug.log"), "ignored log\n").unwrap();
    let key = rig.start(None);
    let mut cursor = 0;
    let made = rig.repo.join("notes/agent-made.md");
    let script = format!(
        "%%write|{}|made by the script\n%%text|done\nlist marker-fl-2201",
        made.display()
    );
    rig.send(&key, &mut cursor, &script);

    let gitbin = peroun_git::git_program(&Env::current().path).expect("git not found");
    let cache = FileListCache::default();
    let list = cache
        .get_or_load(&rig.repo, Instant::now(), || {
            peroun_git::list_files(&rig.repo, &gitbin, peroun_git::DEFAULT_LIMITS)
        })
        .expect("the file list failed");
    assert!(list.repo, "the scratch repository was not read through git");
    let paths: Vec<&str> = list.entries.iter().map(|e| e.path.as_str()).collect();
    for want in [
        "README.md",
        "notes/plan.md",
        "notes/agent-made.md",
        "dir with space/gamma.txt",
    ] {
        assert!(paths.contains(&want), "{want} is missing from {paths:?}");
    }
    for unwanted in ["build/out.txt", "notes/debug.log"] {
        assert!(
            !paths.contains(&unwanted),
            "{unwanted} is listed: {paths:?}"
        );
    }
    let ranked: Vec<String> = peroun_git::rank(&list, "@agent", 5)
        .into_iter()
        .map(|e| e.path)
        .collect();
    assert_eq!(
        ranked.first().map(String::as_str),
        Some("notes/agent-made.md"),
        "{ranked:?}"
    );
    let again = cache
        .get_or_load(&rig.repo, Instant::now(), || {
            panic!("the cache read git again")
        })
        .unwrap();
    assert_eq!(again.entries.len(), list.entries.len());
    rig.finish(
        check,
        &format!(
            "{} entries through git, the agent's new file listed, build/ and *.log left out; \
             \"@agent\" ranks {ranked:?}; a second read came from the cache",
            list.entries.len()
        ),
    );
}

#[test]
#[ignore = "drives the installed agent"]
fn shell_terminal_starts_in_the_folder() {
    let check = "shell terminal starts in the folder";
    let rig = Rig::new();
    let mut vars = std::collections::HashMap::new();
    vars.insert("SHELL".to_string(), "/bin/sh".to_string());
    let env = Env {
        os: Env::current().os,
        home: rig.home.clone(),
        vars,
        path: Vec::new(),
    };
    let known = vec![rig.repo.clone()];
    let (mut spec, title) =
        peroun_lib::shell::shell_spec(&env, Some(&text(&rig.repo)), &known, 80, 24).unwrap();
    spec.env.push(("HOME".into(), text(&rig.home)));
    let output = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&output);
    let emit: Emit = Arc::new(move |event| {
        if let PtyEvent::Data { data_base64, .. } = event {
            sink.lock()
                .unwrap()
                .extend(STANDARD.decode(data_base64).unwrap());
        }
    });
    let hub = PtyHub::default();
    hub.set_command_emit(emit);
    let id = hub
        .open_command(spec, title.clone(), Runs::Shell)
        .expect("the shell did not start");
    // The window attaches with its first resize; output waits until then.
    hub.resize(&id, 80, 24).unwrap();
    hub.write(
        &id,
        &STANDARD.encode("pwd; echo home=$HOME end-$((40+2))\n"),
    )
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    let seen = loop {
        let seen = String::from_utf8_lossy(&output.lock().unwrap()).into_owned();
        if seen.contains("end-42") || Instant::now() >= deadline {
            break seen;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    hub.close(&id);
    assert!(
        seen.contains("end-42"),
        "the shell did not answer: {seen:?}"
    );
    assert!(
        seen.contains(&text(&rig.repo)),
        "pwd was not the folder: {seen:?}"
    );
    let home = format!("home={}", text(&rig.home));
    assert!(
        seen.contains(&home),
        "the shell's home is not the scratch: {seen:?}"
    );
    let refused = peroun_lib::shell::shell_spec(&env, Some(&text(&rig.root)), &known, 80, 24);
    assert!(
        refused.is_err(),
        "a folder Peroun does not know got a shell"
    );
    rig.finish(
        check,
        &format!("\"{title}\" with /bin/sh; pwd printed the scratch repository, $HOME the scratch home; an unknown folder refused"),
    );
}
