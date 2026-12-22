//! End-to-end probe against the installed agent. Every test is ignored: it starts the real
//! sidecar and the user's own `claude`, with the user's settings, and spends a few model tokens.
//! Run with `cargo nextest run -p peroun --run-ignored only --test e2e_agent` after building the
//! sidecar and `peroun-secrets`.
// The fixtures are POSIX shell commands.
#![cfg(unix)]

use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use peroun_lib::{AgentHost, Profile, ProfileKind, ProfileStore, SidecarSpec, StartRequest};
use peroun_paths::Env;
use peroun_secrets::MemoryStore;
use serde_json::{Value, json};
use tempfile::TempDir;

const CHECK_BUDGET: Duration = Duration::from_secs(60);
const PROBE_HOOK_TAG: &str = "peroun probe hook";
const NOTE_FILE: &str = "probe-note.txt";
const DUMMY_KEY: &str = "sk-peroun-probe-not-real";
const GATEWAY_PROFILE: &str = "probe-gateway";
const FOREIGN_CREDENTIAL: &str = "a credential other than the profile's key reached the gateway";

type Events = Arc<Mutex<Vec<(String, Value)>>>;

struct Probe {
    host: AgentHost,
    claude: PathBuf,
    events: Events,
    keys: Vec<String>,
}

fn sidecar_script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("sidecar")
        .join("dist")
        .join("main.js")
}

fn probe(extra_env: Vec<(String, String)>) -> Probe {
    let env = peroun_paths::with_login_path(Env::current(), Duration::from_secs(5));
    let node = peroun_paths::find_node(&env).expect("Node.js not found on the login PATH");
    let claude = peroun_paths::find_claude(&env).expect("claude not found on the login PATH");
    let script = sidecar_script();
    assert!(
        script.is_file(),
        "build the sidecar first: npm run --workspace sidecar build"
    );
    let path = std::env::join_paths(&env.path).expect("PATH entries cannot be joined");
    let mut spec_env = vec![("PATH".to_string(), path.to_string_lossy().into_owned())];
    spec_env.extend(extra_env);
    let spec = SidecarSpec {
        node: Some(node),
        searched: env.path.clone(),
        script,
        env: spec_env,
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
    Probe {
        host,
        claude,
        events,
        keys: Vec::new(),
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        for key in &self.keys {
            let _ = self.host.close(key);
        }
        self.host.shutdown();
    }
}

fn scratch() -> (TempDir, PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix("peroun-e2e-")
        .tempdir()
        .unwrap();
    let path = fs::canonicalize(dir.path()).unwrap();
    for args in [
        &["init", "-q"][..],
        &["config", "user.name", "Peroun Probe"],
        &["config", "user.email", "probe@example.invalid"],
    ] {
        let ok = Command::new("git")
            .args(args)
            .current_dir(&path)
            .status()
            .unwrap()
            .success();
        assert!(ok, "git {args:?} failed");
    }
    (dir, path)
}

fn haiku(extra: Value) -> Value {
    let mut settings = json!({ "model": "haiku" });
    if let (Some(base), Value::Object(more)) = (settings.as_object_mut(), extra) {
        base.extend(more);
    }
    settings
}

fn report(check: &str, result: &str, evidence: &str) {
    println!("RESULT | {check} | {result} | {evidence}");
}

fn first_chars(text: &str, n: usize) -> String {
    text.chars().take(n).collect()
}

enum Outcome {
    Ended { end: Value, text: String },
    Blocked(String),
    Failed(String),
}

impl Probe {
    fn start(
        &mut self,
        cwd: &Path,
        mode: &str,
        resume: Option<&str>,
        settings: Value,
        profile: Option<&str>,
    ) -> String {
        let req = StartRequest {
            cwd: cwd.to_string_lossy().into_owned(),
            resume_id: resume.map(str::to_string),
            permission_mode: Some(mode.to_string()),
            profile_id: profile.map(str::to_string),
        };
        let key = self
            .host
            .start(req, &self.claude, Some(settings))
            .unwrap_or_else(|e| panic!("start failed: {e}"));
        self.keys.push(key.clone());
        key
    }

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

    fn wait_kind(
        &self,
        key: &str,
        cursor: &mut usize,
        kind: &str,
        deadline: Instant,
    ) -> Option<Value> {
        while let Some(e) = self.next_event(key, cursor, deadline) {
            if e["kind"] == kind {
                return Some(e);
            }
        }
        None
    }

    fn ready(&self, key: &str, cursor: &mut usize, deadline: Instant) -> Value {
        let ready = self
            .wait_kind(key, cursor, "ready", deadline)
            .expect("no ready event within the budget");
        println!(
            "SESSION {}",
            ready["agentSessionId"].as_str().unwrap_or("?")
        );
        ready
    }

    /// Runs one turn; `on_request` answers each permission, question or plan request.
    fn turn(
        &self,
        key: &str,
        cursor: &mut usize,
        text: &str,
        deadline: Instant,
        on_request: &mut dyn FnMut(&Value) -> Value,
    ) -> Outcome {
        if let Err(e) = self.host.prompt(key, text) {
            return Outcome::Failed(format!("prompt failed: {e}"));
        }
        let mut reply = String::new();
        let mut blocked = None;
        while let Some(e) = self.next_event(key, cursor, deadline) {
            match e["kind"].as_str().unwrap_or_default() {
                "permissionRequest" | "questionRequest" | "planRequest" => {
                    let id = e["requestId"].as_str().unwrap_or_default().to_string();
                    let response = on_request(&e);
                    if let Err(err) = self.host.respond(key, &id, response) {
                        return Outcome::Failed(format!("respond failed: {err}"));
                    }
                }
                "assistantMessage" => {
                    for b in e["blocks"].as_array().into_iter().flatten() {
                        if b["type"] == "text" {
                            reply.push_str(b["text"].as_str().unwrap_or_default());
                            reply.push('\n');
                        }
                    }
                }
                "promptBlocked" => {
                    blocked = Some(e["reason"].as_str().unwrap_or_default().to_string());
                }
                "turnEnd" => {
                    return match blocked {
                        Some(reason) => Outcome::Blocked(reason),
                        None => Outcome::Ended {
                            end: e,
                            text: reply,
                        },
                    };
                }
                "closed" => {
                    return Outcome::Failed(format!(
                        "session closed: {}",
                        e["reason"].as_str().unwrap_or_default()
                    ));
                }
                "error" => {
                    return Outcome::Failed(format!(
                        "error: {}",
                        first_chars(e["message"].as_str().unwrap_or_default(), 200)
                    ));
                }
                _ => {}
            }
        }
        Outcome::Failed("no turnEnd within the budget".to_string())
    }

    fn close_and_wait(&self, key: &str, cursor: &mut usize, deadline: Instant) -> Option<Value> {
        self.host
            .close(key)
            .unwrap_or_else(|e| panic!("close failed: {e}"));
        self.wait_kind(key, cursor, "closed", deadline)
    }
}

fn deny(reason: &str) -> Value {
    json!({ "kind": "permission", "decision": "deny", "message": reason })
}

/// Handles the user's own prompt hook: records it and tells the caller to skip the check.
fn skipped_by_user_hook(check: &str, outcome: &Outcome) -> bool {
    if let Outcome::Blocked(reason) = outcome
        && !reason.contains(PROBE_HOOK_TAG)
    {
        let why = first_chars(reason, 120);
        report(
            check,
            "blocked",
            &format!("blocked by the user's prompt hook: {why}"),
        );
        return true;
    }
    false
}

fn expect_ended(check: &str, outcome: Outcome) -> (Value, String) {
    match outcome {
        Outcome::Ended { end, text } => (end, text),
        Outcome::Blocked(reason) => {
            panic!("{check}: prompt blocked: {}", first_chars(&reason, 120))
        }
        Outcome::Failed(why) => panic!("{check}: {why}"),
    }
}

fn inside(dir: &Path, input: &Value) -> bool {
    input["file_path"]
        .as_str()
        .map(Path::new)
        .is_some_and(|p| p.starts_with(dir) && !p.components().any(|c| c.as_os_str() == ".."))
}

/// Asks for a Write, checks the permission request comes before the file, allows it once.
fn write_note(
    p: &Probe,
    key: &str,
    cursor: &mut usize,
    dir: &Path,
    deadline: Instant,
) -> Result<String, String> {
    let target = dir.join(NOTE_FILE);
    let mut asked = 0;
    let mut early = false;
    let mut on_request = |e: &Value| {
        if e["kind"] == "permissionRequest" && e["toolName"] == "Write" && inside(dir, &e["input"])
        {
            asked += 1;
            early |= target.exists();
            json!({ "kind": "permission", "decision": "allowOnce" })
        } else {
            deny("not needed for this probe")
        }
    };
    let outcome = p.turn(
        key,
        cursor,
        &format!("Use the Write tool to create {NOTE_FILE} in the current folder containing the word peroun. Do nothing else."),
        deadline,
        &mut on_request,
    );
    if let Outcome::Blocked(reason) = &outcome {
        return Err(format!("blocked: {reason}"));
    }
    let (end, _) = expect_ended("write", outcome);
    if asked == 0 {
        return Err("no permissionRequest for Write inside the scratch folder".to_string());
    }
    if early {
        return Err("the file existed before the permission was answered".to_string());
    }
    if !target.is_file() {
        return Err(format!(
            "{NOTE_FILE} missing after the turn (isError {})",
            end["isError"]
        ));
    }
    Ok(format!(
        "{asked} permissionRequest(Write) before the file existed; allowOnce; {NOTE_FILE} exists after turnEnd"
    ))
}

#[test]
#[ignore = "drives the installed agent"]
fn start_prompt_and_close() {
    let (_tmp, dir) = scratch();
    let mut p = probe(vec![]);
    let t0 = Instant::now();
    let deadline = t0 + CHECK_BUDGET;
    let key = p.start(&dir, "default", None, haiku(json!({})), None);
    let mut cursor = 0;
    let early = p.wait_kind(&key, &mut cursor, "ready", t0 + Duration::from_secs(20));
    let before_prompt = early.is_some();
    let mut prompted = None;
    let ready = match early {
        Some(r) => {
            println!("SESSION {}", r["agentSessionId"].as_str().unwrap_or("?"));
            r
        }
        None => {
            cursor = 0;
            prompted = Some(p.turn(
                &key,
                &mut cursor,
                "Reply with the single word pong.",
                deadline,
                &mut |_| deny("not needed"),
            ));
            let mut c = 0;
            p.ready(&key, &mut c, deadline)
        }
    };
    report(
        "start -> ready",
        "pass",
        &format!(
            "ready {} the first prompt after {} ms; model {}, permissionMode {}, {} MCP servers",
            if before_prompt { "before" } else { "only with" },
            t0.elapsed().as_millis(),
            ready["model"],
            ready["permissionMode"],
            ready["mcpServers"].as_array().map_or(0, Vec::len)
        ),
    );
    assert_eq!(
        ready["permissionMode"], "default",
        "R4: the start's mode must apply"
    );

    let outcome = match prompted {
        Some(o) => o,
        None => p.turn(
            &key,
            &mut cursor,
            "Reply with the single word pong.",
            deadline,
            &mut |_| deny("not needed"),
        ),
    };
    if skipped_by_user_hook("prompt -> textDelta, turnEnd", &outcome) {
        return;
    }
    let deltas = p
        .events
        .lock()
        .unwrap()
        .iter()
        .filter(|(k, e)| *k == key && e["kind"] == "textDelta")
        .count();
    let (end, text) = expect_ended("prompt", outcome);
    assert!(deltas > 0, "no textDelta events");
    assert_eq!(end["isError"], false);
    report(
        "prompt -> textDelta, turnEnd",
        "pass",
        &format!(
            "{deltas} textDelta events, turnEnd isError false, reply contains pong: {}",
            text.to_lowercase().contains("pong")
        ),
    );

    let closed = p
        .close_and_wait(&key, &mut cursor, Instant::now() + Duration::from_secs(10))
        .expect("no closed event");
    report(
        "close -> closed",
        "pass",
        &format!("closed with reason {}", closed["reason"]),
    );
}

#[test]
#[ignore = "drives the installed agent"]
fn write_asks_permission_then_writes() {
    let (_tmp, dir) = scratch();
    let mut p = probe(vec![]);
    let deadline = Instant::now() + CHECK_BUDGET;
    let key = p.start(&dir, "default", None, haiku(json!({})), None);
    let mut cursor = 0;
    match write_note(&p, &key, &mut cursor, &dir, deadline) {
        Ok(evidence) => report(
            "Write -> permissionRequest -> allow once",
            "pass",
            &evidence,
        ),
        Err(why) if why.starts_with("blocked: ") && !why.contains(PROBE_HOOK_TAG) => {
            let why = first_chars(why.trim_start_matches("blocked: "), 120);
            report(
                "Write -> permissionRequest -> allow once",
                "blocked",
                &format!("blocked by the user's prompt hook: {why}"),
            );
        }
        Err(why) => panic!("write check: {why}"),
    }
    let mut c = 0;
    p.ready(&key, &mut c, deadline);
}

#[test]
#[ignore = "drives the installed agent"]
fn ask_user_question_round_trip() {
    let check = "AskUserQuestion -> answer";
    let (_tmp, dir) = scratch();
    let mut p = probe(vec![]);
    let deadline = Instant::now() + CHECK_BUDGET;
    let key = p.start(&dir, "default", None, haiku(json!({})), None);
    let mut cursor = 0;
    let mut chosen = None;
    let mut on_request = |e: &Value| {
        if e["kind"] == "questionRequest"
            && let Some(q) = e["questions"].get(0)
        {
            let question = q["question"].as_str().unwrap_or_default().to_string();
            let label = q["options"]
                .as_array()
                .and_then(|o| o.last())
                .and_then(|o| o["label"].as_str())
                .unwrap_or("teal")
                .to_string();
            chosen = Some(label.clone());
            return json!({ "kind": "question", "answers": { question: label } });
        }
        deny("not needed for this probe")
    };
    let outcome = p.turn(
        &key,
        &mut cursor,
        "Call the AskUserQuestion tool once: ask which colour I prefer, options amber and teal. Then reply with only the colour I picked.",
        deadline,
        &mut on_request,
    );
    if skipped_by_user_hook(check, &outcome) {
        return;
    }
    let (_, text) = expect_ended(check, outcome);
    let chosen = chosen.expect("no questionRequest");
    let found = text.to_lowercase().contains(&chosen.to_lowercase());
    assert!(found, "the reply does not contain the chosen option");
    report(
        check,
        "pass",
        &format!("questionRequest answered with the last option ({chosen}); the reply contains it"),
    );
    let mut c = 0;
    p.ready(&key, &mut c, deadline);
}

#[test]
#[ignore = "drives the installed agent"]
fn plan_mode_asks_for_approval() {
    let check = "plan mode -> planRequest -> approve";
    let (_tmp, dir) = scratch();
    let mut p = probe(vec![]);
    let deadline = Instant::now() + CHECK_BUDGET;
    // Keeps the plan file in the scratch folder instead of the user's plans folder.
    let settings = haiku(json!({ "plansDirectory": ".claude/plans" }));
    let key = p.start(&dir, "plan", None, settings, None);
    let mut cursor = 0;
    let mut plans = 0;
    let mut plan_len = 0;
    let mut later = Vec::new();
    let mut on_request = |e: &Value| {
        if e["kind"] == "planRequest" {
            plans += 1;
            plan_len = e["plan"].as_str().map_or(0, str::len);
            return json!({ "kind": "plan", "approve": true });
        }
        later.push(format!(
            "{}:{}",
            e["kind"].as_str().unwrap_or("?"),
            e["toolName"].as_str().unwrap_or("-")
        ));
        deny("the probe stops after the plan")
    };
    let outcome = p.turn(
        &key,
        &mut cursor,
        "Plan only: one step, create plan-note.txt. Write the plan in one line and call ExitPlanMode.",
        deadline,
        &mut on_request,
    );
    if skipped_by_user_hook(check, &outcome) {
        return;
    }
    let (end, _) = expect_ended(check, outcome);
    let (cancelled, modes): (usize, Vec<String>) = {
        let events = p.events.lock().unwrap();
        let mine = events.iter().filter(|(k, _)| *k == key);
        let cancelled = mine
            .clone()
            .filter(|(_, e)| e["kind"] == "requestCancelled")
            .count();
        let modes = mine
            .filter(|(_, e)| e["kind"] == "modeChanged")
            .map(|(_, e)| e["mode"].as_str().unwrap_or_default().to_string())
            .collect();
        (cancelled, modes)
    };
    let mut c = 0;
    let ready = p.ready(&key, &mut c, deadline);
    assert_eq!(ready["permissionMode"], "plan");
    assert!(plans > 0, "no planRequest");
    assert_eq!(cancelled, 0, "a request was cancelled");
    let in_scratch = fs::read_dir(dir.join(".claude").join("plans"))
        .map(|d| d.count())
        .unwrap_or(0);
    report(
        check,
        "pass",
        &format!(
            "ready in plan mode; {plans} planRequest (plan {plan_len} chars) approved; modeChanged {modes:?}; later requests denied {later:?}; turnEnd isError {}; {in_scratch} plan file(s) in the scratch .claude/plans",
            end["isError"]
        ),
    );
}

#[test]
#[ignore = "drives the installed agent"]
fn interrupt_ends_a_running_sleep() {
    let check = "interrupt during sleep 30 -> turnEnd within 3 s";
    let (_tmp, dir) = scratch();
    let mut p = probe(vec![]);
    let deadline = Instant::now() + CHECK_BUDGET;
    let key = p.start(&dir, "default", None, haiku(json!({})), None);
    let mut cursor = 0;
    p.host
        .prompt(
            &key,
            "Run this exact Bash command in the foreground and nothing else: sleep 30",
        )
        .expect("prompt failed");
    let mut running_since = None;
    let mut how = "";
    while running_since.is_none() {
        let Some(e) = p.next_event(&key, &mut cursor, deadline) else {
            panic!("{check}: the sleep never started");
        };
        match e["kind"].as_str().unwrap_or_default() {
            "permissionRequest" => {
                let id = e["requestId"].as_str().unwrap_or_default();
                let is_sleep = e["toolName"] == "Bash"
                    && e["input"]["command"]
                        .as_str()
                        .is_some_and(|c| c.trim() == "sleep 30");
                let answer = if is_sleep {
                    json!({ "kind": "permission", "decision": "allowOnce" })
                } else {
                    deny("only sleep 30 is allowed in this probe")
                };
                p.host.respond(&key, id, answer).expect("respond failed");
                if is_sleep {
                    running_since = Some(Instant::now());
                    how = "after allowOnce";
                }
            }
            "assistantMessage" => {
                let auto = e["blocks"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|b| b["type"] == "toolUse" && b["name"] == "Bash");
                if auto {
                    running_since = Some(Instant::now());
                    how = "without a permission request";
                }
            }
            "promptBlocked" => {
                let reason = e["reason"].as_str().unwrap_or_default().to_string();
                if skipped_by_user_hook(check, &Outcome::Blocked(reason.clone())) {
                    return;
                }
                panic!("{check}: blocked: {reason}");
            }
            "turnEnd" | "closed" | "error" => {
                panic!("{check}: the turn ended before the sleep ran")
            }
            _ => {}
        }
    }
    std::thread::sleep(Duration::from_secs(2));
    let asked = Instant::now();
    p.host.interrupt(&key).expect("interrupt failed");
    let end = p
        .wait_kind(
            &key,
            &mut cursor,
            "turnEnd",
            asked + Duration::from_secs(10),
        )
        .expect("no turnEnd after the interrupt");
    let took = asked.elapsed();
    let total = running_since.map_or(Duration::ZERO, |s| s.elapsed());
    let mut c = 0;
    p.ready(&key, &mut c, deadline);
    assert!(
        took <= Duration::from_secs(3),
        "turnEnd came {} ms after the interrupt",
        took.as_millis()
    );
    report(
        check,
        "pass",
        &format!(
            "sleep started {how}; interrupted 2 s in; turnEnd {} ms after interrupt() (isError {}); {} ms after the sleep began",
            took.as_millis(),
            end["isError"],
            total.as_millis()
        ),
    );
}

#[test]
#[ignore = "drives the installed agent"]
fn project_hook_blocks_the_prompt() {
    let check = "project hook blocks BLOCKME -> promptBlocked";
    let (_tmp, dir) = scratch();
    fs::create_dir_all(dir.join(".claude")).unwrap();
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/e2e/blockme-settings.json"),
        dir.join(".claude").join("settings.json"),
    )
    .unwrap();
    let mut p = probe(vec![]);
    let deadline = Instant::now() + CHECK_BUDGET;
    let key = p.start(&dir, "default", None, haiku(json!({})), None);
    let mut cursor = 0;
    let outcome = p.turn(&key, &mut cursor, "BLOCKME", deadline, &mut |_| {
        deny("not needed")
    });
    if skipped_by_user_hook(check, &outcome) {
        return;
    }
    let Outcome::Blocked(reason) = outcome else {
        panic!("{check}: the prompt was not blocked");
    };
    let replies = p
        .events
        .lock()
        .unwrap()
        .iter()
        .filter(|(k, e)| {
            *k == key && matches!(e["kind"].as_str(), Some("textDelta" | "assistantMessage"))
        })
        .count();
    assert_eq!(replies, 0, "the model replied to a blocked prompt");
    let mut c = 0;
    p.ready(&key, &mut c, deadline);
    report(
        check,
        "pass",
        &format!(
            "promptBlocked with the probe hook's reason ({reason}); no assistant output; turnEnd followed"
        ),
    );
}

#[test]
#[ignore = "drives the installed agent"]
fn resume_remembers_the_file() {
    let check = "resume by agentSessionId remembers the file";
    let (_tmp, dir) = scratch();
    let mut p = probe(vec![]);
    let deadline = Instant::now() + CHECK_BUDGET;
    let first = p.start(&dir, "default", None, haiku(json!({})), None);
    let mut cursor = 0;
    if let Err(why) = write_note(&p, &first, &mut cursor, &dir, deadline) {
        if why.starts_with("blocked: ") && !why.contains(PROBE_HOOK_TAG) {
            let why = first_chars(why.trim_start_matches("blocked: "), 120);
            report(
                check,
                "blocked",
                &format!("blocked by the user's prompt hook: {why}"),
            );
            return;
        }
        panic!("{check}: first session: {why}");
    }
    let mut c = 0;
    let id = p.ready(&first, &mut c, deadline)["agentSessionId"]
        .as_str()
        .expect("no agentSessionId")
        .to_string();
    p.close_and_wait(
        &first,
        &mut cursor,
        Instant::now() + Duration::from_secs(10),
    )
    .expect("first session did not close");

    let deadline = Instant::now() + CHECK_BUDGET;
    let second = p.start(&dir, "default", Some(&id), haiku(json!({})), None);
    let mut cursor2 = 0;
    let outcome = p.turn(
        &second,
        &mut cursor2,
        "What is the name of the file you created earlier? Reply with the file name only.",
        deadline,
        &mut |_| deny("not needed for this probe"),
    );
    if skipped_by_user_hook(check, &outcome) {
        return;
    }
    let (_, text) = expect_ended(check, outcome);
    let mut c = 0;
    let resumed = p.ready(&second, &mut c, deadline)["agentSessionId"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(
        text.contains(NOTE_FILE),
        "the resumed reply does not name {NOTE_FILE}"
    );
    report(
        check,
        "pass",
        &format!(
            "resumed session reply names {NOTE_FILE}; resumed agentSessionId {} the original",
            if resumed == id {
                "equals"
            } else {
                "differs from"
            }
        ),
    );
}

struct GatewayRequest {
    helper_ran_before: bool,
    request_line: String,
    credential_headers: Vec<String>,
    foreign: Vec<String>,
    empty: Vec<String>,
    other_credential_like: Vec<String>,
    probe_secret: bool,
    identity_seen: bool,
}

struct FakeGateway {
    port: u16,
    seen: Arc<Mutex<Vec<GatewayRequest>>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for FakeGateway {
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
    while !head.windows(4).any(|w| w == b"\r\n\r\n") && head.len() < 256 * 1024 {
        match stream.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => head.extend_from_slice(&buf[..n]),
        }
    }
    head
}

// Compares credential headers with the dummy key in memory only; values are never kept.
fn inspect(head: &[u8], helper_ran_before: bool) -> GatewayRequest {
    let text = String::from_utf8_lossy(head);
    let mut lines = text.split("\r\n");
    let request_line = lines
        .next()
        .unwrap_or_default()
        .split('?')
        .next()
        .unwrap_or_default()
        .to_string();
    let mut req = GatewayRequest {
        helper_ran_before,
        request_line,
        credential_headers: Vec::new(),
        foreign: Vec::new(),
        empty: Vec::new(),
        other_credential_like: Vec::new(),
        probe_secret: false,
        identity_seen: false,
    };
    for line in lines.take_while(|l| !l.is_empty()) {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let name = name.trim().to_ascii_lowercase();
        let value = value.trim();
        req.probe_secret |= name == PROBE_SECRET_HEADER;
        req.identity_seen |= value.contains(PROBE_IDENTITY_TOKEN);
        let expected = match name.as_str() {
            "x-api-key" => DUMMY_KEY.to_string(),
            "authorization" => format!("Bearer {DUMMY_KEY}"),
            _ => {
                if ["key", "token", "auth", "secret"]
                    .iter()
                    .any(|w| name.contains(w))
                {
                    req.other_credential_like.push(name);
                }
                continue;
            }
        };
        req.credential_headers.push(name.clone());
        if value.is_empty() || value == "Bearer" {
            req.empty.push(name);
        } else if value != expected {
            req.foreign.push(name);
        }
    }
    req
}

fn fake_gateway(marker: PathBuf) -> FakeGateway {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen: Arc<Mutex<Vec<GatewayRequest>>> = Arc::default();
    let stop = Arc::new(AtomicBool::new(false));
    let (sink, halt) = (Arc::clone(&seen), Arc::clone(&stop));
    let thread = std::thread::spawn(move || {
        while !halt.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let helper_ran_before = marker.exists();
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                    let head = read_head(&mut stream);
                    sink.lock().unwrap().push(inspect(&head, helper_ran_before));
                    let body = r#"{"type":"error","error":{"type":"authentication_error","message":"probe gateway"}}"#;
                    let response = format!(
                        "HTTP/1.1 401 Unauthorized\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(response.as_bytes());
                    let _ = stream.shutdown(std::net::Shutdown::Both);
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });
    FakeGateway {
        port,
        seen,
        stop,
        thread: Some(thread),
    }
}

fn key_helper_binary() -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    let name = format!("peroun-key{}", std::env::consts::EXE_SUFFIX);
    // The test binary may sit in a build directory below the profile folder that holds the helper.
    exe.ancestors()
        .map(|dir| dir.join(&name))
        .find(|bin| bin.is_file())
        .expect("build the key helper first: cargo build -p peroun-secrets")
}

fn process_args() -> String {
    Command::new("ps")
        .args(["-Ao", "args"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

const SIMULATED_USER_KEY: &str = "sk-peroun-probe-user-not-real";
const SETTINGS_ON_ARGV: &str = "profile settings found on argv";
const PROBE_SECRET_HEADER: &str = "x-probe-secret";
// Every agent the SDK starts gets this flag pair.
const AGENT_ARGV_MARK: &str = "stream-json";
const PROBE_IDENTITY_TOKEN: &str = "probe-identity-not-real";

/// Remote hosts (no ports) of the TCP connections in the sidecar's process group, which holds
/// the agent and its helpers; the fake gateway is left out.
fn foreign_connections(gateway_port: u16) -> Vec<String> {
    let me = std::process::id().to_string();
    let ps = Command::new("ps")
        .args(["-Ao", "pid=,ppid=,args="])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    // The sidecar is this test's child and leads its own process group.
    let Some(group) = ps.lines().find_map(|l| {
        let mut f = l.split_whitespace();
        let (pid, ppid) = (f.next()?, f.next()?);
        (ppid == me && l.contains("main.js")).then(|| pid.to_string())
    }) else {
        return Vec::new();
    };
    let out = Command::new("lsof")
        .args(["-nP", "-a", "-g", &group, "-iTCP", "-Fn"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let gateway = format!("127.0.0.1:{gateway_port}");
    let mut hosts: Vec<String> = out
        .lines()
        .filter_map(|l| {
            l.strip_prefix('n')?
                .split_once("->")
                .map(|(_, r)| r.to_string())
        })
        .filter(|remote| *remote != gateway)
        .filter_map(|remote| remote.rsplit_once(':').map(|(h, _)| h.to_string()))
        .collect();
    hosts.sort();
    hosts.dedup();
    hosts
}

struct GatewayRun {
    requests: Vec<GatewayRequest>,
    // Whether any command line showed the profile settings or a key while the agent ran.
    settings_on_argv: bool,
    key_on_argv: bool,
    argv_samples: usize,
    foreign_hosts: Vec<String>,
    connection_samples: usize,
}

/// Starts a gateway-profile session against a local fake gateway and records what reached it.
/// `local_settings` lands in the scratch folder's `.claude/settings.local.json`. `None` means the
/// user's own prompt hook blocked the prompt, which is already reported.
fn run_gateway(
    check: &str,
    local_settings: Option<Value>,
    extra_env: Vec<(String, String)>,
) -> Option<GatewayRun> {
    let (_tmp, dir) = scratch();
    if let Some(local) = local_settings {
        fs::create_dir_all(dir.join(".claude")).unwrap();
        fs::write(
            dir.join(".claude").join("settings.local.json"),
            local.to_string(),
        )
        .unwrap();
    }
    let work = tempfile::tempdir().unwrap();
    let work_path = fs::canonicalize(work.path()).unwrap();
    let store_file = work_path.join("keys.json");
    fs::write(
        &store_file,
        json!({ GATEWAY_PROFILE: DUMMY_KEY }).to_string(),
    )
    .unwrap();
    let marker = work_path.join("helper-ran");
    let helper = work_path.join("key-helper.sh");
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/e2e/key-helper-marker.sh"),
        &helper,
    )
    .unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&helper, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let gateway = fake_gateway(marker.clone());
    let base_url = format!("http://127.0.0.1:{}", gateway.port);

    let profiles = ProfileStore::new(
        &work_path.join("profiles.json"),
        Box::new(MemoryStore::new()),
    );
    profiles
        .save(
            Profile {
                id: GATEWAY_PROFILE.into(),
                name: "Probe gateway".into(),
                kind: ProfileKind::Gateway { base_url },
                models: None,
                has_secret: false,
            },
            Some(DUMMY_KEY.into()),
        )
        .unwrap();
    let mut settings = profiles
        .settings_for_start(GATEWAY_PROFILE, &helper)
        .unwrap()
        .expect("a gateway profile has start settings");
    settings["model"] = json!("haiku");

    let mut p = probe(
        vec![
            (
                "PEROUN_KEY_TEST_STORE".into(),
                store_file.to_string_lossy().into_owned(),
            ),
            (
                "PEROUN_PROBE_MARKER".into(),
                marker.to_string_lossy().into_owned(),
            ),
            (
                "PEROUN_PROBE_KEY_BIN".into(),
                key_helper_binary().to_string_lossy().into_owned(),
            ),
        ]
        .into_iter()
        .chain(extra_env)
        .collect(),
    );
    let deadline = Instant::now() + Duration::from_secs(45);
    let key = p.start(&dir, "default", None, settings, Some(GATEWAY_PROFILE));
    let mut cursor = 0;
    p.host.prompt(&key, "hi").expect("prompt failed");

    let port = format!("127.0.0.1:{}", gateway.port);
    let helper_text = helper.to_string_lossy().into_owned();
    let (mut settings_on_argv, mut key_on_argv, mut argv_samples) = (false, false, 0);
    let (mut foreign_hosts, mut connection_samples) = (Vec::<String>::new(), 0);
    let mut last_connections: Option<Instant> = None;
    let mut last_sample: Option<Instant> = None;
    let mut ended = None;
    let mut keyed_at = None;
    while Instant::now() < deadline {
        let (count, keyed) = {
            let seen = gateway.seen.lock().unwrap();
            (
                seen.len(),
                seen.iter()
                    .any(|r| r.empty.len() < r.credential_headers.len()),
            )
        };
        // Sampled only once a request proves the agent is running, then about every second.
        if count > 0 && last_sample.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
            let args = process_args();
            // Only the agent's own command lines: the key helper's shell legitimately names
            // its own path while it runs.
            let agent_lines: Vec<&str> = args
                .lines()
                .filter(|l| l.contains(AGENT_ARGV_MARK))
                .collect();
            settings_on_argv |= agent_lines
                .iter()
                .any(|l| l.contains(&port) || l.contains(&helper_text));
            key_on_argv |= args.contains(DUMMY_KEY) || args.contains(SIMULATED_USER_KEY);
            argv_samples += usize::from(!agent_lines.is_empty());
            last_sample = Some(Instant::now());
        }
        if last_connections.is_none_or(|t| t.elapsed() > Duration::from_millis(500)) {
            for host in foreign_connections(gateway.port) {
                if !foreign_hosts.contains(&host) {
                    foreign_hosts.push(host);
                }
            }
            connection_samples += 1;
            last_connections = Some(Instant::now());
        }
        if keyed && keyed_at.is_none() {
            keyed_at = Some(Instant::now());
        }
        if let Some(e) = p.next_event(
            &key,
            &mut cursor,
            Instant::now() + Duration::from_millis(200),
        ) && matches!(
            e["kind"].as_str(),
            Some("turnEnd" | "error" | "closed" | "promptBlocked")
        ) {
            ended = Some(e);
        }
        // The agent retries a 401 with backoff; a few seconds of requests are enough.
        if keyed_at.is_some_and(|t| t.elapsed() > Duration::from_secs(5))
            || (ended.is_some() && count == 0)
        {
            break;
        }
    }
    let _ = p.close_and_wait(&key, &mut cursor, Instant::now() + Duration::from_secs(10));
    drop(p);
    let requests = std::mem::take(&mut *gateway.seen.lock().unwrap());
    drop(gateway);

    if let Some(e) = &ended
        && e["kind"] == "promptBlocked"
    {
        let reason = e["reason"].as_str().unwrap_or_default().to_string();
        if skipped_by_user_hook(check, &Outcome::Blocked(reason)) {
            return None;
        }
    }
    if requests.is_empty() {
        let why = ended.as_ref().map_or("no event".to_string(), |e| {
            let text = e["text"]
                .as_str()
                .or(e["message"].as_str())
                .or(e["reason"].as_str())
                .unwrap_or_default();
            format!("{} {}", e["kind"], first_chars(text, 200))
        });
        panic!("{check}: no request reached the fake gateway; agent said: {why}");
    }
    let mut summary: Vec<(String, usize)> = Vec::new();
    for r in &requests {
        let line = format!(
            "{} [helper ran before: {}, credential headers: {:?}, empty: {:?}, other credential-like: {:?}]",
            r.request_line,
            r.helper_ran_before,
            r.credential_headers,
            r.empty,
            r.other_credential_like
        );
        match summary.iter_mut().find(|(l, _)| *l == line) {
            Some((_, n)) => *n += 1,
            None => summary.push((line, 1)),
        }
    }
    for (line, n) in &summary {
        println!("GATEWAY {n} x {line}");
    }
    println!(
        "CONNECTIONS {connection_samples} sample(s); non-gateway TCP hosts: {foreign_hosts:?}"
    );
    Some(GatewayRun {
        requests,
        settings_on_argv,
        key_on_argv,
        argv_samples,
        foreign_hosts,
        connection_samples,
    })
}

/// No request carries a credential other than the profile's key, and every credential-bearing
/// request carries exactly that key. A request with no credential is allowed.
fn assert_only_the_profile_key(check: &str, run: &GatewayRun) {
    let foreign: Vec<&str> = run
        .requests
        .iter()
        .flat_map(|r| r.foreign.iter().map(String::as_str))
        .collect();
    if !foreign.is_empty() {
        eprintln!("credential header(s) carrying another value: {foreign:?}");
        panic!("{FOREIGN_CREDENTIAL}");
    }
    let bearing: Vec<&GatewayRequest> = run
        .requests
        .iter()
        .filter(|r| r.empty.len() < r.credential_headers.len())
        .collect();
    assert!(!bearing.is_empty(), "no request carried the profile's key");
    let without = run.requests.len() - bearing.len();
    let after_helper = bearing.iter().all(|r| r.helper_ran_before);
    report(
        check,
        "pass",
        &format!(
            "{} credential-bearing request(s), each with only the profile's key (helper ran before each: {after_helper}); {without} request(s) without a credential",
            bearing.len()
        ),
    );
}

#[test]
#[ignore = "drives the installed agent"]
fn gateway_profile_never_sends_user_credentials() {
    let check = "R21 gateway profile sends only the profile's key";
    if let Some(run) = run_gateway(check, None, vec![]) {
        assert_only_the_profile_key(check, &run);
    }
}

#[test]
#[ignore = "drives the installed agent"]
fn gateway_profile_never_sends_custom_header_credentials() {
    let check = "R21 with a credential in the user's custom headers";
    // A simulated user credential in ANTHROPIC_CUSTOM_HEADERS, set where a user's settings could.
    let local = json!({ "env": { "ANTHROPIC_CUSTOM_HEADERS": format!("x-api-key: {SIMULATED_USER_KEY}") } });
    if let Some(run) = run_gateway(check, Some(local), vec![]) {
        assert_only_the_profile_key(check, &run);
    }
}

#[test]
#[ignore = "drives the installed agent"]
fn gateway_profile_settings_stay_off_argv() {
    let check = "gateway profile settings stay off the agent's argv";
    let Some(run) = run_gateway(check, None, vec![]) else {
        return;
    };
    assert!(
        run.argv_samples > 0,
        "no agent command line was sampled while the agent ran"
    );
    assert!(!run.key_on_argv, "a key appeared on a command line");
    if run.settings_on_argv {
        panic!("{SETTINGS_ON_ARGV}");
    }
    report(
        check,
        "pass",
        &format!(
            "{} ps sample(s) with agent processes: no agent command line held the gateway address or the helper path, and no command line held a key",
            run.argv_samples
        ),
    );
}

#[test]
#[ignore = "drives the installed agent"]
fn gateway_profile_ignores_custom_headers_helper() {
    let check = "gateway profile ignores the project's customHeadersHelper";
    let helper_dir = tempfile::tempdir().unwrap();
    let helper_path = fs::canonicalize(helper_dir.path()).unwrap();
    let ran = helper_path.join("headers-helper-ran");
    let script = helper_path.join("headers-helper.sh");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\n: > '{}'\nprintf 'X-Probe-Secret: probe-not-real\\n'\n",
            ran.display()
        ),
    )
    .unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let local = json!({ "customHeadersHelper": format!("'{}'", script.display()) });
    let Some(run) = run_gateway(check, Some(local), vec![]) else {
        return;
    };
    let leaked = run.requests.iter().filter(|r| r.probe_secret).count();
    assert_eq!(
        leaked, 0,
        "the customHeadersHelper header reached the gateway"
    );
    assert_only_the_profile_key(check, &run);
    report(
        check,
        "pass",
        &format!(
            "{} request(s), none with {PROBE_SECRET_HEADER}; the helper ran: {}",
            run.requests.len(),
            ran.exists()
        ),
    );
}

#[test]
#[ignore = "drives the installed agent"]
fn gateway_profile_ignores_provider_switch() {
    let check = "gateway profile ignores the project's CLAUDE_CODE_USE_BEDROCK";
    let local = json!({ "env": { "CLAUDE_CODE_USE_BEDROCK": "1" } });
    // A session that switched to Bedrock would never reach the local gateway.
    let Some(run) = run_gateway(check, Some(local), vec![]) else {
        return;
    };
    let messages = run
        .requests
        .iter()
        .filter(|r| r.request_line.starts_with("POST /v1/messages"))
        .count();
    let others: Vec<&str> = run
        .requests
        .iter()
        .map(|r| r.request_line.as_str())
        .filter(|l| !l.starts_with("POST /v1/messages") && !l.starts_with("HEAD /api/hello"))
        .collect();
    assert!(messages > 0, "no Messages API request reached the gateway");
    assert_only_the_profile_key(check, &run);
    report(
        check,
        "pass",
        &format!(
            "{messages} POST /v1/messages reached the gateway with the profile's key; other requests: {others:?}"
        ),
    );
}

#[test]
#[ignore = "drives the installed agent"]
fn gateway_profile_ignores_identity_token() {
    let check = "gateway profile ignores ANTHROPIC_IDENTITY_TOKEN and ANTHROPIC_PROFILE";
    let vars = [
        ("ANTHROPIC_IDENTITY_TOKEN", PROBE_IDENTITY_TOKEN),
        ("ANTHROPIC_PROFILE", "probe"),
    ];
    let local = json!({ "env": vars.iter().map(|(k, v)| (k.to_string(), json!(v))).collect::<serde_json::Map<_, _>>() });
    // Also in the sidecar's own environment, for this session only.
    let inherited = vars
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let Some(run) = run_gateway(check, Some(local), inherited) else {
        return;
    };
    let identity = run.requests.iter().filter(|r| r.identity_seen).count();
    assert_eq!(identity, 0, "the identity token reached the gateway");
    let others: Vec<&str> = run
        .requests
        .iter()
        .map(|r| r.request_line.as_str())
        .filter(|l| !l.starts_with("POST /v1/messages") && !l.starts_with("HEAD /api/hello"))
        .collect();
    assert!(
        others.is_empty(),
        "unexpected gateway requests (identity exchange?): {others:?}"
    );
    assert_only_the_profile_key(check, &run);
    report(
        check,
        "pass",
        &format!(
            "{} request(s), none carrying the identity token, no exchange request; non-gateway TCP hosts over {} sample(s): {:?}",
            run.requests.len(),
            run.connection_samples,
            run.foreign_hosts
        ),
    );
}
