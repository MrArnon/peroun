#![cfg(windows)]

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use peroun_config::hooks::{HookShell, hooks_of};
use peroun_config::{ItemKind, Level};
use peroun_lib::config::run::{RunInput, Shell, hook_run_with, hook_shell, run_vars, run_with};
use peroun_lib::config::types::{
    CodeChange, ConfigDeps, ConfigEntry, ConfigState, Consent, HookRun, NoKeys, RunOutcome,
    TEXT_NO_SHELL, Written,
};
use peroun_lib::viewer::access::ViewerState;
use peroun_paths::{Env, Os};
use serde_json::{Value, json};

fn cmd() -> Shell {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    Shell {
        program: PathBuf::from(root).join(r"System32\cmd.exe"),
        args: vec!["/D".to_string(), "/C".to_string()],
        label: "cmd.exe".to_string(),
    }
}

fn vars() -> Vec<(String, String)> {
    let keep = ["SystemRoot", "PATH", "PATHEXT", "ComSpec", "TEMP", "TMP"];
    let source: Vec<(String, String)> = keep
        .iter()
        .filter_map(|k| std::env::var(k).ok().map(|v| (k.to_string(), v)))
        .collect();
    run_vars(&source)
}

fn run(command: &str, event: &str, mask: Vec<String>, limit: Duration) -> HookRun {
    let temp = tempfile::tempdir().unwrap();
    let shell = cmd();
    run_with(RunInput {
        command,
        event,
        sample: "{}",
        vars: vars(),
        mask,
        shell: &shell,
        temp: temp.path(),
        limit,
    })
    .unwrap()
}

#[test]
fn a_command_runs_through_the_given_shell() {
    let out = run("echo started", "Stop", Vec::new(), Duration::from_secs(60));
    assert_eq!(out.code, Some(0), "{out:?}");
    assert!(out.stdout.contains("started"), "{out:?}");
    assert_eq!(out.outcome, RunOutcome::Continues);
    assert!(!out.timed_out && !out.still_open);
}

#[test]
fn exit_two_blocks_and_values_are_masked() {
    let out = run(
        "echo fake-secret-value-0001 & exit /b 2",
        "PreToolUse",
        vec!["fake-secret-value-0001".to_string()],
        Duration::from_secs(60),
    );
    assert_eq!(out.code, Some(2), "{out:?}");
    assert_eq!(out.outcome, RunOutcome::Blocks);
    assert!(!out.stdout.contains("fake-secret-value-0001"), "{out:?}");
}

#[test]
fn a_slow_command_is_stopped_at_its_limit() {
    let start = Instant::now();
    let out = run(
        "ping -n 120 127.0.0.1 >nul",
        "Stop",
        Vec::new(),
        Duration::from_secs(2),
    );
    assert!(out.timed_out, "{out:?}");
    assert_eq!(out.outcome, RunOutcome::Error);
    assert!(
        start.elapsed() < Duration::from_secs(60),
        "{:?}",
        start.elapsed()
    );
}

const NOW: u64 = 1_800_000_000_000;
const SAMPLE: &str = r#"{"hook_event_name":"PreToolUse","cwd":"<scratch>"}"#;
const PS_ARGS: [&str; 5] = [
    "-NoProfile",
    "-NonInteractive",
    "-ExecutionPolicy",
    "Bypass",
    "-Command",
];

fn from_runner(name: &str, fallback: &str) -> PathBuf {
    PathBuf::from(std::env::var(name).unwrap_or_else(|_| fallback.to_string()))
}

fn system_root() -> PathBuf {
    from_runner("SystemRoot", r"C:\Windows")
}

fn runner_bash() -> PathBuf {
    from_runner("ProgramFiles", r"C:\Program Files").join(r"Git\bin\bash.exe")
}

fn runner_pwsh_dir() -> PathBuf {
    from_runner("ProgramFiles", r"C:\Program Files").join(r"PowerShell\7")
}

fn s(path: &Path) -> String {
    path.to_str().unwrap().to_string()
}

fn touch(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, b"").unwrap();
}

fn same(a: &Path, b: &Path) -> bool {
    matches!((fs::canonicalize(a), fs::canonicalize(b)), (Ok(x), Ok(y)) if x == y)
}

fn scratch() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("cfg-win")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .unwrap()
}

fn env_with(home: &Path, path_name: &str, path: &[PathBuf], vars: &[(&str, String)]) -> Env {
    let joined = std::env::join_paths(path).unwrap();
    let mut map = HashMap::new();
    map.insert(path_name.to_string(), joined.to_str().unwrap().to_string());
    map.insert("HOME".to_string(), s(home));
    for (name, value) in vars {
        map.insert((*name).to_string(), value.clone());
    }
    Env {
        os: Os::Windows,
        home: home.to_path_buf(),
        vars: map,
        path: path.to_vec(),
    }
}

fn chosen(env: &Env, kind: HookShell) -> Shell {
    hook_shell(env, kind).unwrap_or_else(|e| panic!("{kind:?}: {e}"))
}

fn assert_shell(env: &Env, kind: HookShell, program: &Path, args: &[&str], label: &str) {
    let shell = chosen(env, kind);
    let found = shell.program.display().to_string();
    assert!(
        same(&shell.program, program),
        "{kind:?}: {found}, not {}",
        program.display()
    );
    assert_eq!(shell.args, args, "{kind:?}");
    assert_eq!(shell.label, label, "{kind:?}");
}

fn quiet(_: &Written) {}

#[derive(Default)]
struct Fake {
    runs: Mutex<Vec<(String, String)>>,
}

impl Consent for Fake {
    fn confirm_code(&self, _changes: &[CodeChange]) -> bool {
        true
    }
    fn confirm_secret(&self, _names: &[String]) -> bool {
        true
    }
    fn confirm_run(&self, command: &str, shell: &str) -> bool {
        let asked = (command.to_string(), shell.to_string());
        self.runs.lock().unwrap().push(asked);
        true
    }
}

struct Rig {
    _tmp: tempfile::TempDir,
    k: PathBuf,
    temp: PathBuf,
    env: Env,
    known: Vec<PathBuf>,
    state: ConfigState,
    viewer: ViewerState,
    consent: Fake,
}

impl Rig {
    fn new(path: &[PathBuf], extra: &[(&str, String)]) -> Rig {
        let tmp = scratch();
        let base = tmp.path().to_path_buf();
        let home = base.join("home");
        let local = base.join("local");
        let temp = base.join("run");
        let k = fs::canonicalize(&base).unwrap().join("alpha-project");
        let app = base.join("app-data");
        for dir in [&home, &local, &temp, &k.join(".claude"), &app] {
            fs::create_dir_all(dir).unwrap();
        }
        let mut vars = vec![
            ("SystemRoot", s(&system_root())),
            ("USERPROFILE", s(&home)),
            ("TEMP", s(&local)),
            ("TMP", s(&local)),
            ("APPDATA", s(&local)),
            ("LOCALAPPDATA", s(&local)),
        ];
        vars.extend(extra.iter().cloned());
        let env = env_with(&home, "Path", path, &vars);
        let state = ConfigState::new(app.join("config-backups"), app.join("agent-config.json"));
        Rig {
            _tmp: tmp,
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

    fn write(&self, hooks: &[(&str, Option<&str>, Option<u64>)]) {
        let list: Vec<Value> = hooks
            .iter()
            .map(|(command, shell, timeout)| {
                let mut hook = json!({ "type": "command", "command": command });
                if let Some(shell) = shell {
                    hook["shell"] = json!(shell);
                }
                if let Some(timeout) = timeout {
                    hook["timeout"] = json!(timeout);
                }
                hook
            })
            .collect();
        let value = json!({ "hooks": { "PreToolUse": [{ "matcher": "Bash", "hooks": list }] } });
        let text = serde_json::to_string_pretty(&value).unwrap();
        fs::write(self.settings(), format!("{text}\n")).unwrap();
    }

    fn id(&self, command: &str) -> String {
        let item = self.state.ids.issue(ConfigEntry {
            path: fs::canonicalize(self.settings()).unwrap(),
            level: Level::Project,
            kind: ItemKind::Settings,
            folder: Some(self.k.clone()),
        });
        let text = fs::read_to_string(self.settings()).unwrap();
        let value: Value = serde_json::from_str(&text).unwrap();
        let hook = hooks_of(Level::Project, Some(&self.k), &value)
            .into_iter()
            .find(|h| h.command.as_deref() == Some(command))
            .unwrap_or_else(|| panic!("no {command}"));
        format!("{item}/{}", hook.key)
    }

    fn ran(&self, command: &str) -> HookRun {
        hook_run_with(&self.deps(), &self.temp, &self.id(command), SAMPLE)
            .unwrap_or_else(|e| panic!("{command}: {e}"))
            .unwrap_or_else(|| panic!("{command}: cancelled"))
    }

    fn asked(&self) -> Vec<(String, String)> {
        self.consent.runs.lock().unwrap().clone()
    }
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn scratch_left(temp: &Path) -> Vec<String> {
    fs::read_dir(temp)
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|name| name.starts_with("hook-run-"))
        .collect()
}

fn alive(pid: &str) -> bool {
    let out = Command::new(system_root().join(r"System32\tasklist.exe"))
        .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).contains(&format!("\"{pid}\""))
}

fn gone(pid: &str) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(10) {
        if !alive(pid) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = Command::new(system_root().join(r"System32\taskkill.exe"))
        .args(["/F", "/T", "/PID", pid])
        .status();
    false
}

#[test]
fn windows_git_bash_from_the_variable() {
    let tmp = scratch();
    let base = tmp.path();
    let home = base.join("home");
    let named = base.join(r"named\bash.exe");
    touch(&named);
    let git = base.join(r"other\Git");
    touch(&git.join(r"cmd\git.exe"));
    touch(&git.join(r"bin\bash.exe"));
    let path = [git.join("cmd")];
    let with = |value: String| {
        env_with(
            &home,
            "Path",
            &path,
            &[("CLAUDE_CODE_GIT_BASH_PATH", value)],
        )
    };
    for kind in [HookShell::Bash, HookShell::Default] {
        assert_shell(&with(s(&named)), kind, &named, &["-c"], "bash.exe");
    }
    for skipped in [
        r"named\bash.exe".to_string(),
        s(&base.join(r"absent\bash.exe")),
    ] {
        let env = with(skipped);
        assert_shell(
            &env,
            HookShell::Bash,
            &git.join(r"bin\bash.exe"),
            &["-c"],
            "bash.exe",
        );
    }

    let bash = runner_bash();
    let rig = Rig::new(&[], &[("CLAUDE_CODE_GIT_BASH_PATH", s(&bash))]);
    rig.write(&[("exit 2", None, None)]);
    let run = rig.ran("exit 2");
    assert_eq!(run.code, Some(2), "{run:?}");
    assert_eq!(run.outcome, RunOutcome::Blocks, "{run:?}");
    assert_eq!(run.shell.as_deref(), Some("bash.exe"));
    let asked = rig.asked();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0].0, "exit 2");
    assert!(same(Path::new(&asked[0].1), &bash), "{asked:?}");
}

#[test]
fn windows_git_bash_from_git_on_path() {
    let tmp = scratch();
    let base = tmp.path();
    let home = base.join("home");
    let empty = base.join("empty");
    fs::create_dir_all(&empty).unwrap();
    let git = base.join(r"tools\Git");
    touch(&git.join(r"cmd\git.exe"));
    touch(&git.join(r"bin\bash.exe"));
    let path = [empty.clone(), git.join("cmd")];
    let pathext = [("PATHEXT", ".COM".to_string())];
    for name in ["Path", "PATH", "path"] {
        let env = env_with(&home, name, &path, &pathext);
        for kind in [HookShell::Bash, HookShell::Default] {
            assert_shell(&env, kind, &git.join(r"bin\bash.exe"), &["-c"], "bash.exe");
        }
    }

    let upper = base.join(r"upper\Git");
    touch(&upper.join(r"CMD\GIT.EXE"));
    touch(&upper.join(r"BIN\BASH.EXE"));
    let env = env_with(&home, "Path", &[upper.join("CMD")], &[]);
    let shell = chosen(&env, HookShell::Bash);
    let found = shell.program.display().to_string();
    assert!(
        same(&shell.program, &upper.join(r"BIN\BASH.EXE")),
        "{found}"
    );
    assert_eq!(shell.args, ["-c"]);
    assert!(
        shell.label.eq_ignore_ascii_case("bash.exe"),
        "{}",
        shell.label
    );
}

#[test]
fn windows_git_bash_from_the_install_folders() {
    let tmp = scratch();
    let base = tmp.path();
    let home = base.join("home");
    let pf = base.join("pf");
    let pf86 = base.join("pf86");
    fs::create_dir_all(&pf).unwrap();
    fs::create_dir_all(&pf86).unwrap();
    let ps = base.join("ps");
    touch(&ps.join("pwsh.exe"));
    let vars = [("ProgramFiles", s(&pf)), ("ProgramFiles(x86)", s(&pf86))];
    let env = env_with(&home, "Path", std::slice::from_ref(&ps), &vars);

    assert_eq!(hook_shell(&env, HookShell::Bash).err(), Some(TEXT_NO_SHELL));
    let pwsh = ps.join("pwsh.exe");
    assert_shell(&env, HookShell::Default, &pwsh, &PS_ARGS, "pwsh.exe");

    let x86 = pf86.join(r"Git\bin\bash.exe");
    touch(&x86);
    for kind in [HookShell::Bash, HookShell::Default] {
        assert_shell(&env, kind, &x86, &["-c"], "bash.exe");
    }
    let first = pf.join(r"Git\bin\bash.exe");
    touch(&first);
    for kind in [HookShell::Bash, HookShell::Default] {
        assert_shell(&env, kind, &first, &["-c"], "bash.exe");
    }
}

#[test]
fn windows_powershell_without_git() {
    let tmp = scratch();
    let base = tmp.path();
    let home = base.join("home");
    let ps = base.join("ps");
    let on_path = ps.join("pwsh.exe");
    touch(&on_path);
    let env = env_with(&home, "Path", std::slice::from_ref(&ps), &[]);
    for kind in [HookShell::Default, HookShell::PowerShell] {
        assert_shell(&env, kind, &on_path, &PS_ARGS, "pwsh.exe");
    }

    let pf = base.join("pf");
    let sr = base.join("sr");
    fs::create_dir_all(&pf).unwrap();
    fs::create_dir_all(&sr).unwrap();
    let vars = [("ProgramFiles", s(&pf)), ("SystemRoot", s(&sr))];
    let fallback = |path: &[PathBuf]| env_with(&home, "Path", path, &vars);
    assert_eq!(
        hook_shell(&fallback(&[]), HookShell::PowerShell).err(),
        Some(TEXT_NO_SHELL)
    );
    let legacy = sr.join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    touch(&legacy);
    for kind in [HookShell::Default, HookShell::PowerShell] {
        assert_shell(&fallback(&[]), kind, &legacy, &PS_ARGS, "powershell.exe");
    }
    let preview = pf.join(r"PowerShell\7-preview\pwsh.exe");
    touch(&preview);
    assert_shell(
        &fallback(&[]),
        HookShell::PowerShell,
        &preview,
        &PS_ARGS,
        "pwsh.exe",
    );
    let seven = pf.join(r"PowerShell\7\pwsh.exe");
    touch(&seven);
    assert_shell(
        &fallback(&[]),
        HookShell::PowerShell,
        &seven,
        &PS_ARGS,
        "pwsh.exe",
    );
    let env = fallback(std::slice::from_ref(&ps));
    for kind in [HookShell::Default, HookShell::PowerShell] {
        assert_shell(&env, kind, &on_path, &PS_ARGS, "pwsh.exe");
    }
}

#[test]
fn windows_powershell_arguments() {
    let tmp = scratch();
    let ps = tmp.path().join("ps");
    touch(&ps.join("pwsh.exe"));
    let env = env_with(
        &tmp.path().join("home"),
        "Path",
        std::slice::from_ref(&ps),
        &[],
    );
    assert_eq!(chosen(&env, HookShell::PowerShell).args, PS_ARGS);

    let rig = Rig::new(&[runner_pwsh_dir()], &[]);
    let said = "Write-Output fake-pwsh-ran";
    rig.write(&[
        ("exit 2", Some("powershell"), None),
        (said, Some("powershell"), None),
    ]);
    let run = rig.ran("exit 2");
    assert_eq!(run.code, Some(2), "{run:?}");
    assert_eq!(run.outcome, RunOutcome::Blocks, "{run:?}");
    assert_eq!(run.shell.as_deref(), Some("pwsh.exe"));
    let run = rig.ran(said);
    assert_eq!(run.code, Some(0), "{run:?}");
    assert!(run.stdout.contains("fake-pwsh-ran"), "{run:?}");
    let pwsh = runner_pwsh_dir().join("pwsh.exe");
    for (command, shell) in rig.asked() {
        assert!(same(Path::new(&shell), &pwsh), "{command}: {shell}");
    }
}

fn started(name: &str) -> String {
    let ping = system_root().join(r"System32\PING.EXE");
    format!(
        "$p = Start-Process -FilePath '{}' -ArgumentList '-n','61','127.0.0.1' -NoNewWindow \
         -PassThru -RedirectStandardOutput '..\\{name}.out' -RedirectStandardError \
         '..\\{name}.err'; Set-Content -LiteralPath '..\\{name}.pid' -Value $p.Id -Encoding ascii",
        ping.display()
    )
}

fn pid_in(path: &Path) -> String {
    let pid = read(path).trim().to_string();
    assert!(
        !pid.is_empty() && pid.chars().all(|c| c.is_ascii_digit()),
        "{pid:?}"
    );
    pid
}

#[test]
fn windows_runs_end_their_tree() {
    let rig = Rig::new(
        &[runner_pwsh_dir()],
        &[("CLAUDE_CODE_GIT_BASH_PATH", s(&runner_bash()))],
    );
    let exits = started("exits");
    // The pause lets the background `sleep` replace its forked shell before its id is read.
    let sleeps = "sleep 60 & sleep 0.5; read -r w < /proc/$!/winpid; echo \"$w\" > ../sleeps.pid; \
                  sleep 60";
    rig.write(&[
        (exits.as_str(), Some("powershell"), None),
        (sleeps, None, Some(2)),
    ]);

    let run = rig.ran(&exits);
    assert_eq!(run.code, Some(0), "{run:?}");
    assert!(!run.timed_out, "{run:?}");
    let pid = pid_in(&rig.temp.join("exits.pid"));
    assert!(gone(&pid), "the child outlived its shell's run");

    let start = Instant::now();
    let run = rig.ran(sleeps);
    assert!(run.timed_out, "{run:?}");
    assert!(
        start.elapsed() < Duration::from_secs(12),
        "{:?}",
        start.elapsed()
    );
    let pid = pid_in(&rig.temp.join("sleeps.pid"));
    assert!(gone(&pid), "the child outlived the stopped run");
    assert!(scratch_left(&rig.temp).is_empty());
}

const DROPPED: [&str; 3] = [
    "ssh_auth_sock",
    "Anthropic_Api_Key",
    "Peroun_Agent_Env_Node_Options",
];

fn dirty() -> Vec<(&'static str, String)> {
    vec![
        ("ssh_auth_sock", r"C:\fake\ssh-agent.sock".to_string()),
        ("Anthropic_Api_Key", "fake-key-0000".to_string()),
        ("Peroun_Agent_Env_Node_Options", "--fake-option".to_string()),
        ("FAKE_PLAIN", "plain".to_string()),
    ]
}

fn names_in(out: &str) -> Vec<String> {
    out.lines()
        .filter_map(|l| l.split('=').next())
        .map(|n| n.trim().to_ascii_lowercase())
        .filter(|n| !n.is_empty())
        .collect()
}

fn assert_clean(names: &[String], out: &str) {
    for name in DROPPED {
        let lower = name.to_ascii_lowercase();
        assert!(!names.contains(&lower), "{name} reached the hook: {out}");
    }
    for name in ["path", "home", "claude_project_dir"] {
        assert!(names.contains(&name.to_string()), "{name} missing: {out}");
    }
}

#[test]
fn windows_runs_clean_the_environment_in_any_case() {
    let tmp = scratch();
    let system32 = s(&system_root().join("System32"));
    let mut source: Vec<(String, String)> = dirty()
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
    source.push(("Path".to_string(), system32.clone()));
    source.push(("HOME".to_string(), s(&tmp.path().join("home"))));
    source.push(("SystemRoot".to_string(), s(&system_root())));
    let kept = run_vars(&source);
    for name in DROPPED {
        assert!(
            kept.iter().all(|(k, _)| !k.eq_ignore_ascii_case(name)),
            "{name} kept"
        );
    }
    for (name, value) in [("Path", system32.as_str()), ("FAKE_PLAIN", "plain")] {
        let found = kept
            .iter()
            .any(|(k, v)| k.eq_ignore_ascii_case(name) && v == value);
        assert!(found, "{name} dropped: {kept:?}");
    }
    assert!(
        kept.iter().any(|(k, _)| k.eq_ignore_ascii_case("HOME")),
        "{kept:?}"
    );

    let temp = tmp.path().join("run");
    fs::create_dir_all(&temp).unwrap();
    let shell = cmd();
    let run = run_with(RunInput {
        command: "set",
        event: "PreToolUse",
        sample: SAMPLE,
        vars: kept,
        mask: Vec::new(),
        shell: &shell,
        temp: &temp,
        limit: Duration::from_secs(60),
    })
    .unwrap();
    assert_eq!(run.code, Some(0), "{run:?}");
    assert_clean(&names_in(&run.stdout), &run.stdout);

    let rig = Rig::new(&[runner_pwsh_dir()], &dirty());
    let list = "Get-ChildItem Env: | ForEach-Object { $_.Name + '=' }";
    rig.write(&[(list, Some("powershell"), None)]);
    let run = rig.ran(list);
    assert_eq!(run.code, Some(0), "{run:?}");
    assert_clean(&names_in(&run.stdout), &run.stdout);
}

#[test]
fn windows_runs_stop_at_the_limit() {
    let rig = Rig::new(&[runner_pwsh_dir()], &[]);
    let command = "Start-Sleep -Seconds 60";
    let limit = 2u64;
    rig.write(&[(command, Some("powershell"), Some(limit))]);
    let start = Instant::now();
    let run = serde_json::to_value(rig.ran(command)).unwrap();
    let took = start.elapsed();
    assert!(took < Duration::from_secs(limit + 10), "{took:?}");
    assert_eq!(run["timedOut"], true, "{run}");
    assert!(run["code"].is_null(), "{run}");
    assert_eq!(run["outcome"], "error", "{run}");
    assert!(scratch_left(&rig.temp).is_empty());
}

fn plain(path: &str) -> String {
    path.trim()
        .trim_start_matches(r"\\?\")
        .replace('/', "\\")
        .to_ascii_lowercase()
}

#[test]
fn windows_runs_use_a_scratch_folder() {
    let tmp = scratch();
    let temp = tmp.path().join("run");
    fs::create_dir_all(&temp).unwrap();
    let command = concat!(
        r"more > ..\stdin.txt & cd > ..\pwd.txt & ",
        r"echo %CLAUDE_PROJECT_DIR%> ..\dir.txt & dir /b /a > ..\ls.txt"
    );
    let sample = r#"{"cwd":"<scratch>","transcript_path":"<scratch>/transcript.jsonl"}"#;
    let shell = cmd();
    let run = run_with(RunInput {
        command,
        event: "PreToolUse",
        sample,
        vars: run_vars(&[
            ("SystemRoot".to_string(), s(&system_root())),
            ("Path".to_string(), s(&system_root().join("System32"))),
        ]),
        mask: Vec::new(),
        shell: &shell,
        temp: &temp,
        limit: Duration::from_secs(60),
    })
    .unwrap();
    assert_eq!(run.code, Some(0), "{run:?}");
    let dir = read(&temp.join("dir.txt")).trim().to_string();
    assert_eq!(plain(&read(&temp.join("pwd.txt"))), plain(&dir));
    let folder = Path::new(&dir);
    let name = folder.file_name().unwrap().to_str().unwrap();
    let hex = name
        .strip_prefix("hook-run-")
        .unwrap_or_else(|| panic!("{dir}"));
    assert!(
        hex.len() == 16 && hex.chars().all(|c| c.is_ascii_hexdigit()),
        "{dir}"
    );
    assert_eq!(plain(&s(folder.parent().unwrap())), plain(&s(&temp)));
    assert_eq!(read(&temp.join("ls.txt")).trim(), "transcript.jsonl");
    let stdin: Value = serde_json::from_str(read(&temp.join("stdin.txt")).trim()).unwrap();
    assert_eq!(stdin["cwd"], dir.as_str(), "{stdin}");
    assert!(!folder.exists(), "{dir} was left");
    assert!(scratch_left(&temp).is_empty());
}
