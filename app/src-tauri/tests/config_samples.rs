use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use peroun_config::hooks::hooks_of;
use peroun_config::limits::MAX_SAMPLE_BYTES;
use peroun_config::{ItemKind, Level};
use peroun_lib::LiveSession;
use peroun_lib::config::hooks::{hook_sample, hook_set_on_with};
use peroun_lib::config::samples::{sample_sessions_with, session_sample_with};
use peroun_lib::config::types::{
    CodeChange, ConfigDeps, ConfigEntry, ConfigState, Consent, MAX_SAMPLE_HISTORY, NoKeys,
    SessionSample, TEXT_HOOK_CHANGED, TEXT_NO_SAMPLE, TEXT_SAMPLE_PATTERN, TEXT_SAMPLE_TOO_LARGE,
    Written,
};
use peroun_lib::config::write::save_with;
use peroun_lib::viewer::access::ViewerState;
use peroun_paths::{Env, Os};
use serde_json::{Map, Value, json};

const NOW: u64 = 1_800_000_000_000;
const AGENT_SID: &str = "11111111-1111-4111-8111-111111111111";
const IN_WORK: &str = "3f9a1c2e-0000-4000-8000-00000000000a";
const ELSEWHERE: &str = "7b2d4e6f-0000-4000-8000-00000000000b";
const ACP: &str = "c0ffee00-0000-4000-8000-00000000000c";
const NOT_OPEN: &str = "This session is not open for this hook";
const SCRATCH: &str = "<scratch>";
const TRANSCRIPT: &str = "<scratch>/transcript.jsonl";
const MASK: &str = "•••";

fn host_os() -> Os {
    if cfg!(target_os = "macos") {
        Os::Macos
    } else if cfg!(windows) {
        Os::Windows
    } else {
        Os::Linux
    }
}

fn quiet(_: &Written) {}

fn n<T: TryInto<usize>>(v: T) -> usize
where
    T::Error: std::fmt::Debug,
{
    v.try_into().unwrap()
}

struct Agrees;

impl Consent for Agrees {
    fn confirm_code(&self, _changes: &[CodeChange]) -> bool {
        true
    }
    fn confirm_secret(&self, _names: &[String]) -> bool {
        true
    }
    fn confirm_run(&self, _command: &str, _shell: &str) -> bool {
        false
    }
}

fn live(key: &str, cwd: &Path, agent_id: Option<&str>) -> LiveSession {
    LiveSession {
        key: key.to_string(),
        cwd: cwd.to_string_lossy().into_owned(),
        resume_id: None,
        agent_session_id: None,
        profile_id: None,
        permission_mode: None,
        state: "ready".to_string(),
        agent_id: agent_id.map(str::to_string),
        model: None,
    }
}

struct Rig {
    _tmp: tempfile::TempDir,
    root: PathBuf,
    home: PathBuf,
    work: PathBuf,
    elsewhere: PathBuf,
    env: Env,
    known: Vec<PathBuf>,
    state: ConfigState,
    viewer: ViewerState,
    consent: Agrees,
    live: Vec<LiveSession>,
}

impl Rig {
    fn new() -> Rig {
        let tmp = tempfile::Builder::new()
            .prefix("cfg-samples")
            .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
            .unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        let home = root.join("home");
        let work = root.join("work");
        let elsewhere = root.join("elsewhere");
        let app = root.join("app-data");
        for dir in [
            &home.join(".claude"),
            &work.join(".claude"),
            &elsewhere,
            &app,
        ] {
            fs::create_dir_all(dir).unwrap();
        }
        let mut vars = HashMap::new();
        vars.insert("PATH".to_string(), "/usr/bin:/bin".to_string());
        vars.insert("HOME".to_string(), home.to_str().unwrap().to_string());
        let env = Env {
            os: host_os(),
            home: home.clone(),
            vars,
            path: Vec::new(),
        };
        let state = ConfigState::new(app.join("config-backups"), app.join("agent-config.json"));
        let live = vec![
            live(IN_WORK, &work, None),
            live(ELSEWHERE, &elsewhere, None),
            live(ACP, &work, Some("fake-acp-agent")),
        ];
        Rig {
            _tmp: tmp,
            root,
            known: vec![work.clone()],
            home,
            work,
            elsewhere,
            env,
            state,
            viewer: ViewerState::default(),
            consent: Agrees,
            live,
        }
    }

    fn deps(&self) -> ConfigDeps<'_> {
        ConfigDeps {
            env: &self.env,
            known: &self.known,
            state: &self.state,
            viewer: &self.viewer,
            consent: &self.consent,
            live: &self.live,
            announce: &quiet,
            now_ms: NOW,
            keys: &NoKeys,
        }
    }

    fn settings(&self, level: Level) -> (PathBuf, Option<PathBuf>) {
        match level {
            Level::User => (self.home.join(".claude").join("settings.json"), None),
            Level::Project => (
                self.work.join(".claude").join("settings.json"),
                Some(self.work.clone()),
            ),
            _ => panic!("no settings file for this level"),
        }
    }

    fn issue(&self, path: &Path, level: Level, folder: Option<PathBuf>, hooks: &Value) -> String {
        let value = json!({ "hooks": hooks });
        let text = serde_json::to_string_pretty(&value).unwrap();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, format!("{text}\n")).unwrap();
        let item = self.state.ids.issue(ConfigEntry {
            path: fs::canonicalize(path).unwrap(),
            level,
            kind: ItemKind::Settings,
            folder: folder.clone(),
        });
        let key = hooks_of(level, folder.as_deref(), &value)[0].key.clone();
        format!("{item}/{key}")
    }

    fn hook(&self, level: Level, event: &str, matcher: Option<&str>) -> String {
        let (path, folder) = self.settings(level);
        self.issue(&path, level, folder, &one(event, matcher))
    }

    fn managed_hook(&self) -> String {
        let path = self.root.join("managed").join("managed-settings.json");
        self.issue(
            &path,
            Level::Managed,
            None,
            &one("PreToolUse", Some("Bash")),
        )
    }

    fn off_record(&self) -> String {
        let id = self.hook(Level::Project, "PreToolUse", Some("Bash"));
        let preview = hook_set_on_with(&self.deps(), &id, false).unwrap_or_else(|e| panic!("{e}"));
        let preview = serde_json::to_value(preview).unwrap();
        let preview_id = preview["previewId"].as_str().unwrap().to_string();
        let saved = serde_json::to_value(save_with(&self.deps(), &preview_id).unwrap()).unwrap();
        assert_eq!(saved["kind"], "saved", "{saved}");
        let (item, key) = id.split_once('/').unwrap();
        format!("{item}/off-{key}")
    }

    fn listed(&self, id: &str) -> Vec<(String, String)> {
        let mut found: Vec<(String, String)> = sample_sessions_with(&self.deps(), id)
            .unwrap_or_else(|e| panic!("{id}: {e}"))
            .into_iter()
            .map(|s| (s.key, s.label))
            .collect();
        found.sort();
        found
    }

    fn sample(&self, id: &str, key: &str, entries: &[Value]) -> Result<SessionSample, String> {
        let history = |asked: &str| -> Result<Vec<Value>, String> {
            if asked == key {
                Ok(entries.to_vec())
            } else {
                Err(format!("fake: no history for {asked}"))
            }
        };
        session_sample_with(&self.deps(), &history, id, key)
    }

    fn taken(&self, id: &str, key: &str, entries: &[Value]) -> (Value, Option<String>) {
        let answer = self
            .sample(id, key, entries)
            .unwrap_or_else(|e| panic!("{id}: {e}"));
        assert!(answer.sample.contains('\n'), "not pretty-printed");
        let value = serde_json::from_str(&answer.sample).unwrap_or_else(|e| panic!("{e}"));
        (value, answer.note)
    }

    fn value(&self, id: &str, key: &str, entries: &[Value]) -> Value {
        self.taken(id, key, entries).0
    }

    fn recorded(&self, id: &str) -> Value {
        let text = hook_sample(&self.deps(), id).unwrap_or_else(|e| panic!("{id}: {e}"));
        serde_json::from_str(&text).unwrap()
    }
}

fn one(event: &str, matcher: Option<&str>) -> Value {
    let mut group =
        json!({ "hooks": [{ "type": "command", "command": format!("echo fake-{event}") }] });
    if let Some(m) = matcher {
        group["matcher"] = json!(m);
    }
    let mut hooks = Map::new();
    hooks.insert(event.to_string(), json!([group]));
    Value::Object(hooks)
}

// `base` with `fields` set over it.
fn with(base: &Value, fields: Value) -> Value {
    let mut out = base.clone();
    for (k, v) in fields.as_object().unwrap() {
        out[k] = v.clone();
    }
    out
}

fn entries(events: Vec<Value>) -> Vec<Value> {
    events
        .into_iter()
        .enumerate()
        .map(|(i, event)| json!({ "seq": i + 1, "event": event }))
        .collect()
}

fn ready(mode: &str) -> Value {
    json!({ "kind": "ready", "agentSessionId": AGENT_SID, "model": "fake-model-two",
        "permissionMode": mode, "cwd": "/home/someone/fake-project", "mcpServers": [],
        "slashCommands": ["compact"] })
}

fn prompt(text: &str) -> Value {
    json!({ "kind": "userPrompt", "text": text })
}

fn call(id: &str, name: &str, input: Value) -> Value {
    json!({ "kind": "assistantMessage", "messageId": format!("msg_{id}"),
        "blocks": [{ "type": "toolUse", "id": id, "name": name, "input": input }], "nextIndex": 1 })
}

fn result(id: &str, text: &str, is_error: bool) -> Value {
    json!({ "kind": "toolResult", "toolUseId": id, "text": text, "isError": is_error })
}

fn answer(text: &str) -> Value {
    json!({ "kind": "turnEnd", "isError": false, "durationMs": 100, "costUsd": 0.0001,
        "text": text })
}

fn task(id: &str, kind: &str, status: &str, agent_type: &str, summary: &str) -> Value {
    json!({ "kind": "task", "task": { "taskId": id, "status": status, "description": "Fake task",
        "kind": kind, "subagentType": agent_type, "toolUseId": "toolu_fake_task",
        "backgrounded": false, "lastToolName": null, "summary": summary, "tokens": 15,
        "toolUses": 0, "durationMs": 32 } })
}

fn other() -> Value {
    json!({ "kind": "other", "type": "system/status" })
}

// Model, effort, mode and window as the newest events give them.
fn basics() -> Vec<Value> {
    vec![
        prompt("fake prompt"),
        json!({ "kind": "models", "models": [], "current": "default", "effort": "high" }),
        ready("default"),
        json!({ "kind": "modeChanged", "mode": "acceptEdits" }),
        json!({ "kind": "contextUsage", "usedTokens": 11, "windowTokens": 400_000 }),
    ]
}

fn from_basics() -> Value {
    json!({ "session_id": AGENT_SID, "permission_mode": "acceptEdits", "model": "fake-model-two",
        "effort": { "level": "high" }, "context_window": { "context_window_size": 400_000 } })
}

// The line is TEXT_NO_SAMPLE with the event's name in its placeholder.
fn says_nothing_to_sample(answer: Result<SessionSample, String>, event: &str) {
    let line = match answer {
        Err(line) => line,
        Ok(s) => panic!("{event}: a sample was built: {}", s.sample),
    };
    assert!(line.contains(event), "{line}");
    let mut fragments = Vec::new();
    let mut current = String::new();
    let mut inside = false;
    for c in TEXT_NO_SAMPLE.chars() {
        match c {
            '{' => {
                inside = true;
                fragments.push(std::mem::take(&mut current));
            }
            '}' if inside => inside = false,
            _ if !inside => current.push(c),
            _ => {}
        }
    }
    fragments.push(current);
    let mut rest = line.as_str();
    for fragment in fragments.iter().filter(|f| !f.is_empty()) {
        let at = rest
            .find(fragment.as_str())
            .unwrap_or_else(|| panic!("{line:?} is not {TEXT_NO_SAMPLE:?}"));
        rest = &rest[at + fragment.len()..];
    }
}

#[test]
fn sessions_listed_by_reach() {
    let rig = Rig::new();
    let user = rig.hook(Level::User, "PreToolUse", Some("Bash"));
    assert_eq!(
        rig.listed(&user),
        [
            (IN_WORK.to_string(), "work · 3f9a1c2e".to_string()),
            (ELSEWHERE.to_string(), "elsewhere · 7b2d4e6f".to_string()),
        ]
    );
    let project = rig.hook(Level::Project, "PreToolUse", Some("Bash"));
    assert_eq!(
        rig.listed(&project),
        [(IN_WORK.to_string(), "work · 3f9a1c2e".to_string())]
    );
    let stop = rig.hook(Level::Project, "Stop", None);
    let keys: Vec<String> = rig.listed(&stop).into_iter().map(|(k, _)| k).collect();
    assert_eq!(keys, [IN_WORK]);
}

#[test]
fn managed_off_and_plugin_hooks_list_none() {
    let rig = Rig::new();
    let managed = rig.managed_hook();
    assert!(rig.listed(&managed).is_empty());
    let off = rig.off_record();
    assert!(rig.listed(&off).is_empty());
    assert!(rig.listed("plg-1/fake-key").is_empty());

    let item = rig
        .hook(Level::User, "PreToolUse", Some("Bash"))
        .split_once('/')
        .unwrap()
        .0
        .to_string();
    let missing = format!("{item}/fake-missing-key");
    for unknown in ["cfg-999999/fake-key", missing.as_str()] {
        let answer = sample_sessions_with(&rig.deps(), unknown);
        assert_eq!(
            answer.err().as_deref(),
            Some(TEXT_HOOK_CHANGED),
            "{unknown}"
        );
    }
}

fn three_calls() -> Vec<Value> {
    let mut events = basics();
    events.extend([
        call(
            "toolu_fake_0001",
            "Bash",
            json!({ "command": "echo fake-one", "description": "Run fake one" }),
        ),
        result("toolu_fake_0001", "Exit code 1", true),
        call(
            "toolu_fake_0002",
            "Read",
            json!({ "file_path": "/tmp/fake-notes.txt" }),
        ),
        result("toolu_fake_0002", "fake notes", false),
        call(
            "toolu_fake_0003",
            "Bash",
            json!({ "command": "echo fake-two", "description": "Run fake two" }),
        ),
        result("toolu_fake_0003", "fake-two", false),
        answer("fake done"),
    ]);
    entries(events)
}

#[test]
fn tool_samples_take_the_newest_matching_call() {
    let rig = Rig::new();
    let history = three_calls();
    let read = json!({ "tool_name": "Read", "tool_input": { "file_path": "/tmp/fake-notes.txt" } });
    let bash = json!({ "tool_name": "Bash",
        "tool_input": { "command": "echo fake-two", "description": "Run fake two" } });
    let bash_stdout = json!({ "stdout": "fake-two", "stderr": "", "interrupted": false,
        "isImage": false, "noOutputExpected": false });
    let cases = [
        (
            "PreToolUse",
            "Read",
            with(&read, json!({ "tool_use_id": "toolu_fake_0002" })),
        ),
        (
            "PreToolUse",
            "Bash|Read",
            with(&bash, json!({ "tool_use_id": "toolu_fake_0003" })),
        ),
        (
            "PreToolUse",
            "Bash",
            with(&bash, json!({ "tool_use_id": "toolu_fake_0003" })),
        ),
        ("PermissionRequest", "Read", read.clone()),
        ("PermissionRequest", "Read|Bash", bash.clone()),
        (
            "PostToolUse",
            "Read",
            with(
                &read,
                json!({ "tool_use_id": "toolu_fake_0002", "tool_response": "fake notes" }),
            ),
        ),
        (
            "PostToolUse",
            "Bash|Read",
            with(
                &bash,
                json!({ "tool_use_id": "toolu_fake_0003", "tool_response": bash_stdout }),
            ),
        ),
        (
            "PostToolUseFailure",
            "Bash",
            json!({ "tool_name": "Bash",
                "tool_input": { "command": "echo fake-one", "description": "Run fake one" },
                "tool_use_id": "toolu_fake_0001", "error": "Exit code 1", "is_interrupt": false }),
        ),
    ];
    for (event, matcher, fields) in cases {
        let id = rig.hook(Level::Project, event, Some(matcher));
        let recorded = rig.recorded(&id);
        let (got, note) = rig.taken(&id, IN_WORK, &history);
        let want = with(&with(&recorded, from_basics()), fields);
        assert_eq!(got, want, "{event} {matcher}");
        assert_eq!(note, None, "{event} {matcher}");
        assert_eq!(got["cwd"], SCRATCH);
        assert_eq!(got["transcript_path"], TRANSCRIPT);
        if event == "PermissionRequest" {
            assert!(got.get("tool_use_id").is_none(), "{got}");
        }
    }
}

#[test]
fn pattern_matchers_take_the_newest_call_and_say_so() {
    let rig = Rig::new();
    let mut events = basics();
    events.extend([
        call("toolu_fake_0001", "Bash", json!({ "command": "echo fake" })),
        result("toolu_fake_0001", "fake", false),
        call(
            "toolu_fake_0002",
            "Read",
            json!({ "file_path": "/tmp/fake-notes.txt" }),
        ),
        result("toolu_fake_0002", "fake notes", false),
    ]);
    let history = entries(events);
    let cases: [(Option<&str>, &str, Option<&str>); 8] = [
        (
            Some("Bash(.*)"),
            "toolu_fake_0002",
            Some(TEXT_SAMPLE_PATTERN),
        ),
        (Some(".*"), "toolu_fake_0002", Some(TEXT_SAMPLE_PATTERN)),
        (Some("Bash"), "toolu_fake_0001", None),
        (Some("mcp__fake__tool|Bash"), "toolu_fake_0001", None),
        (Some("Read"), "toolu_fake_0002", None),
        (Some("*"), "toolu_fake_0002", None),
        (Some(""), "toolu_fake_0002", None),
        (None, "toolu_fake_0002", None),
    ];
    for (matcher, taken, said) in cases {
        let id = rig.hook(Level::Project, "PreToolUse", matcher);
        let (got, note) = rig.taken(&id, IN_WORK, &history);
        assert_eq!(got["tool_use_id"], taken, "{matcher:?}");
        assert_eq!(note.as_deref(), said, "{matcher:?}");
    }
}

#[test]
fn prompt_samples_take_the_newest_prompt() {
    let mut rig = Rig::new();
    rig.live[0].permission_mode = Some("plan".to_string());
    let id = rig.hook(Level::Project, "UserPromptSubmit", None);
    let recorded = rig.recorded(&id);

    let bare = entries(vec![
        prompt("fake prompt one"),
        answer("fake answer"),
        prompt("fake prompt two"),
    ]);
    let want = with(
        &recorded,
        json!({ "prompt": "fake prompt two", "session_id": IN_WORK, "permission_mode": "plan" }),
    );
    assert_eq!(rig.value(&id, IN_WORK, &bare), want);

    let mut events = basics();
    events.extend([answer("fake answer"), prompt("fake prompt three"), other()]);
    let want = with(
        &recorded,
        json!({ "prompt": "fake prompt three", "session_id": AGENT_SID,
            "permission_mode": "acceptEdits" }),
    );
    let (got, note) = rig.taken(&id, IN_WORK, &entries(events));
    assert_eq!(got, want);
    assert_eq!(note, None);
    assert_eq!(got["cwd"], SCRATCH);
    assert_eq!(got["transcript_path"], TRANSCRIPT);
}

#[test]
fn stop_samples_take_the_newest_answer() {
    let mut rig = Rig::new();
    let mut events = basics();
    events.extend([
        answer("fake answer one"),
        task(
            "a-fake-0001",
            "subagent",
            "completed",
            "fake-reviewer",
            "fake summary one",
        ),
        prompt("fake prompt two"),
        task(
            "a-fake-0002",
            "subagent",
            "completed",
            "fake-writer",
            "fake summary two",
        ),
        task(
            "a-fake-0003",
            "subagent",
            "running",
            "fake-runner",
            "fake summary three",
        ),
        task(
            "a-fake-0004",
            "shell",
            "completed",
            "fake-shell",
            "fake summary four",
        ),
        answer("fake answer two"),
        other(),
    ]);
    let history = entries(events);

    let stop = rig.hook(Level::Project, "Stop", None);
    let want = with(
        &with(&rig.recorded(&stop), from_basics()),
        json!({ "last_assistant_message": "fake answer two", "stop_hook_active": false }),
    );
    assert_eq!(rig.value(&stop, IN_WORK, &history), want);

    let sub = rig.hook(Level::Project, "SubagentStop", None);
    let want = with(
        &with(&rig.recorded(&sub), from_basics()),
        json!({ "agent_id": "a-fake-0002", "agent_type": "fake-writer",
            "last_assistant_message": "fake summary two", "stop_hook_active": false,
            "agent_transcript_path": "<scratch>/subagents/agent-a-fake-0002.jsonl" }),
    );
    assert_eq!(rig.value(&sub, IN_WORK, &history), want);

    // What the history lacks stays as the recorded sample has it.
    rig.live[0].permission_mode = Some("plan".to_string());
    let stop = rig.hook(Level::Project, "Stop", None);
    let lone = entries(vec![answer("fake lone answer")]);
    let recorded = rig.recorded(&stop);
    let got = rig.value(&stop, IN_WORK, &lone);
    let want = with(
        &recorded,
        json!({ "last_assistant_message": "fake lone answer", "stop_hook_active": false,
            "session_id": IN_WORK, "permission_mode": "plan" }),
    );
    assert_eq!(got, want);
    for kept in ["model", "effort", "context_window"] {
        assert_eq!(got[kept], recorded[kept], "{kept}");
    }
}

const NOT_COMPARED: [&str; 7] = [
    "cwd",
    "transcript_path",
    "agent_transcript_path",
    "prompt_id",
    "duration_ms",
    "is_interrupt",
    "permission_suggestions",
];

fn history_cases() -> Vec<(String, Value)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/config/history");
    let mut cases: Vec<(String, Value)> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| {
            let path = e.ok()?.path();
            let keep = path.extension()? == "json";
            keep.then_some(path)
        })
        .map(|path| {
            let text = fs::read_to_string(&path).unwrap();
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            (name, serde_json::from_str(&text).unwrap())
        })
        .collect();
    cases.sort_by(|a, b| a.0.cmp(&b.0));
    cases
}

fn compared(v: &Value) -> Map<String, Value> {
    let mut map = v.as_object().unwrap().clone();
    for key in NOT_COMPARED {
        map.remove(key);
    }
    map
}

fn result_text(history: &[Value], tool_use_id: &str) -> Value {
    history
        .iter()
        .map(|e| &e["event"])
        .find(|e| e["kind"] == "toolResult" && e["toolUseId"] == tool_use_id)
        .map(|e| e["text"].clone())
        .unwrap_or_else(|| panic!("no result for {tool_use_id}"))
}

#[test]
fn fixture_turns_give_the_agents_inputs() {
    let rig = Rig::new();
    let cases = history_cases();
    let names: Vec<&str> = cases.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["plain", "subagent", "tool-call", "tool-failure"]);
    let mut checked = 0;
    for (case, fixture) in &cases {
        let history = fixture["history"].as_array().unwrap().clone();
        for input in fixture["inputs"].as_array().unwrap() {
            let event = input["hook_event_name"].as_str().unwrap();
            let matcher = input["tool_name"].as_str();
            let id = rig.hook(Level::Project, event, matcher);
            let (got, note) = rig.taken(&id, IN_WORK, &history);
            let what = format!("{case} {event}");
            assert_eq!(note, None, "{what}");
            let mut want = compared(input);
            let mut have = compared(&got);
            if input["tool_name"] == "Agent" && event == "PostToolUse" {
                let id = input["tool_use_id"].as_str().unwrap();
                assert_eq!(
                    have.remove("tool_response"),
                    Some(result_text(&history, id))
                );
                want.remove("tool_response");
            }
            assert_eq!(Value::Object(have), Value::Object(want), "{what}");
            assert_eq!(got["cwd"], SCRATCH, "{what}");
            assert_eq!(got["transcript_path"], TRANSCRIPT, "{what}");
            if event == "SubagentStop" {
                let agent = got["agent_id"].as_str().unwrap();
                let path = format!("<scratch>/subagents/agent-{agent}.jsonl");
                assert_eq!(got["agent_transcript_path"], path.as_str(), "{what}");
            }
            checked += 1;
        }
    }
    assert_eq!(checked, 16);
}

#[test]
fn other_events_keep_the_recorded_sample() {
    let rig = Rig::new();
    let history = history_cases()[0].1["history"].as_array().unwrap().clone();
    for event in ["PreCompact", "SessionStart"] {
        let id = rig.hook(Level::Project, event, None);
        says_nothing_to_sample(rig.sample(&id, IN_WORK, &history), event);
        assert_eq!(rig.recorded(&id)["hook_event_name"], event);
    }
}

#[test]
fn samples_keep_scratch_paths() {
    let rig = Rig::new();
    let mut events = basics();
    events.extend([
        call("toolu_fake_0001", "Bash", json!({ "command": "echo fake" })),
        result("toolu_fake_0001", "fake", false),
        task(
            "a-fake-0001",
            "subagent",
            "completed",
            "fake-reviewer",
            "fake summary",
        ),
        answer("fake answer"),
    ]);
    let history = entries(events);
    let folders = [
        rig.root.to_str().unwrap().to_string(),
        rig.work.to_str().unwrap().to_string(),
        rig.elsewhere.to_str().unwrap().to_string(),
        "/home/someone".to_string(),
    ];
    for event in [
        "PreToolUse",
        "PostToolUse",
        "UserPromptSubmit",
        "Stop",
        "SubagentStop",
    ] {
        let id = rig.hook(Level::User, event, None);
        for key in [IN_WORK, ELSEWHERE] {
            let answer = rig
                .sample(&id, key, &history)
                .unwrap_or_else(|e| panic!("{event}: {e}"));
            let got: Value = serde_json::from_str(&answer.sample).unwrap();
            assert_eq!(got["cwd"], SCRATCH, "{event} {key}");
            assert_eq!(got["transcript_path"], TRANSCRIPT, "{event} {key}");
            for folder in &folders {
                assert!(
                    !answer.sample.contains(folder.as_str()),
                    "{event} names {folder}"
                );
            }
        }
    }
}

#[test]
fn session_samples_are_capped() {
    let rig = Rig::new();
    let id = rig.hook(Level::Project, "PreToolUse", Some("Bash"));
    let history = |pad: usize| {
        let input = json!({ "command": "echo fake", "pad": "x".repeat(pad) });
        entries(vec![call("toolu_fake_0001", "Bash", input)])
    };
    let small = rig.sample(&id, IN_WORK, &history(1)).unwrap();
    let rest = small.sample.len() - 1;
    let max = n(MAX_SAMPLE_BYTES);
    assert!(rest < max);
    let fits = rig
        .sample(&id, IN_WORK, &history(max - rest))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(fits.sample.len(), max);
    let over = rig.sample(&id, IN_WORK, &history(max - rest + 1));
    assert_eq!(over.err().as_deref(), Some(TEXT_SAMPLE_TOO_LARGE));
}

#[test]
fn history_read_is_capped() {
    let rig = Rig::new();
    let id = rig.hook(Level::Project, "PreToolUse", Some("Read"));
    let cap = n(MAX_SAMPLE_HISTORY);
    let history = |after: usize| {
        let mut events = vec![call(
            "toolu_fake_old",
            "Read",
            json!({ "file_path": "/tmp/fake" }),
        )];
        events.extend((0..after).map(|_| other()));
        entries(events)
    };
    let edge = history(cap - 1);
    assert_eq!(edge.len(), cap);
    assert_eq!(
        rig.value(&id, IN_WORK, &edge)["tool_use_id"],
        "toolu_fake_old"
    );
    let past = history(cap);
    says_nothing_to_sample(rig.sample(&id, IN_WORK, &past), "PreToolUse");
}

#[test]
fn no_matching_entry_says_so() {
    let rig = Rig::new();
    let mut events = basics();
    events.extend([
        call("toolu_fake_0001", "Bash", json!({ "command": "echo fake" })),
        result("toolu_fake_0001", "fake", false),
        call(
            "toolu_fake_0002",
            "Read",
            json!({ "file_path": "/tmp/fake" }),
        ),
        task(
            "a-fake-0001",
            "subagent",
            "running",
            "fake-reviewer",
            "fake summary",
        ),
    ]);
    let tools = entries(events);
    let cases: [(&str, Option<&str>, &[Value]); 7] = [
        ("PreToolUse", Some("Write"), &tools),
        ("PostToolUse", Some("Read"), &tools),
        ("PostToolUseFailure", Some("Bash"), &tools),
        ("Stop", None, &tools),
        ("SubagentStop", None, &tools),
        ("UserPromptSubmit", None, &[]),
        ("PreToolUse", None, &[]),
    ];
    for (event, matcher, history) in cases {
        let id = rig.hook(Level::Project, event, matcher);
        says_nothing_to_sample(rig.sample(&id, IN_WORK, history), event);
    }
}

#[test]
fn unknown_session_is_refused() {
    let rig = Rig::new();
    let history = three_calls();
    let user = rig.hook(Level::User, "PreToolUse", Some("Bash"));
    for key in ["fake-session-gone", ACP] {
        let answer = rig.sample(&user, key, &history);
        assert_eq!(answer.err().as_deref(), Some(NOT_OPEN), "{key}");
    }
    let project = rig.hook(Level::Project, "PreToolUse", Some("Bash"));
    for key in ["fake-session-gone", ACP, ELSEWHERE] {
        let answer = rig.sample(&project, key, &history);
        assert_eq!(answer.err().as_deref(), Some(NOT_OPEN), "{key}");
    }
    assert!(rig.sample(&project, IN_WORK, &history).is_ok());
}

const TOKEN: &str = "FAKE_TOKEN_0000aaaa1111bbbb2222cccc";
const SAMPLE_CHILD: &str = "PEROUN_FAKE_SAMPLE_CHILD";

// Runs again in a child process so that whatever the call prints is captured.
#[test]
fn session_samples_keep_the_history_values() {
    if std::env::var_os(SAMPLE_CHILD).is_none() {
        let name = "session_samples_keep_the_history_values";
        let out = Command::new(std::env::current_exe().unwrap())
            .args([name, "--exact", "--nocapture", "--test-threads=1"])
            .env(SAMPLE_CHILD, "1")
            .output()
            .unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let shown = text.replace(TOKEN, "<token>");
        assert!(out.status.success(), "{shown}");
        assert!(text.contains("1 passed"), "{shown}");
        assert!(!text.contains(TOKEN), "a captured line holds the token");
        return;
    }
    let rig = Rig::new();
    let command = format!("curl -H 'Authorization: Bearer {TOKEN}' http://127.0.0.1:9/fake");
    let mut events = basics();
    events.extend([
        call(
            "toolu_fake_0001",
            "Bash",
            json!({ "command": command.clone(), "description": "Fake call" }),
        ),
        result("toolu_fake_0001", &format!("fake reply {TOKEN}"), false),
    ]);
    let history = entries(events);
    let pre = rig.hook(Level::Project, "PreToolUse", Some("Bash"));
    let answer = rig.sample(&pre, IN_WORK, &history).expect("a sample");
    assert!(answer.sample.contains(TOKEN));
    assert!(!answer.sample.contains(MASK));
    let got: Value = serde_json::from_str(&answer.sample).expect("JSON");
    assert!(got["tool_input"]["command"] == command.as_str());
    let post = rig.hook(Level::Project, "PostToolUse", Some("Bash"));
    let answer = rig.sample(&post, IN_WORK, &history).expect("a sample");
    let got: Value = serde_json::from_str(&answer.sample).expect("JSON");
    assert!(got["tool_response"]["stdout"] == format!("fake reply {TOKEN}").as_str());
    assert!(!answer.sample.contains(MASK));
}
