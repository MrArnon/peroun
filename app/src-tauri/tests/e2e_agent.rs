//! End-to-end probe against the installed agent. Every test is ignored: it starts the real
//! sidecar and the installed `claude` under a temporary home and agent config folder, never the
//! user's own, so no run reaches the user's history or keychain. Before each run the agent must
//! report the made-up key from that temporary folder. Tests that need a real model read their key
//! from `PEROUN_E2E_API_KEY` and are skipped, with a line, without it. Run with
//! `cargo nextest run -p peroun --run-ignored only --test e2e_agent` after building the sidecar
//! and `peroun-secrets`. The `gateway_*` tests, `no_model_request_before_first_prompt` and
//! `values_known_before_first_prompt` reach only a local fake gateway that answers 401, so they
//! spend no tokens; select them with `-E 'test(/^gateway_/) |
//! test(=no_model_request_before_first_prompt) | test(=values_known_before_first_prompt)'`.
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

// The crate is not a dependency of this package, so its helper is compiled in from source.
#[allow(dead_code)]
#[path = "../../../crates/peroun-test-tools/src/agent_env.rs"]
mod agent_env;
use agent_env::{AGENT_KEY_VAR, isolated_agent_env};

const CHECK_BUDGET: Duration = Duration::from_secs(60);
const PROBE_HOOK_TAG: &str = "peroun probe hook";
const NOTE_FILE: &str = "probe-note.txt";
const DUMMY_KEY: &str = "sk-peroun-probe-not-real";
const GATEWAY_PROFILE: &str = "probe-gateway";
const FOREIGN_CREDENTIAL: &str = "a credential other than the profile's key reached the gateway";
const REAL_KEY_VAR: &str = "PEROUN_E2E_API_KEY";

type Events = Arc<Mutex<Vec<(String, Value)>>>;

struct Probe {
    host: AgentHost,
    claude: PathBuf,
    events: Events,
    // Every emitted event with its sequence number, as a reattaching window would compare.
    seqs: Arc<Mutex<Vec<(String, u64, Value)>>>,
    keys: Vec<String>,
    _home: TempDir,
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
    probe_with(extra_env, None)
}

/// A probe for a test that needs a real model, or `None`, with a line, when no key is set.
fn real_probe() -> Option<Probe> {
    match std::env::var(REAL_KEY_VAR) {
        Ok(key) if !key.trim().is_empty() => Some(probe_with(vec![], Some(key))),
        _ => {
            eprintln!("skipped: set {REAL_KEY_VAR} to a key for a real model to run this test");
            None
        }
    }
}

fn probe_with(extra_env: Vec<(String, String)>, real_key: Option<String>) -> Probe {
    let home = tempfile::Builder::new()
        .prefix("peroun-e2e-home-")
        .tempdir()
        .unwrap();
    let root = fs::canonicalize(home.path()).unwrap();
    let isolated: Vec<(String, String)> = isolated_agent_env(&root)
        .into_iter()
        .map(|(k, v)| (k, v.to_string_lossy().into_owned()))
        .collect();
    let login = peroun_paths::with_login_path(Env::current(), Duration::from_secs(5));
    let node = peroun_paths::find_node(&login).expect("Node.js not found on the login PATH");
    let claude = peroun_paths::find_claude(&login).expect("claude not found on the login PATH");
    let script = sidecar_script();
    assert!(
        script.is_file(),
        "build the sidecar first: npm run --workspace sidecar build"
    );
    let path = std::env::join_paths(&login.path).expect("PATH entries cannot be joined");
    let path = path.to_string_lossy().into_owned();
    check_isolation(&claude, &path, &isolated);
    let mut spec_env = vec![("PATH".to_string(), path)];
    spec_env.extend(isolated.iter().cloned());
    if let Some(key) = real_key {
        spec_env.retain(|(k, _)| k != AGENT_KEY_VAR);
        spec_env.push((AGENT_KEY_VAR.to_string(), key));
    }
    spec_env.extend(extra_env);
    let agent_env = isolated_host_env(&login, &spec_env);
    let spec = SidecarSpec {
        node: Some(node),
        searched: login.path.clone(),
        script,
        env: spec_env,
    };
    let events: Events = Arc::default();
    let sink = Arc::clone(&events);
    let seqs: Arc<Mutex<Vec<(String, u64, Value)>>> = Arc::default();
    let seq_sink = Arc::clone(&seqs);
    let host = AgentHost::new(spec, move |name, payload| {
        if name == "agent-event" {
            let key = payload["sessionKey"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            if let Some(seq) = payload["seq"].as_u64() {
                seq_sink
                    .lock()
                    .unwrap()
                    .push((key.clone(), seq, payload["event"].clone()));
            }
            sink.lock().unwrap().push((key, payload["event"].clone()));
        }
    })
    .with_request_timeout(Duration::from_secs(45))
    .with_env(agent_env);
    Probe {
        host,
        claude,
        events,
        seqs,
        keys: Vec::new(),
        _home: home,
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

fn var<'a>(vars: &'a [(String, String)], name: &str) -> &'a str {
    vars.iter()
        .rev()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
        .unwrap_or_else(|| panic!("{name} is not set"))
}

/// The host's own view of the agent's environment: the login shell's, under the temporary home.
fn isolated_host_env(login: &Env, vars: &[(String, String)]) -> Env {
    let mut env = login.clone();
    env.home = PathBuf::from(var(vars, "HOME"));
    env.vars.extend(vars.iter().cloned());
    env
}

fn status_of(
    claude: &Path,
    path: &str,
    isolated: &[(String, String)],
    args: &[&str],
) -> Option<Value> {
    let out = Command::new(claude)
        .args(args)
        .env("PATH", path)
        .envs(isolated.iter().map(|(k, v)| (k.as_str(), v.as_str())))
        .output()
        .expect("could not ask the agent for its sign-in state");
    let text = String::from_utf8_lossy(&out.stdout);
    let (start, end) = (text.find('{')?, text.rfind('}')?);
    serde_json::from_str(text.get(start..=end)?).ok()
}

/// Panics unless the agent, given only the made-up key, reports it from the temporary folder.
fn check_isolation(claude: &Path, path: &str, isolated: &[(String, String)]) {
    let status = status_of(claude, path, isolated, &["auth", "status"])
        .or_else(|| status_of(claude, path, isolated, &["auth", "status", "--json"]))
        .expect("the agent did not report its sign-in state");
    for (field, want) in [
        ("loggedIn", json!(true)),
        ("authMethod", json!("api_key")),
        ("apiKeySource", json!(AGENT_KEY_VAR)),
    ] {
        assert_eq!(
            status[field], want,
            "refusing to run: the agent's {field} is not the made-up key's: {status}"
        );
    }
    let canon = |p: &str| fs::canonicalize(p).unwrap_or_else(|_| PathBuf::from(p));
    let reported = status["configDirectory"].as_str().unwrap_or_default();
    assert_eq!(
        canon(reported),
        canon(var(isolated, "CLAUDE_CONFIG_DIR")),
        "refusing to run: the agent's configDirectory is not the temporary folder"
    );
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
            agent_id: None,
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
    let Some(mut p) = real_probe() else {
        return;
    };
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
    let Some(mut p) = real_probe() else {
        return;
    };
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
    let Some(mut p) = real_probe() else {
        return;
    };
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
    let Some(mut p) = real_probe() else {
        return;
    };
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
    let Some(mut p) = real_probe() else {
        return;
    };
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
    let Some(mut p) = real_probe() else {
        return;
    };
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
    let Some(mut p) = real_probe() else {
        return;
    };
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
    betas: Vec<String>,
    // Only the request fields that pick the model and its reasoning; never the prompt text.
    body: Option<Value>,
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

fn header_value(head: &str, name: &str) -> Option<String> {
    head.split("\r\n")
        .skip(1)
        .take_while(|l| !l.is_empty())
        .filter_map(|l| l.split_once(':'))
        .find(|(n, _)| n.trim().eq_ignore_ascii_case(name))
        .map(|(_, v)| v.trim().to_string())
}

fn dechunk(raw: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut rest = raw;
    loop {
        let end = rest.windows(2).position(|w| w == b"\r\n")?;
        let size_text = std::str::from_utf8(&rest[..end]).ok()?;
        let size = usize::from_str_radix(size_text.split(';').next()?.trim(), 16).ok()?;
        rest = &rest[end + 2..];
        if size == 0 {
            return Some(out);
        }
        out.extend_from_slice(rest.get(..size)?);
        rest = rest.get(size + 2..)?;
    }
}

/// Reads the body that follows `head`, by `content-length` or chunked framing.
fn read_body(stream: &mut TcpStream, head: &mut Vec<u8>) -> Option<Vec<u8>> {
    let split = head.windows(4).position(|w| w == b"\r\n\r\n")? + 4;
    let text = String::from_utf8_lossy(&head[..split]).into_owned();
    let chunked = header_value(&text, "transfer-encoding")
        .is_some_and(|v| v.to_ascii_lowercase().contains("chunked"));
    let length = header_value(&text, "content-length").and_then(|v| v.parse::<usize>().ok());
    let mut body = head.split_off(split);
    let mut buf = [0u8; 16 * 1024];
    let done = |b: &[u8]| match length {
        Some(n) => b.len() >= n,
        None => chunked && b.ends_with(b"0\r\n\r\n"),
    };
    while !done(&body) && body.len() < 8 * 1024 * 1024 {
        if length.is_none() && !chunked {
            break;
        }
        match stream.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => body.extend_from_slice(&buf[..n]),
        }
    }
    if chunked { dechunk(&body) } else { Some(body) }
}

const BODY_FIELDS: [&str; 5] = [
    "model",
    "thinking",
    "output_config",
    "max_tokens",
    "context_management",
];

fn body_fields(body: &[u8]) -> Option<Value> {
    let parsed: Value = serde_json::from_slice(body).ok()?;
    let obj = parsed.as_object()?;
    let mut out = serde_json::Map::new();
    let mut keys: Vec<&String> = obj.keys().collect();
    keys.sort();
    out.insert("keys".into(), json!(keys));
    for (name, value) in obj {
        if BODY_FIELDS.contains(&name.as_str()) || name.contains("effort") {
            out.insert(name.clone(), value.clone());
        }
    }
    out.insert(
        "tools".into(),
        json!(
            obj.get("tools")
                .and_then(Value::as_array)
                .map_or(0, Vec::len)
        ),
    );
    Some(Value::Object(out))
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
        betas: Vec::new(),
        body: None,
    };
    for line in lines.take_while(|l| !l.is_empty()) {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let name = name.trim().to_ascii_lowercase();
        let value = value.trim();
        if name == "anthropic-beta" {
            req.betas
                .extend(value.split(',').map(|b| b.trim().to_string()));
        }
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
                    let mut head = read_head(&mut stream);
                    let body = read_body(&mut stream, &mut head);
                    let mut req = inspect(&head, helper_ran_before);
                    req.body = body.as_deref().and_then(body_fields);
                    sink.lock().unwrap().push(req);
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
/// the agent and every process it starts; the fake gateway is left out. Each host is tagged
/// `agent` when the agent process itself holds the connection, else with the holder's command
/// name (a user's MCP server, for example).
fn foreign_connections(gateway_port: u16) -> Vec<String> {
    let me = std::process::id().to_string();
    let ps = Command::new("ps")
        .args(["-Ao", "pid=,ppid=,args="])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let rows: Vec<(&str, &str, &str)> = ps
        .lines()
        .filter_map(|l| {
            let l = l.trim_start();
            let (pid, rest) = l.split_once(char::is_whitespace)?;
            let (ppid, args) = rest.trim_start().split_once(char::is_whitespace)?;
            Some((pid, ppid, args))
        })
        .collect();
    // The sidecar is this test's child and leads its own process group.
    let Some(group) = rows
        .iter()
        .find(|(_, ppid, args)| *ppid == me && args.contains("main.js"))
        .map(|(pid, _, _)| pid.to_string())
    else {
        return Vec::new();
    };
    let agents: Vec<&str> = rows
        .iter()
        .filter(|(_, ppid, args)| *ppid == group && args.contains(AGENT_ARGV_MARK))
        .map(|(pid, _, _)| *pid)
        .collect();
    let out = Command::new("lsof")
        .args(["-nP", "-a", "-g", &group, "-iTCP", "-Fpcn"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let gateway = format!("127.0.0.1:{gateway_port}");
    let (mut pid, mut command) = (String::new(), String::new());
    let mut hosts = Vec::new();
    for line in out.lines() {
        if let Some(p) = line.strip_prefix('p') {
            pid = p.to_string();
        } else if let Some(c) = line.strip_prefix('c') {
            command = c.to_string();
        } else if let Some((_, remote)) = line.strip_prefix('n').and_then(|n| n.split_once("->"))
            && remote != gateway
            && let Some((host, _)) = remote.rsplit_once(':')
        {
            let holder = if agents.contains(&pid.as_str()) {
                "agent".to_string()
            } else if pid == group {
                "sidecar".to_string()
            } else {
                format!("child {command}")
            };
            hosts.push(format!("{host} ({holder})"));
        }
    }
    hosts.sort();
    hosts.dedup();
    hosts
}

fn host_of(tagged: &str) -> &str {
    tagged.split_once(' ').map_or(tagged, |(h, _)| h)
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
                default_model: None,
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

fn private_ipv4(host: &str) -> bool {
    host.parse::<std::net::Ipv4Addr>()
        .is_ok_and(|ip| ip.is_private() || ip.is_loopback() || ip.is_link_local())
}

fn addresses_of(name: &str) -> Vec<String> {
    use std::net::ToSocketAddrs;
    (name, 443)
        .to_socket_addrs()
        .map(|a| a.map(|s| s.ip().to_string()).collect())
        .unwrap_or_default()
}

#[test]
#[ignore = "drives the installed agent"]
fn gateway_profile_non_model_traffic() {
    let check = "gateway profile opens no non-model traffic";
    let Some(run) = run_gateway(check, None, vec![]) else {
        return;
    };
    let anthropic: Vec<String> = ["api.anthropic.com", "claude.ai", "statsig.anthropic.com"]
        .iter()
        .flat_map(|n| addresses_of(n))
        .collect();
    let npm = addresses_of("registry.npmjs.org");
    let hosts = &run.foreign_hosts;
    let to_anthropic: Vec<&String> = hosts
        .iter()
        .filter(|h| anthropic.iter().any(|a| a == host_of(h)))
        .collect();
    let to_npm: Vec<&String> = hosts
        .iter()
        .filter(|h| npm.iter().any(|a| a == host_of(h)))
        .collect();
    let public: Vec<&String> = hosts.iter().filter(|h| !private_ipv4(host_of(h))).collect();
    let private: Vec<&String> = hosts.iter().filter(|h| private_ipv4(host_of(h))).collect();
    // Children of the agent are the user's own stdio MCP servers, which a profile keeps.
    let own = |h: &&String| h.ends_with("(agent)") || h.ends_with("(sidecar)");
    let own_public: Vec<&String> = public.iter().copied().filter(own).collect();
    let own_anthropic: Vec<&String> = to_anthropic.iter().copied().filter(own).collect();
    let own_npm: Vec<&String> = to_npm.iter().copied().filter(own).collect();
    let from_children: Vec<&String> = hosts.iter().filter(|h| h.contains("(child ")).collect();
    println!(
        "TRAFFIC {} sample(s); private hosts: {private:?}; public hosts: {public:?}; Anthropic: {to_anthropic:?}; npm: {to_npm:?}",
        run.connection_samples
    );
    assert!(run.connection_samples > 0, "no connection sample was taken");
    assert!(
        to_anthropic.is_empty(),
        "the session connected to Anthropic: {to_anthropic:?}"
    );
    assert!(
        own_anthropic.is_empty() && own_npm.is_empty(),
        "the agent reached Anthropic or npm"
    );
    assert!(
        own_public.is_empty(),
        "the agent itself connected to public hosts: {own_public:?}"
    );
    let agent_hosts: Vec<&String> = hosts.iter().filter(own).collect();
    report(
        check,
        "pass",
        &format!(
            "{} sample(s): the agent reached only the fake gateway and {agent_hosts:?} (the user's HTTP MCP servers); its stdio MCP servers reached {from_children:?}; no Anthropic host",
            run.connection_samples
        ),
    );
}

#[test]
#[ignore = "drives the installed agent"]
fn history_replays_after_reattach() {
    let check = "agent_history replays the events in order";
    let (_tmp, dir) = scratch();
    let Some(mut p) = real_probe() else {
        return;
    };
    let deadline = Instant::now() + CHECK_BUDGET;
    let key = p.start(&dir, "default", None, haiku(json!({})), None);
    let mut cursor = 0;
    let prompt = "Reply with the single word pong.";
    let outcome = p.turn(&key, &mut cursor, prompt, deadline, &mut |_| {
        deny("not needed")
    });
    if skipped_by_user_hook(check, &outcome) {
        return;
    }
    expect_ended(check, outcome);
    let mut c = 0;
    p.ready(&key, &mut c, deadline);

    let history = p.host.history(&key).expect("history failed");
    let again = p.host.history(&key).expect("history failed");
    assert_eq!(
        history, again,
        "two reads of an idle session's history differ"
    );
    let entries: Vec<(u64, Value)> = history
        .iter()
        .map(|h| (h["seq"].as_u64().expect("seq"), h["event"].clone()))
        .collect();
    assert!(
        entries.windows(2).all(|w| w[0].0 < w[1].0),
        "history is not in sequence order"
    );
    let first = &entries.first().expect("empty history").1;
    assert_eq!(
        first["kind"], "userPrompt",
        "history does not start with the prompt"
    );
    assert_eq!(first["text"], prompt);

    let emitted: Vec<(u64, Value)> = p
        .seqs
        .lock()
        .unwrap()
        .iter()
        .filter(|(k, _, _)| *k == key)
        .map(|(_, seq, e)| (*seq, e.clone()))
        .collect();
    let finished: Vec<&Value> = emitted
        .iter()
        .filter(|(_, e)| e["kind"] == "assistantMessage")
        .map(|(_, e)| &e["messageId"])
        .collect();
    let mut missing = 0;
    for (seq, e) in &emitted {
        let replaced = e["kind"] == "textDelta" && finished.contains(&&e["messageId"]);
        match entries.iter().find(|(s, _)| s == seq) {
            Some((_, h)) => assert_eq!(h, e, "history entry {seq} differs from the emitted event"),
            None if replaced => {}
            None => missing += 1,
        }
    }
    assert_eq!(
        missing, 0,
        "{missing} emitted event(s) missing from the history"
    );
    let local = entries
        .iter()
        .filter(|(s, _)| !emitted.iter().any(|(e, _)| e == s))
        .map(|(_, e)| e["kind"].as_str().unwrap_or("?").to_string())
        .collect::<Vec<_>>();
    let kinds: Vec<&str> = entries
        .iter()
        .map(|(_, e)| e["kind"].as_str().unwrap_or("?"))
        .collect();
    let pos = |k: &str| kinds.iter().position(|x| *x == k);
    assert!(
        pos("ready") < pos("assistantMessage") && pos("assistantMessage") < pos("turnEnd"),
        "ready, assistantMessage and turnEnd are out of order: {kinds:?}"
    );

    p.close_and_wait(&key, &mut cursor, Instant::now() + Duration::from_secs(10))
        .expect("no closed event");
    let after = p.host.history(&key).expect("history after close failed");
    let starts_same = after.len() >= history.len() && after[..history.len()] == history[..];
    let ends_closed = after.last().is_some_and(|h| h["event"]["kind"] == "closed");
    assert!(
        starts_same,
        "history changed its earlier entries after close"
    );
    assert!(ends_closed, "history after close does not end with closed");
    report(
        check,
        "pass",
        &format!(
            "{} entries in sequence order, starting with userPrompt; every emitted event present and equal ({} textDelta replaced by its message); local entries {local:?}; after close it ends with closed",
            entries.len(),
            emitted.len() + local.len() - entries.len()
        ),
    );
}

#[test]
#[ignore = "drives the installed agent"]
fn no_model_request_before_first_prompt() {
    let (_tmp, dir) = scratch();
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
                default_model: None,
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

    let mut p = probe(vec![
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
    ]);
    let deadline = Instant::now() + CHECK_BUDGET;
    let key = p.start(&dir, "default", None, settings, Some(GATEWAY_PROFILE));
    let mut cursor = 0;
    let commands = p
        .wait_kind(&key, &mut cursor, "commands", deadline)
        .expect("no commands event within the budget");
    assert!(
        commands["commands"].is_array(),
        "the commands event carries no list"
    );
    let mut models_cursor = 0;
    p.wait_kind(&key, &mut models_cursor, "models", deadline)
        .expect("no models event within the budget");
    // Give a stray startup request time to arrive before looking at the capture.
    std::thread::sleep(Duration::from_secs(3));
    let before = gateway.seen.lock().unwrap().len();
    assert_eq!(
        before, 0,
        "{before} request(s) reached the gateway before the first prompt"
    );

    p.host.prompt(&key, "hi").expect("prompt failed");
    let prompted = Instant::now() + Duration::from_secs(45);
    while gateway.seen.lock().unwrap().is_empty() && Instant::now() < prompted {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        !gateway.seen.lock().unwrap().is_empty(),
        "no request reached the gateway after the prompt"
    );
    let _ = p.close_and_wait(&key, &mut cursor, Instant::now() + Duration::from_secs(10));
    report(
        "no model request before the first prompt",
        "pass",
        "commands and models events arrived with no gateway request; the prompt then reached the gateway",
    );
}

struct GatewaySession {
    p: Probe,
    gateway: FakeGateway,
    key: String,
    _dirs: (TempDir, TempDir),
}

/// A gateway-profile session against the fake gateway, opened but not yet prompted.
fn gateway_session(default_model: Option<&str>) -> GatewaySession {
    gateway_session_in_mode(default_model, Some("default"))
}

/// As `gateway_session`; `None` starts it without a mode, on the user's own agent settings.
fn gateway_session_in_mode(default_model: Option<&str>, mode: Option<&str>) -> GatewaySession {
    let (scratch_dir, dir) = scratch();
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
    let profiles = ProfileStore::new(
        &work_path.join("profiles.json"),
        Box::new(MemoryStore::new()),
    );
    profiles
        .save(
            Profile {
                id: GATEWAY_PROFILE.into(),
                name: "Probe gateway".into(),
                kind: ProfileKind::Gateway {
                    base_url: format!("http://127.0.0.1:{}", gateway.port),
                },
                models: None,
                default_model: default_model.map(str::to_string),
                has_secret: false,
            },
            Some(DUMMY_KEY.into()),
        )
        .unwrap();
    let settings = profiles
        .settings_for_start(GATEWAY_PROFILE, &helper)
        .unwrap()
        .expect("a gateway profile has start settings");
    let mut p = probe(vec![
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
    ]);
    let key = match mode {
        Some(mode) => p.start(&dir, mode, None, settings, Some(GATEWAY_PROFILE)),
        None => p.start_without_mode(&dir, settings, GATEWAY_PROFILE),
    };
    GatewaySession {
        p,
        gateway,
        key,
        _dirs: (scratch_dir, work),
    }
}

struct Captured {
    open_models: Value,
    // The newest models event before the prompt, as the picker would show it.
    shown_models: Value,
    ready_model: Option<Value>,
    // Request line and body fields of every Messages API request, in arrival order.
    messages: Vec<Value>,
}

/// The offered row a person would pick for `family`, else the bare alias.
fn picker_value(models: &Value, family: &str) -> String {
    models["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m["value"].as_str())
        .find(|v| v.contains(family))
        .unwrap_or(family)
        .to_string()
}

impl GatewaySession {
    fn wait_models(&self, deadline: Instant) -> Value {
        let mut c = 0;
        self.p
            .wait_kind(&self.key, &mut c, "models", deadline)
            .expect("no models event within the budget")
    }

    /// Prompts once, waits for the first Messages API request, and closes the session.
    fn prompt_and_capture(self, open_models: Value) -> Captured {
        std::thread::sleep(Duration::from_millis(300));
        let shown_models = self
            .p
            .events
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find(|(k, e)| *k == self.key && e["kind"] == "models")
            .map_or(Value::Null, |(_, e)| e.clone());
        assert!(
            self.gateway.seen.lock().unwrap().is_empty(),
            "a request reached the gateway before the first prompt"
        );
        self.p.host.prompt(&self.key, "hi").expect("prompt failed");
        let limit = Instant::now() + Duration::from_secs(45);
        let is_messages = |r: &GatewayRequest| r.request_line.starts_with("POST /v1/messages");
        while !self.gateway.seen.lock().unwrap().iter().any(is_messages) && Instant::now() < limit {
            std::thread::sleep(Duration::from_millis(50));
        }
        // A short pause catches any request sent beside the first one.
        std::thread::sleep(Duration::from_millis(500));
        let mut c = 0;
        let ready = self.p.wait_kind(
            &self.key,
            &mut c,
            "ready",
            Instant::now() + Duration::from_secs(5),
        );
        let mut cursor = 0;
        let _ = self.p.close_and_wait(
            &self.key,
            &mut cursor,
            Instant::now() + Duration::from_secs(10),
        );
        let messages: Vec<Value> = self
            .gateway
            .seen
            .lock()
            .unwrap()
            .iter()
            .filter(|r| is_messages(r))
            .map(|r| {
                json!({
                    "request": r.request_line,
                    "betas": r.betas,
                    "body": r.body,
                })
            })
            .collect();
        for m in &messages {
            println!("CAPTURED {m}");
        }
        assert!(
            !messages.is_empty(),
            "no Messages API request reached the gateway after the prompt"
        );
        Captured {
            open_models,
            shown_models,
            ready_model: ready.map(|r| r["model"].clone()),
            messages,
        }
    }
}

impl Captured {
    /// The main-loop request: the first one that offers tools, else the first one.
    fn main_request(&self) -> &Value {
        self.messages
            .iter()
            .find(|m| m["body"]["tools"].as_u64().unwrap_or(0) > 0)
            .unwrap_or(&self.messages[0])
    }

    fn model(&self) -> String {
        self.main_request()["body"]["model"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    }

    /// The effort the main request carries, wherever the CLI puts it.
    fn effort(&self) -> Option<Value> {
        let body = &self.main_request()["body"];
        let from_config = body["output_config"]["effort"].clone();
        if !from_config.is_null() {
            return Some(from_config);
        }
        body.as_object()?
            .iter()
            .find(|(k, _)| k.contains("effort"))
            .map(|(_, v)| v.clone())
    }

    fn summary(&self) -> String {
        let main = self.main_request();
        let offered: Vec<String> = self.open_models["models"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|m| format!("{} {}", m["value"], m["effortLevels"]))
            .collect();
        format!(
            "models offered at open [{}]; models at open current {}; before the prompt the picker shows current {} effort {}; ready model {}; {} Messages request(s); main request model {}, thinking {}, output_config {}, effort {:?}, betas {}",
            offered.join(", "),
            self.open_models["current"],
            self.shown_models["current"],
            self.shown_models["effort"],
            self.ready_model.as_ref().unwrap_or(&Value::Null),
            self.messages.len(),
            main["body"]["model"],
            main["body"]["thinking"],
            main["body"]["output_config"],
            self.effort(),
            main["betas"]
        )
    }
}

#[test]
#[ignore = "drives the installed agent against a local fake gateway"]
fn gateway_default_model_applies_without_set_model() {
    let check = "the profile's Default model reaches the first request";
    let s = gateway_session(Some("haiku"));
    let open = s.wait_models(Instant::now() + CHECK_BUDGET);
    let captured = s.prompt_and_capture(open);
    let model = captured.model();
    assert!(
        model.contains("haiku"),
        "the first request carried {model:?}, not the Default model; {}",
        captured.summary()
    );
    report(check, "pass", &captured.summary());
}

#[test]
#[ignore = "drives the installed agent against a local fake gateway"]
fn gateway_set_model_outranks_the_default_model() {
    let check = "I6 a runtime setModel outranks the profile's Default model";
    let s = gateway_session(Some("haiku"));
    let deadline = Instant::now() + CHECK_BUDGET;
    let open = s.wait_models(deadline);
    s.p.host
        .set_model(&s.key, "sonnet")
        .expect("setModel before the first prompt was refused");
    let captured = s.prompt_and_capture(open);
    let model = captured.model();
    assert!(
        model.contains("sonnet"),
        "the first request carried {model:?}, not the model set at runtime; {}",
        captured.summary()
    );
    report(check, "pass", &captured.summary());
}

#[test]
#[ignore = "drives the installed agent against a local fake gateway"]
fn gateway_effort_survives_set_model() {
    let check = "effort set before a setModel reaches the first request";
    let s = gateway_session(None);
    let deadline = Instant::now() + CHECK_BUDGET;
    let open = s.wait_models(deadline);
    let sonnet = picker_value(&open, "sonnet");
    s.p.host
        .set_effort(&s.key, "low")
        .expect("setEffort before the first prompt was refused");
    s.p.host
        .set_model(&s.key, &sonnet)
        .expect("setModel before the first prompt was refused");
    let captured = s.prompt_and_capture(open);
    let model = captured.model();
    assert!(model.contains("sonnet"), "{}", captured.summary());
    assert_eq!(
        captured.effort(),
        Some(json!("low")),
        "the effort did not survive setModel; {}",
        captured.summary()
    );
    assert_eq!(
        captured.shown_models["effort"],
        "low",
        "the picker lost the effort the agent kept; {}",
        captured.summary()
    );
    report(check, "pass", &captured.summary());
}

#[test]
#[ignore = "drives the installed agent against a local fake gateway"]
fn gateway_model_and_effort_set_before_the_first_prompt() {
    let check = "setModel then setEffort before the first prompt (the restart carry)";
    let s = gateway_session(None);
    let deadline = Instant::now() + CHECK_BUDGET;
    let open = s.wait_models(deadline);
    let sonnet = picker_value(&open, "sonnet");
    s.p.host
        .set_model(&s.key, &sonnet)
        .expect("setModel before the first prompt was refused");
    s.p.host
        .set_effort(&s.key, "low")
        .expect("setEffort before the first prompt was refused");
    let captured = s.prompt_and_capture(open);
    let model = captured.model();
    assert!(model.contains("sonnet"), "{}", captured.summary());
    assert_eq!(
        captured.effort(),
        Some(json!("low")),
        "the effort set before the first prompt is missing; {}",
        captured.summary()
    );
    assert_eq!(
        captured.shown_models["effort"],
        "low",
        "the picker does not show the effort it set; {}",
        captured.summary()
    );
    report(check, "pass", &captured.summary());
}

impl Probe {
    fn start_without_mode(&mut self, cwd: &Path, settings: Value, profile: &str) -> String {
        let req = StartRequest {
            cwd: cwd.to_string_lossy().into_owned(),
            resume_id: None,
            permission_mode: None,
            profile_id: Some(profile.to_string()),
            agent_id: None,
        };
        let key = self
            .host
            .start(req, &self.claude, Some(settings))
            .unwrap_or_else(|e| panic!("start failed: {e}"));
        self.keys.push(key.clone());
        key
    }
}

#[test]
#[ignore = "drives the installed agent against a local fake gateway"]
fn values_known_before_first_prompt() {
    let check = "the current model and the settings mode are known before the first prompt";
    let s = gateway_session_in_mode(None, None);
    let deadline = Instant::now() + CHECK_BUDGET;
    let mut models_cursor = 0;
    let mut current = Value::Null;
    while current.is_null() {
        let models =
            s.p.wait_kind(&s.key, &mut models_cursor, "models", deadline)
                .expect("no models event with a current model within the budget");
        current = models["current"].clone();
    }
    let mut mode_cursor = 0;
    let settings_mode =
        s.p.wait_kind(&s.key, &mut mode_cursor, "settingsMode", deadline)
            .expect("no settingsMode event within the budget");
    let mode = settings_mode["mode"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(
        !mode.is_empty(),
        "the settingsMode event carries no mode: {settings_mode}"
    );
    // Give a stray startup request time to arrive before looking at the capture.
    std::thread::sleep(Duration::from_secs(3));
    let seen = s.gateway.seen.lock().unwrap().len();
    assert_eq!(
        seen, 0,
        "{seen} request(s) reached the gateway before the first prompt"
    );
    let mut cursor = 0;
    let _ = s.p.close_and_wait(
        &s.key,
        &mut cursor,
        Instant::now() + Duration::from_secs(10),
    );
    report(
        check,
        "pass",
        &format!("models current {current}, settingsMode {mode}, no gateway request"),
    );
}

#[test]
#[ignore = "drives the installed agent"]
fn replies_stream_before_they_complete() {
    let check = "a reply streams text before its message completes";
    let (_tmp, dir) = scratch();
    let Some(mut p) = real_probe() else {
        return;
    };
    let deadline = Instant::now() + CHECK_BUDGET;
    let key = p.start(&dir, "default", None, haiku(json!({})), None);
    let mut cursor = 0;
    let outcome = p.turn(
        &key,
        &mut cursor,
        "Write the numbers one to thirty as words, one per line.",
        deadline,
        &mut |_| deny("not needed"),
    );
    if skipped_by_user_hook(check, &outcome) {
        return;
    }
    expect_ended(check, outcome);

    let events: Vec<Value> = p
        .events
        .lock()
        .unwrap()
        .iter()
        .filter(|(k, _)| *k == key)
        .map(|(_, e)| e.clone())
        .collect();
    let holds_text = |e: &Value| {
        e["blocks"]
            .as_array()
            .is_some_and(|blocks| blocks.iter().any(|b| b["type"] == "text"))
    };
    let mut counts: Vec<(String, usize)> = Vec::new();
    let mut completed: Vec<String> = Vec::new();
    for e in &events {
        let Some(id) = e["messageId"].as_str() else {
            continue;
        };
        if completed.iter().any(|c| c == id) {
            continue;
        }
        match e["kind"].as_str().unwrap_or_default() {
            "textDelta" if e.get("thinking").is_none() => {
                match counts.iter_mut().find(|(m, _)| m == id) {
                    Some((_, n)) => *n += 1,
                    None => counts.push((id.to_string(), 1)),
                }
            }
            "assistantMessage" if holds_text(e) => completed.push(id.to_string()),
            _ => {}
        }
    }
    let streamed = counts
        .iter()
        .any(|(id, n)| *n >= 2 && completed.contains(id));
    assert!(
        streamed,
        "no message had two textDelta events before its first assistantMessage with text: {counts:?}"
    );
    report(
        check,
        "pass",
        &format!(
            "textDelta events before the first text-holding assistantMessage, per message: {counts:?}"
        ),
    );
}
