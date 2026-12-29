//! Plan limits end to end: the real sidecar and the installed agent CLI on the inherited
//! connection, under a temporary home and config folder, with a made-up subscription token and
//! the local fake model service sending a recorded limit header set. Ignored: run with
//! `npm run --workspace sidecar build && cargo nextest run -p peroun --run-ignored only --test
//! plan_limits_end_to_end`.
// The agent CLI is started through POSIX paths.
#![cfg(unix)]

use std::fs;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use peroun_lib::{AgentHost, PromptInput, SidecarSpec, StartRequest};
use peroun_paths::Env;
use serde_json::{Value, json};

const BUDGET: Duration = Duration::from_secs(90);
const FAKE_TOKEN: &str = "FAKE_OAUTH_sample_0000";
const PROMPT: &str = "%%text|limits seen";

type Events = Arc<Mutex<Vec<(String, Value)>>>;

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn canon_or_same(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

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

fn now_ms() -> u64 {
    u64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap()
}

fn message_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let hex = format!("{:032x}", nanos ^ (u128::from(std::process::id()) << 64));
    format!(
        "{}-{}-4{}-a{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[13..16],
        &hex[17..20],
        &hex[20..32]
    )
}

/// Records the request line of every connection it accepts and answers 403.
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
                    sink.lock()
                        .unwrap()
                        .push(line.split('?').next().unwrap_or_default().to_string());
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
    fn start(node: &Path, root: &Path, headers: &Path) -> FakeModel {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/e2e/fake-model-service.mjs");
        let log = root.join("model-requests.jsonl");
        let mut child = Command::new(node)
            .arg(&script)
            .arg("0")
            .env("FAKE_MODEL_LOG", &log)
            .env("FAKE_MODEL_HEADERS", headers)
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

    fn entries(&self) -> Vec<Value> {
        fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .collect()
    }
}

/// The `first` header set of the recorded fixtures, written alone to `root`.
fn first_header_set(root: &Path) -> PathBuf {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/release-1-1/limits/headers.json");
    let sets: Value = serde_json::from_str(&fs::read_to_string(fixture).unwrap()).unwrap();
    let first = sets["first"].clone();
    assert_eq!(first["http"], 200);
    let path = root.join("headers-first.json");
    fs::write(&path, first.to_string()).unwrap();
    path
}

fn sidecar_script() -> PathBuf {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sidecar/dist/main.js");
    assert!(
        script.is_file(),
        "build the sidecar first: npm run --workspace sidecar build"
    );
    script
}

fn session_events(events: &Events, key: &str) -> Vec<Value> {
    events
        .lock()
        .unwrap()
        .iter()
        .filter(|(k, _)| k == key)
        .map(|(_, e)| e.clone())
        .collect()
}

fn wait_until(events: &Events, key: &str, what: &str, done: impl Fn(&[Value]) -> bool) {
    let deadline = Instant::now() + BUDGET;
    loop {
        let seen = session_events(events, key);
        if done(seen.as_slice()) {
            return;
        }
        for e in &seen {
            for bad in ["closed", "error", "promptBlocked"] {
                assert!(e["kind"] != bad, "{what}: got {e}");
            }
        }
        assert!(
            Instant::now() < deadline,
            "{what}: nothing within {BUDGET:?}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn window<'a>(limits: &'a [Value], name: &str) -> &'a Value {
    limits
        .iter()
        .find(|l| l["window"] == name)
        .unwrap_or_else(|| panic!("no {name} limit in {limits:?}"))
}

#[test]
#[ignore = "drives the installed agent"]
fn plan_limits_reach_the_session_after_its_first_reply() {
    let tmp = tempfile::Builder::new()
        .prefix("peroun-e2e-plan-limits-")
        .tempdir()
        .unwrap();
    let root = fs::canonicalize(tmp.path()).unwrap();
    let dir = |name: &str| {
        let dir = root.join(name);
        fs::create_dir_all(&dir).unwrap();
        refuse_real(&dir, &root);
        dir
    };
    let (config, home, agent_tmp, work) = (dir("config"), dir("home"), dir("tmp"), dir("work"));
    let (xdg_config, xdg_data, xdg_state) = (dir("xdg-config"), dir("xdg-data"), dir("xdg-state"));
    let (appdata, local_appdata, secure) = (dir("appdata"), dir("local-appdata"), dir("secure"));

    let login = peroun_paths::with_login_path(Env::current(), Duration::from_secs(5));
    let node = peroun_paths::find_node(&login).expect("Node.js not found on the login PATH");
    let claude = peroun_paths::find_claude(&login).expect("the agent CLI was not found");
    let model = FakeModel::start(&node, &root, &first_header_set(&root));
    let proxy = refusing_proxy();

    let path = std::env::join_paths(&login.path).expect("PATH entries cannot be joined");
    let proxy_url = format!("http://127.0.0.1:{}", proxy.port);
    let mut env: Vec<(String, String)> = vec![
        ("PATH".into(), text(Path::new(&path))),
        ("HOME".into(), text(&home)),
        ("USERPROFILE".into(), text(&home)),
        ("CLAUDE_CONFIG_DIR".into(), text(&config)),
        ("CLAUDE_SECURESTORAGE_CONFIG_DIR".into(), text(&secure)),
        ("XDG_CONFIG_HOME".into(), text(&xdg_config)),
        ("XDG_DATA_HOME".into(), text(&xdg_data)),
        ("XDG_STATE_HOME".into(), text(&xdg_state)),
        ("APPDATA".into(), text(&appdata)),
        ("LOCALAPPDATA".into(), text(&local_appdata)),
        ("CLAUDE_CODE_TMPDIR".into(), text(&agent_tmp)),
        ("TMPDIR".into(), text(&agent_tmp)),
        (
            "ANTHROPIC_BASE_URL".into(),
            format!("http://127.0.0.1:{}", model.port),
        ),
        ("CLAUDE_CODE_OAUTH_TOKEN".into(), FAKE_TOKEN.into()),
        ("DISABLE_AUTOUPDATER".into(), "1".into()),
        ("DISABLE_TELEMETRY".into(), "1".into()),
        ("DISABLE_ERROR_REPORTING".into(), "1".into()),
        (
            "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC".into(),
            "1".into(),
        ),
    ];
    // Never a key: under one the agent sends no limit events.
    for name in [
        "ANTHROPIC_API_KEY",
        "ANTHROPIC_AUTH_TOKEN",
        "CLAUDE_CODE_USE_BEDROCK",
        "CLAUDE_CODE_USE_VERTEX",
        "CLAUDE_CODE_USE_FOUNDRY",
    ] {
        env.push((name.into(), String::new()));
    }
    for name in ["HTTPS_PROXY", "HTTP_PROXY", "https_proxy", "http_proxy"] {
        env.push((name.into(), proxy_url.clone()));
    }
    for name in ["NO_PROXY", "no_proxy"] {
        env.push((name.into(), "127.0.0.1,localhost".into()));
    }

    let events: Events = Arc::default();
    let sink = Arc::clone(&events);
    let host = AgentHost::new(
        SidecarSpec {
            node: Some(node.clone()),
            searched: login.path.clone(),
            script: sidecar_script(),
            env,
        },
        move |name, payload| {
            if name == "agent-event" {
                let key = payload["sessionKey"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string();
                sink.lock().unwrap().push((key, payload["event"].clone()));
            }
        },
    )
    .with_request_timeout(Duration::from_secs(45));

    let key = host
        .start(
            StartRequest {
                cwd: text(&work),
                resume_id: None,
                permission_mode: Some("default".to_string()),
                profile_id: None,
                agent_id: None,
            },
            &claude,
            None,
        )
        .unwrap_or_else(|e| panic!("start failed: {e}"));

    std::thread::sleep(Duration::from_secs(2));
    let before = session_events(&events, &key);
    assert!(
        before.iter().all(|e| e["kind"] != "planLimits"),
        "limits before any reply: {before:?}"
    );

    let sent_at = now_ms();
    host.prompt_with(
        &key,
        PromptInput {
            text: PROMPT.to_string(),
            uuid: Some(message_id()),
            images: Vec::new(),
        },
    )
    .expect("prompt failed");
    wait_until(&events, &key, "the first reply", |seen| {
        ["turnEnd", "planLimits", "planAccess"]
            .iter()
            .all(|kind| seen.iter().any(|e| e["kind"] == *kind))
    });
    let all = session_events(&events, &key);
    let access = all.iter().find(|e| e["kind"] == "planAccess").unwrap();
    assert_eq!(access["access"], "plan", "{access}");
    let end = all.iter().find(|e| e["kind"] == "turnEnd").unwrap();
    assert_eq!(end["isError"], false, "the turn failed: {end}");

    let limits_event = all.iter().find(|e| e["kind"] == "planLimits").unwrap();
    let limits = limits_event["limits"].as_array().unwrap().clone();
    assert_eq!(limits.len(), 2, "{limits:?}");
    let five = window(&limits, "fiveHour");
    assert_eq!(
        (
            &five["label"],
            &five["usedPercent"],
            &five["status"],
            &five["resetsAt"]
        ),
        (
            &Value::Null,
            &json!(38),
            &json!("allowed"),
            &json!(1_800_010_800)
        ),
        "{five}"
    );
    let week = window(&limits, "sevenDay");
    assert_eq!(
        (
            &week["label"],
            &week["usedPercent"],
            &week["status"],
            &week["resetsAt"]
        ),
        (
            &Value::Null,
            &json!(12),
            &json!("allowed"),
            &json!(1_800_345_600)
        ),
        "{week}"
    );
    for l in &limits {
        let seen_at = l["seenAt"].as_u64().unwrap_or_default();
        assert!(
            (sent_at..=now_ms()).contains(&seen_at),
            "seenAt {seen_at} is not the sidecar's clock after the prompt"
        );
    }

    let _ = host.close(&key);
    host.shutdown();
    std::thread::sleep(Duration::from_millis(500));

    let entries = model.entries();
    let paths: Vec<String> = entries
        .iter()
        .map(|e| {
            format!(
                "{} {}",
                e["method"].as_str().unwrap_or("?"),
                e["path"].as_str().unwrap_or("?")
            )
        })
        .collect();
    assert!(
        paths
            .iter()
            .all(|p| p == "POST /v1/messages" || p == "POST /v1/messages/count_tokens"),
        "the fake service saw more than the session's model requests: {paths:?}"
    );
    let turns: Vec<&Value> = entries
        .iter()
        .filter(|e| e["path"] == "/v1/messages")
        .map(|e| &e["body"])
        .filter(|b| b["tools"].as_array().is_some_and(|t| !t.is_empty()))
        .collect();
    assert_eq!(
        turns.len(),
        1,
        "one prompt, one tool-offering request: {paths:?}"
    );
    assert!(turns[0].to_string().contains(PROMPT), "{}", turns[0]);
    let outside = proxy.seen.lock().unwrap().clone();
    assert!(
        outside.iter().all(|l| !l.to_lowercase().contains("usage")),
        "a usage request went out: {outside:?}"
    );
    println!(
        "RESULT | plan limits end to end | pass | limits {limits:?}; fake service paths \
         {paths:?}; proxy attempts {outside:?}"
    );
}
