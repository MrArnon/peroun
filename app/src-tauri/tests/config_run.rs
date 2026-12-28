use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use peroun_config::hooks::{HOOK_EVENTS, hooks_of};
use peroun_config::{ItemKind, Level};
use peroun_lib::config::hooks::hook_sample;
use peroun_lib::config::run::hook_run_with;
use peroun_lib::config::types::{
    CodeChange, ConfigDeps, ConfigEntry, ConfigState, Consent, HookRun, NoKeys, Written,
};
use peroun_lib::viewer::access::ViewerState;
use peroun_paths::{Env, Os};
use serde_json::{Map, Value, json};

const NOW: u64 = 1_800_000_000_000;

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

#[derive(Default)]
struct Fake {
    runs: Mutex<Vec<String>>,
    refuse_run: AtomicBool,
}

impl Consent for Fake {
    fn confirm_code(&self, _changes: &[CodeChange]) -> bool {
        true
    }
    fn confirm_secret(&self, _names: &[String]) -> bool {
        true
    }
    fn confirm_run(&self, command: &str, _shell: &str) -> bool {
        self.runs.lock().unwrap().push(command.to_string());
        !self.refuse_run.load(Ordering::SeqCst)
    }
}

struct Rig {
    _tmp: tempfile::TempDir,
    root: PathBuf,
    k: PathBuf,
    temp: PathBuf,
    env: Env,
    known: Vec<PathBuf>,
    state: ConfigState,
    viewer: ViewerState,
    consent: Fake,
}

impl Rig {
    fn new(extra: &[(&str, &str)]) -> Rig {
        let tmp = tempfile::Builder::new()
            .prefix("cfg-run")
            .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
            .unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        let home = root.join("home");
        fs::create_dir_all(home.join(".claude")).unwrap();
        let k = root.join("alpha-project");
        fs::create_dir_all(k.join(".claude")).unwrap();
        let temp = root.join("run");
        fs::create_dir_all(&temp).unwrap();
        let app = root.join("app-data");
        fs::create_dir_all(&app).unwrap();
        let mut vars = HashMap::new();
        vars.insert("PATH".to_string(), "/usr/bin:/bin".to_string());
        vars.insert("HOME".to_string(), home.to_str().unwrap().to_string());
        for (name, value) in extra {
            vars.insert((*name).to_string(), (*value).to_string());
        }
        let env = Env {
            os: host_os(),
            home,
            vars,
            path: Vec::new(),
        };
        let state = ConfigState::new(app.join("config-backups"), app.join("agent-config.json"));
        Rig {
            _tmp: tmp,
            root,
            known: vec![k.clone()],
            k,
            temp,
            env,
            state,
            viewer: ViewerState::default(),
            consent: Fake::default(),
        }
    }

    fn deps(&self) -> ConfigDeps<'_> {
        ConfigDeps {
            env: &self.env,
            known: &self.known,
            state: &self.state,
            viewer: &self.viewer,
            consent: &self.consent,
            live: &[],
            announce: &quiet,
            now_ms: NOW,
            keys: &NoKeys,
        }
    }

    fn settings(&self) -> PathBuf {
        self.k.join(".claude").join("settings.json")
    }

    fn write(&self, hooks: Value) {
        let text = serde_json::to_string_pretty(&json!({ "hooks": hooks })).unwrap();
        fs::write(self.settings(), format!("{text}\n")).unwrap();
    }

    fn item(&self) -> String {
        self.state.ids.issue(ConfigEntry {
            path: fs::canonicalize(self.settings()).unwrap(),
            level: Level::Project,
            kind: ItemKind::Settings,
            folder: Some(self.k.clone()),
        })
    }

    fn id(&self, command: &str) -> String {
        let text = fs::read_to_string(self.settings()).unwrap();
        let value: Value = serde_json::from_str(&text).unwrap();
        let hooks = hooks_of(Level::Project, Some(&self.k), &value);
        let hook = hooks
            .into_iter()
            .find(|h| h.command.as_deref() == Some(command));
        format!(
            "{}/{}",
            self.item(),
            hook.unwrap_or_else(|| panic!("no {command}")).key
        )
    }

    fn run(&self, id: &str, sample: &str) -> Result<Option<HookRun>, String> {
        hook_run_with(&self.deps(), &self.temp, id, sample)
    }

    fn refused(&self, id: &str, sample: &str) -> String {
        match self.run(id, sample) {
            Err(line) => line,
            Ok(run) => panic!("not refused: {}", serde_json::to_value(run).unwrap()),
        }
    }

    fn asked(&self) -> Vec<String> {
        self.consent.runs.lock().unwrap().clone()
    }
}

fn one(event: &str, matcher: Option<&str>, command: &str, timeout: Option<u64>) -> Value {
    let mut hook = json!({ "type": "command", "command": command });
    if let Some(t) = timeout {
        hook["timeout"] = json!(t);
    }
    let mut group = json!({ "hooks": [hook] });
    if let Some(m) = matcher {
        group["matcher"] = json!(m);
    }
    let mut hooks = Map::new();
    hooks.insert(event.to_string(), json!([group]));
    Value::Object(hooks)
}

const COMMON: [&str; 4] = ["session_id", "transcript_path", "cwd", "hook_event_name"];

fn fixture(event: &str) -> Option<Value> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/config/hook-inputs");
    let text = fs::read_to_string(dir.join(format!("{event}.json"))).ok()?;
    Some(serde_json::from_str(&text).unwrap())
}

#[test]
fn samples_are_synthetic() {
    let rig = Rig::new(&[]);
    let mut hooks = Map::new();
    for event in HOOK_EVENTS {
        let command = format!("echo fake-{event}");
        let group = json!({ "hooks": [{ "type": "command", "command": command }] });
        hooks.insert((*event).to_string(), json!([group]));
    }
    rig.write(Value::Object(hooks));
    let machine = [
        rig.root.to_str().unwrap().to_string(),
        rig.env.home.to_str().unwrap().to_string(),
        env!("CARGO_MANIFEST_DIR").to_string(),
        env!("CARGO_TARGET_TMPDIR").to_string(),
    ];
    let mut fixtures = 0;
    for event in HOOK_EVENTS {
        let id = rig.id(&format!("echo fake-{event}"));
        let sample = hook_sample(&rig.deps(), &id).unwrap_or_else(|e| panic!("{event}: {e}"));
        let v: Value = serde_json::from_str(&sample).unwrap_or_else(|e| panic!("{event}: {e}"));
        let obj = v.as_object().unwrap_or_else(|| panic!("{event}: {sample}"));
        assert_eq!(v["cwd"], "<scratch>", "{event}");
        assert_eq!(
            v["transcript_path"], "<scratch>/transcript.jsonl",
            "{event}"
        );
        assert_eq!(v["hook_event_name"], *event, "{event}");
        assert!(v["session_id"].is_string(), "{event}");
        assert!(sample.contains('\n'), "{event}: not pretty-printed");
        for path in &machine {
            assert!(!sample.contains(path.as_str()), "{event} names {path}");
        }
        match fixture(event) {
            Some(f) => {
                fixtures += 1;
                for key in f.as_object().unwrap().keys() {
                    assert!(obj.contains_key(key), "{event} lacks {key}");
                }
            }
            None => {
                let mut keys: Vec<&str> = obj.keys().map(String::as_str).collect();
                keys.sort_unstable();
                let mut common = COMMON.to_vec();
                common.sort_unstable();
                assert_eq!(keys, common, "{event}");
            }
        }
    }
    assert_eq!(fixtures, 16);
    assert!(rig.asked().is_empty());
}

#[cfg(unix)]
mod unix {
    use std::process::Command;
    use std::time::{Duration, Instant};

    use peroun_config::hooks::HookShell;
    use peroun_config::limits::MAX_SAMPLE_BYTES;
    use peroun_lib::config::hooks::hook_set_on_with;
    use peroun_lib::config::run::{RunInput, hook_shell, run_vars, run_with};
    use peroun_lib::config::types::{
        MAX_RUN_OUTPUT_BYTES, MIN_MASKED_VALUE_CHARS, TEXT_HOOK_CHANGED, TEXT_NOT_RUNNABLE,
        TEXT_RUN_BUSY,
    };
    use peroun_lib::config::write::save_with;

    use super::*;

    const GRACE: Duration = Duration::from_secs(1);
    const SLACK: Duration = Duration::from_secs(3);
    const SAMPLE: &str = r#"{"hook_event_name":"PreToolUse","cwd":"<scratch>"}"#;
    const JWT: &str = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJmYWtlLXVzZXIifQ.ZmFrZS1zaWduYXR1cmUtMDAwMA";

    fn n<T: TryInto<usize>>(v: T) -> usize
    where
        T::Error: std::fmt::Debug,
    {
        v.try_into().unwrap()
    }

    fn json_of(run: HookRun) -> Value {
        serde_json::to_value(run).unwrap()
    }

    fn ran(r: Result<Option<HookRun>, String>) -> Value {
        json_of(
            r.unwrap_or_else(|e| panic!("{e}"))
                .expect("a run, not a cancel"),
        )
    }

    fn direct(temp: &Path, command: &str, event: &str, limit: Duration) -> Value {
        let shell = hook_shell(
            &Env {
                os: host_os(),
                home: temp.to_path_buf(),
                vars: HashMap::new(),
                path: Vec::new(),
            },
            HookShell::Default,
        )
        .unwrap();
        let input = RunInput {
            command,
            event,
            sample: SAMPLE,
            vars: vec![("PATH".to_string(), "/usr/bin:/bin".to_string())],
            mask: Vec::new(),
            shell: &shell,
            temp,
            limit,
        };
        json_of(run_with(input).unwrap_or_else(|e| panic!("{e}")))
    }

    fn scratch_left(temp: &Path) -> Vec<String> {
        fs::read_dir(temp)
            .unwrap()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|name| name.starts_with("hook-run-"))
            .collect()
    }

    fn read(path: PathBuf) -> String {
        fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    #[test]
    fn test_runs_ask_every_time() {
        let rig = Rig::new(&[]);
        let command = "echo fake-ran >> ../ran.txt";
        rig.write(one("PreToolUse", Some("Bash"), command, None));
        let id = rig.id(command);
        for _ in 0..2 {
            assert_eq!(ran(rig.run(&id, SAMPLE))["code"], 0);
        }
        assert_eq!(rig.asked(), vec![command.to_string(), command.to_string()]);
        assert_eq!(read(rig.temp.join("ran.txt")), "fake-ran\nfake-ran\n");
        rig.consent.refuse_run.store(true, Ordering::SeqCst);
        assert!(rig.run(&id, SAMPLE).unwrap().is_none());
        assert_eq!(rig.asked().len(), 3);
        assert_eq!(read(rig.temp.join("ran.txt")), "fake-ran\nfake-ran\n");
        assert!(scratch_left(&rig.temp).is_empty());
    }

    #[test]
    fn test_runs_read_the_hook_at_run_time() {
        let rig = Rig::new(&[]);
        let command = "echo fake-alpha";
        rig.write(one("PreToolUse", Some("Bash"), command, None));
        let id = rig.id(command);
        let moved = json!({ "PreToolUse": [
            { "matcher": "Edit", "hooks": [{ "type": "command", "command": "echo fake-other" }] },
            { "matcher": "Bash", "hooks": [{ "type": "command", "command": command }] }
        ] });
        fs::write(
            rig.settings(),
            serde_json::to_string(&json!({ "hooks": moved })).unwrap(),
        )
        .unwrap();
        let run = ran(rig.run(&id, SAMPLE));
        assert_eq!(run["stdout"], "fake-alpha\n");
        assert_eq!(rig.asked(), vec![command.to_string()]);

        rig.write(one("PreToolUse", Some("Bash"), "echo fake-beta", None));
        assert_eq!(rig.refused(&id, SAMPLE), TEXT_HOOK_CHANGED);
        rig.write(json!({}));
        assert_eq!(rig.refused(&id, SAMPLE), TEXT_HOOK_CHANGED);
        assert_eq!(rig.asked().len(), 1);
    }

    #[test]
    fn test_runs_use_a_scratch_folder() {
        let rig = Rig::new(&[]);
        let command = "cat > ../stdin.txt; pwd -P > ../pwd.txt; \
            printf '%s' \"$CLAUDE_PROJECT_DIR\" > ../dir.txt; ls -A > ../ls.txt; \
            wc -c < transcript.jsonl | tr -d ' \\n' > ../size.txt";
        let sample = r#"{"cwd":"<scratch>","transcript_path":"<scratch>/transcript.jsonl"}"#;
        let shell = hook_shell(&rig.env, HookShell::Default).unwrap();
        assert_eq!(shell.program, Path::new("/bin/sh"));
        assert_eq!(shell.args, vec!["-c".to_string()]);
        let input = RunInput {
            command,
            event: "PreToolUse",
            sample,
            vars: run_vars(&[("PATH".to_string(), "/usr/bin:/bin".to_string())]),
            mask: Vec::new(),
            shell: &shell,
            temp: &rig.temp,
            limit: Duration::from_secs(20),
        };
        let run = json_of(run_with(input).unwrap());
        assert_eq!(run["code"], 0, "{run}");
        let dir = read(rig.temp.join("dir.txt"));
        assert_eq!(read(rig.temp.join("pwd.txt")).trim_end(), dir);
        let prefix = format!("{}/hook-run-", rig.temp.display());
        let hex = dir.strip_prefix(&prefix).unwrap_or_else(|| panic!("{dir}"));
        assert!(
            hex.len() == 16 && hex.chars().all(|c| c.is_ascii_hexdigit()),
            "{dir}"
        );
        assert_eq!(read(rig.temp.join("ls.txt")), "transcript.jsonl\n");
        assert_eq!(read(rig.temp.join("size.txt")), "0");
        let stdin: Value = serde_json::from_str(&read(rig.temp.join("stdin.txt"))).unwrap();
        assert_eq!(stdin["cwd"], dir.as_str());
        assert_eq!(stdin["transcript_path"], format!("{dir}/transcript.jsonl"));
        assert!(scratch_left(&rig.temp).is_empty());
    }

    const DROPPED: [&str; 13] = [
        "API_TOKEN",
        "FOO",
        "ANTHROPIC_API_KEY",
        "CLAUDE_CODE_USE_BEDROCK",
        "ANTHROPIC_UNIX_SOCKET",
        "CLAUDECODE",
        "CLAUDE_CODE_ENTRYPOINT",
        "PEROUN_AGENT_ENV_NODE_OPTIONS",
        "NODE_OPTIONS",
        "SSH_AUTH_SOCK",
        "SSH_AGENT_PID",
        "GPG_AGENT_INFO",
        "ALPHA_AGENT_SOCK",
    ];

    fn dirty() -> Vec<(&'static str, &'static str)> {
        vec![
            ("API_TOKEN", "fake-token-value-0000"),
            ("FOO", JWT),
            ("ANTHROPIC_API_KEY", "fake-key-0000"),
            ("CLAUDE_CODE_USE_BEDROCK", "1"),
            ("ANTHROPIC_UNIX_SOCKET", "/tmp/fake-model.sock"),
            ("CLAUDECODE", "1"),
            ("CLAUDE_CODE_ENTRYPOINT", "fake-entry"),
            ("PEROUN_AGENT_ENV_NODE_OPTIONS", "--fake-option"),
            ("NODE_OPTIONS", "--fake-option"),
            ("SSH_AUTH_SOCK", "/tmp/fake-ssh.sock"),
            ("SSH_AGENT_PID", "4242"),
            ("GPG_AGENT_INFO", "/tmp/fake-gpg:1:1"),
            ("ALPHA_AGENT_SOCK", "/tmp/fake-alpha.sock"),
            ("FAKE_PLAIN", "plain"),
        ]
    }

    #[test]
    fn test_runs_clean_the_environment() {
        let mut source: Vec<(String, String)> = dirty()
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        source.push(("PATH".to_string(), "/usr/bin:/bin".to_string()));
        source.push(("HOME".to_string(), "/tmp/fake-home".to_string()));
        let kept = run_vars(&source);
        for name in DROPPED {
            assert!(kept.iter().all(|(k, _)| k != name), "{name} kept");
        }
        for (name, value) in [
            ("PATH", "/usr/bin:/bin"),
            ("HOME", "/tmp/fake-home"),
            ("FAKE_PLAIN", "plain"),
        ] {
            assert!(
                kept.iter().any(|(k, v)| k == name && v == value),
                "{name} dropped"
            );
        }

        let rig = Rig::new(&dirty());
        rig.write(one("PreToolUse", Some("Bash"), "env", None));
        let run = ran(rig.run(&rig.id("env"), SAMPLE));
        let out = run["stdout"].as_str().unwrap();
        let names: Vec<&str> = out.lines().filter_map(|l| l.split('=').next()).collect();
        for name in DROPPED {
            assert!(!names.contains(&name), "{name} reached the hook: {out}");
        }
        for name in ["PATH", "HOME", "CLAUDE_PROJECT_DIR"] {
            assert!(names.contains(&name), "{name} missing: {out}");
        }
    }

    fn alive(pid: &str) -> bool {
        if cfg!(target_os = "linux") {
            // A zombie left for a container's first process to reap counts as gone.
            let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
            let state = stat.rsplit(')').next().unwrap_or_default().trim_start();
            return !stat.is_empty() && !state.starts_with('Z');
        }
        let probe = Command::new("kill").args(["-0", pid]).output().unwrap();
        probe.status.success()
    }

    fn gone(pid: &str) -> bool {
        let start = Instant::now();
        while start.elapsed() < SLACK {
            if !alive(pid) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    }

    #[test]
    fn test_runs_stop_at_the_limit() {
        let rig = Rig::new(&[]);
        let limit = Duration::from_secs(1);
        let start = Instant::now();
        let command = "sleep 30 & echo $! > ../child.pid; sleep 30";
        let run = direct(&rig.temp, command, "PreToolUse", limit);
        assert!(
            start.elapsed() < limit + GRACE + GRACE + SLACK,
            "{:?}",
            start.elapsed()
        );
        assert_eq!(run["timedOut"], true, "{run}");
        assert!(run["code"].is_null(), "{run}");
        assert_eq!(run["outcome"], "error");
        let pid = read(rig.temp.join("child.pid"));
        assert!(gone(pid.trim()), "the child sleep outlived the run");
        assert!(scratch_left(&rig.temp).is_empty());
    }

    #[test]
    fn test_run_output_is_capped() {
        let rig = Rig::new(&[]);
        let mib = 1_048_576usize;
        let command = format!("yes a | head -c {mib}; yes b | head -c {mib} >&2");
        let start = Instant::now();
        let run = direct(&rig.temp, &command, "PreToolUse", Duration::from_secs(30));
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "{:?}",
            start.elapsed()
        );
        let keep = n(MAX_RUN_OUTPUT_BYTES);
        assert_eq!(
            run["code"],
            0,
            "{}",
            run["stderr"].as_str().unwrap_or_default().len()
        );
        assert_eq!(run["timedOut"], false);
        assert_eq!(run["stdout"].as_str().unwrap().len(), keep);
        assert_eq!(run["stderr"].as_str().unwrap().len(), keep);
        assert!(run["stdout"].as_str().unwrap().starts_with("a\na\n"));
        assert!(run["stderr"].as_str().unwrap().starts_with("b\nb\n"));
        assert_eq!(run["stdoutCut"], json!(mib - keep));
        assert_eq!(run["stderrCut"], json!(mib - keep));
    }

    #[test]
    fn a_held_output_never_holds_the_run() {
        let rig = Rig::new(&[]);
        // A child in its own group keeps the output open after the hook's own group ends; `set -m`
        // cannot make one without a terminal, and the hook waits until the child has left its group.
        let held = "perl -e 'setpgrp(0,0); open(my $f, q(>), q(../held.pid)); print $f $$; close $f; \
                    exec @ARGV' sleep 30 & while [ ! -s ../held.pid ]; do sleep 0.01; done; echo started";
        let limit = 10u64;
        let hooks = json!({ "PreToolUse": [{ "matcher": "Bash", "hooks": [
            { "type": "command", "command": held, "timeout": limit },
            { "type": "command", "command": "echo again" }
        ] }] });
        rig.write(hooks);
        let start = Instant::now();
        let run = ran(rig.run(&rig.id(held), SAMPLE));
        let took = start.elapsed();
        assert!(
            took < Duration::from_secs(limit) + GRACE + GRACE + SLACK,
            "{took:?}"
        );
        assert_eq!(run["stillOpen"], true, "{run}");
        assert!(run["stdout"].as_str().unwrap().contains("started"), "{run}");
        let again = ran(rig.run(&rig.id("echo again"), SAMPLE));
        assert_eq!(again["stdout"], "again\n");
        assert_eq!(again["stillOpen"], false);
        if let Ok(pid) = fs::read_to_string(rig.temp.join("held.pid")) {
            let _ = Command::new("kill").args(["-9", pid.trim()]).status();
        }
    }

    #[test]
    fn outcomes_follow_exit_codes() {
        let rig = Rig::new(&[]);
        let limit = Duration::from_secs(20);
        let cases = [
            ("true", "PreToolUse", json!(0), "continues"),
            ("echo fake context", "PreToolUse", json!(0), "continues"),
            ("echo fake context", "UserPromptSubmit", json!(0), "context"),
            ("echo fake context", "SessionStart", json!(0), "context"),
            (
                "printf '%s' '{\"continue\":true}'",
                "UserPromptSubmit",
                json!(0),
                "continues",
            ),
            ("true", "UserPromptSubmit", json!(0), "continues"),
            (
                "echo fake blocked >&2; exit 2",
                "PreToolUse",
                json!(2),
                "blocks",
            ),
            ("exit 1", "PreToolUse", json!(1), "error"),
        ];
        for (command, event, code, outcome) in cases {
            let run = direct(&rig.temp, command, event, limit);
            assert_eq!(run["code"], code, "{command} on {event}: {run}");
            assert_eq!(run["outcome"], outcome, "{command} on {event}: {run}");
            assert_eq!(run["timedOut"], false);
        }
    }

    #[test]
    fn decisions_are_parsed() {
        let rig = Rig::new(&[]);
        let limit = Duration::from_secs(20);
        let out = r#"{"decision":"block","reason":"fake reason","hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"deny"}}"#;
        let run = direct(
            &rig.temp,
            &format!("printf '%s' '{out}'"),
            "PreToolUse",
            limit,
        );
        let decision = run["decision"].as_str().unwrap_or_else(|| panic!("{run}"));
        for line in [
            "decision: block",
            "reason: fake reason",
            "permissionDecision: deny",
        ] {
            let found = decision.lines().any(|l| l.replace('"', "") == line);
            assert!(found, "{line} not in {decision}");
        }
        for command in ["echo not json", "printf '%s' '[1, 2]'", "true"] {
            let run = direct(&rig.temp, command, "PreToolUse", limit);
            assert!(run["decision"].is_null(), "{command}: {run}");
        }
    }

    #[test]
    fn one_test_run_at_a_time() {
        let rig = Rig::new(&[]);
        rig.write(one("PreToolUse", Some("Bash"), "echo fake-busy", None));
        let id = rig.id("echo fake-busy");
        let busy = rig.state.running.lock().unwrap();
        assert_eq!(rig.refused(&id, SAMPLE), TEXT_RUN_BUSY);
        drop(busy);
        assert!(rig.asked().is_empty());
        assert_eq!(ran(rig.run(&id, SAMPLE))["stdout"], "fake-busy\n");
    }

    #[test]
    fn managed_and_off_hooks_do_not_run() {
        let rig = Rig::new(&[]);
        let managed = rig.root.join("managed").join("managed-settings.json");
        fs::create_dir_all(managed.parent().unwrap()).unwrap();
        let hooks = one("PreToolUse", Some("Bash"), "echo fake >> ../ran.txt", None);
        let text = serde_json::to_string_pretty(&json!({ "hooks": hooks })).unwrap();
        fs::write(&managed, text).unwrap();
        let item = rig.state.ids.issue(ConfigEntry {
            path: fs::canonicalize(&managed).unwrap(),
            level: Level::Managed,
            kind: ItemKind::Settings,
            folder: None,
        });
        let value: Value = serde_json::from_str(&fs::read_to_string(&managed).unwrap()).unwrap();
        let key = hooks_of(Level::Managed, None, &value)[0].key.clone();
        assert_eq!(
            rig.refused(&format!("{item}/{key}"), SAMPLE),
            TEXT_NOT_RUNNABLE
        );

        let off = "echo fake-off >> ../ran.txt";
        let hooks = json!({ "PreToolUse": [{ "matcher": "Bash", "hooks": [
            { "type": "command", "command": off },
            { "type": "prompt", "prompt": "Say fake." }
        ] }] });
        rig.write(hooks.clone());
        let value = json!({ "hooks": hooks });
        let all = hooks_of(Level::Project, Some(&rig.k), &value);
        let prompt = format!("{}/{}", rig.item(), all[1].key);
        let only = rig.refused(&prompt, SAMPLE);
        assert_eq!(only, "Only command hooks can be test-run");
        let id = rig.id(off);
        let preview = hook_set_on_with(&rig.deps(), &id, false).unwrap();
        let preview = serde_json::to_value(preview).unwrap()["previewId"]
            .as_str()
            .unwrap()
            .to_string();
        let saved = serde_json::to_value(save_with(&rig.deps(), &preview).unwrap()).unwrap();
        assert_eq!(saved["kind"], "saved");
        let record = format!("{}/off-{}", rig.item(), all[0].key);
        assert_eq!(rig.refused(&record, SAMPLE), TEXT_NOT_RUNNABLE);
        assert!(rig.asked().is_empty());
        assert!(!rig.temp.join("ran.txt").exists());
    }

    #[test]
    fn sample_must_parse_and_fit() {
        let rig = Rig::new(&[]);
        rig.write(one("PreToolUse", Some("Bash"), "cat > /dev/null", None));
        let id = rig.id("cat > /dev/null");
        let empty = r#"{"pad":""}"#;
        let fits = format!(
            r#"{{"pad":"{}"}}"#,
            "x".repeat(n(MAX_SAMPLE_BYTES) - empty.len())
        );
        assert_eq!(fits.len(), n(MAX_SAMPLE_BYTES));
        assert_eq!(ran(rig.run(&id, &fits))["code"], 0);
        let over = format!(
            r#"{{"pad":"{}"}}"#,
            "x".repeat(n(MAX_SAMPLE_BYTES) + 1 - empty.len())
        );
        assert!(rig.run(&id, &over).is_err());
        for bad in [
            "[]",
            "[{\"cwd\":\"<scratch>\"}]",
            "{ not json",
            "\"text\"",
            "",
        ] {
            assert!(rig.run(&id, bad).is_err(), "{bad}");
        }
        assert_eq!(rig.asked().len(), 1);
    }

    #[test]
    fn test_run_output_is_masked() {
        let min = n(MIN_MASKED_VALUE_CHARS);
        let eight = format!("e{}", "8".repeat(min - 1));
        let seven = format!("s{}", "7".repeat(min - 2));
        let rig = Rig::new(&[
            ("FAKE_EIGHT", eight.as_str()),
            ("FAKE_SEVEN", seven.as_str()),
        ]);
        let command = format!("printf '%s %s %s\\n' {eight} {seven} {JWT}; echo {eight} >&2");
        rig.write(one("PreToolUse", Some("Bash"), &command, None));
        let run = ran(rig.run(&rig.id(&command), SAMPLE));
        let out = run["stdout"].as_str().unwrap();
        let err = run["stderr"].as_str().unwrap();
        assert!(!out.contains(&eight) && !err.contains(&eight), "{run}");
        assert!(!out.contains(JWT), "{run}");
        assert!(out.contains(&seven), "{run}");
        assert_eq!(out.matches("•••").count(), 2, "{run}");
        assert!(err.contains("•••"), "{run}");
    }
}

#[cfg(windows)]
mod windows {
    use std::time::Duration;

    use peroun_config::hooks::HookShell;
    use peroun_lib::config::run::TEXT_NO_WINDOWS_RUN;
    use peroun_lib::config::run::{RunInput, hook_shell, run_with};

    use super::*;

    #[test]
    fn windows_runs_use_the_probed_shell() {
        let rig = Rig::new(&[]);
        rig.write(one("PreToolUse", Some("Bash"), "echo sample", None));
        let id = rig.id("echo sample");
        let sample = r#"{"hook_event_name":"PreToolUse","cwd":"<scratch>"}"#;
        match hook_shell(&rig.env, HookShell::Default) {
            Err(line) => {
                assert_eq!(line, TEXT_NO_WINDOWS_RUN);
                assert_eq!(rig.refused(&id, sample), TEXT_NO_WINDOWS_RUN);
                assert!(rig.asked().is_empty());
            }
            Ok(shell) => {
                let input = RunInput {
                    command: "echo sample",
                    event: "PreToolUse",
                    sample,
                    vars: rig.env.vars.clone().into_iter().collect(),
                    mask: Vec::new(),
                    shell: &shell,
                    temp: &rig.temp,
                    limit: Duration::from_secs(30),
                };
                let run = serde_json::to_value(run_with(input).unwrap()).unwrap();
                assert_eq!(run["code"], 0, "{run}");
                assert!(run["stdout"].as_str().unwrap().contains("sample"), "{run}");
                let again = serde_json::to_value(rig.run(&id, sample).unwrap().unwrap()).unwrap();
                assert!(
                    again["stdout"].as_str().unwrap().contains("sample"),
                    "{again}"
                );
            }
        }
    }
}
