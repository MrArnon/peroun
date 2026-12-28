use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use peroun_config::hooks::{HookShell, hooks_of};
use peroun_config::{ItemKind, Level};
use peroun_lib::config::run::{hook_run_with, hook_shell};
use peroun_lib::config::types::{
    CodeChange, ConfigDeps, ConfigEntry, ConfigState, Consent, HookRun, NoKeys, TEXT_NO_SHELL,
    Written,
};
use peroun_lib::viewer::access::ViewerState;
use peroun_paths::{Env, Os};
use serde_json::{Value, json};

const NOW: u64 = 1_800_000_000_000;
const SAMPLE: &str = r#"{"hook_event_name":"PreToolUse","cwd":"<scratch>"}"#;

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

fn s(path: &Path) -> String {
    path.to_str().unwrap().to_string()
}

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

fn env_of(home: &Path, path: &[PathBuf], vars: &[(&str, String)]) -> Env {
    let joined = std::env::join_paths(path).unwrap();
    let mut map = HashMap::new();
    map.insert("PATH".to_string(), joined.to_str().unwrap().to_string());
    map.insert("HOME".to_string(), s(home));
    for (name, value) in vars {
        map.insert((*name).to_string(), value.clone());
    }
    Env {
        os: host_os(),
        home: home.to_path_buf(),
        vars: map,
        path: path.to_vec(),
    }
}

struct Rig {
    _tmp: tempfile::TempDir,
    base: PathBuf,
    home: PathBuf,
    k: PathBuf,
    temp: PathBuf,
    env: Env,
    known: Vec<PathBuf>,
    state: ConfigState,
    viewer: ViewerState,
    consent: Fake,
}

impl Rig {
    fn new() -> Rig {
        let tmp = tempfile::Builder::new()
            .prefix("cfg-shells")
            .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
            .unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        // cmd.exe cannot start in a `\\?\` folder.
        let base = if cfg!(windows) {
            tmp.path().to_path_buf()
        } else {
            root.clone()
        };
        let home = base.join("home");
        let temp = base.join("run");
        let k = root.join("alpha-project");
        let app = root.join("app-data");
        for dir in [&home, &temp, &k.join(".claude"), &app] {
            fs::create_dir_all(dir).unwrap();
        }
        let env = env_of(&home, &[], &[]);
        let state = ConfigState::new(app.join("config-backups"), app.join("agent-config.json"));
        Rig {
            _tmp: tmp,
            base,
            home,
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

    fn write(&self, hooks: &[(&str, Option<&str>)]) {
        let list: Vec<Value> = hooks
            .iter()
            .map(|(command, shell)| {
                let mut hook = json!({ "type": "command", "command": command });
                if let Some(shell) = shell {
                    hook["shell"] = json!(shell);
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

    fn run(&self, command: &str) -> Result<Option<HookRun>, String> {
        hook_run_with(&self.deps(), &self.temp, &self.id(command), SAMPLE)
    }

    fn ran(&self, command: &str) -> HookRun {
        self.run(command)
            .unwrap_or_else(|e| panic!("{command}: {e}"))
            .unwrap_or_else(|| panic!("{command}: cancelled"))
    }

    fn asked(&self) -> Vec<(String, String)> {
        self.consent.runs.lock().unwrap().clone()
    }
}

#[cfg(unix)]
const PS_ARGS: [&str; 5] = [
    "-NoProfile",
    "-NonInteractive",
    "-ExecutionPolicy",
    "Bypass",
    "-Command",
];
#[cfg(unix)]
const PS_SUFFIX: &str = "\n; if (-not $?) { if ($LASTEXITCODE -eq 2) { exit 2 } }";

#[cfg(unix)]
fn script(path: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]
#[test]
fn unix_shells_follow_the_probe() {
    let mut rig = Rig::new();
    let fake = rig.base.join("fake-bin");
    let bash_ran = rig.base.join("fake-bash-ran");
    script(
        &fake.join("bash"),
        &format!("echo ran > '{}'", bash_ran.display()),
    );
    let fake_bash = s(&fake.join("bash"));
    let vars = [
        ("SHELL", fake_bash.clone()),
        ("CLAUDE_CODE_SHELL", fake_bash),
    ];
    rig.env = env_of(&rig.home, std::slice::from_ref(&fake), &vars);
    for kind in [HookShell::Default, HookShell::Bash] {
        let shell = hook_shell(&rig.env, kind).unwrap_or_else(|e| panic!("{kind:?}: {e}"));
        assert_eq!(shell.program, Path::new("/bin/sh"), "{kind:?}");
        assert_eq!(shell.args, ["-c"], "{kind:?}");
        assert_eq!(shell.label, "/bin/sh", "{kind:?}");
    }
    let bash = "echo \"$0\"";
    let default = "echo \"$0\" fake-default";
    rig.write(&[(bash, Some("bash")), (default, None)]);
    assert_eq!(rig.ran(bash).stdout, "/bin/sh\n");
    assert_eq!(rig.ran(default).stdout, "/bin/sh fake-default\n");
    assert!(!bash_ran.exists(), "the bash on PATH ran");

    let both = rig.base.join("ps-both");
    let only = rig.base.join("ps-only");
    let record = rig.base.join("pwsh-args");
    let powershell_ran = rig.base.join("fake-powershell-ran");
    let keep = format!(
        "for a in \"$@\"; do printf '%s\\000' \"$a\"; done > '{}'",
        record.display()
    );
    script(&both.join("pwsh"), &keep);
    let mark = format!("echo ran > '{}'", powershell_ran.display());
    script(&both.join("powershell"), &mark);
    script(&only.join("powershell"), "exit 0");
    let shell = hook_shell(
        &env_of(&rig.home, std::slice::from_ref(&only), &[]),
        HookShell::PowerShell,
    )
    .unwrap_or_else(|e| panic!("powershell only: {e}"));
    assert_eq!(shell.program, only.join("powershell"));
    assert_eq!(shell.args, PS_ARGS);
    assert_eq!(shell.label, "powershell");

    rig.env = env_of(&rig.home, std::slice::from_ref(&both), &[]);
    let shell = hook_shell(&rig.env, HookShell::PowerShell).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(shell.program, both.join("pwsh"));
    assert_eq!(shell.args, PS_ARGS);
    assert_eq!(shell.label, "pwsh");
    let command = "Write-Output fake-pwsh";
    rig.write(&[(command, Some("powershell"))]);
    let run = rig.ran(command);
    assert_eq!(run.code, Some(0), "{run:?}");
    let text = fs::read_to_string(&record).unwrap();
    let args: Vec<&str> = text
        .strip_suffix('\0')
        .unwrap_or(&text)
        .split('\0')
        .collect();
    let mut expected: Vec<String> = PS_ARGS.iter().map(|a| (*a).to_string()).collect();
    expected.push(format!("{command}{PS_SUFFIX}"));
    assert_eq!(args, expected);
    assert!(
        !powershell_ran.exists(),
        "powershell ran though pwsh is there"
    );
}

#[test]
fn no_shell_found_says_so() {
    let rig = Rig::new();
    // On Unix the agent runs `bash` hooks through `/bin/sh`, so only PowerShell can be missing.
    let (kind, field) = if cfg!(windows) {
        (HookShell::Bash, "bash")
    } else {
        (HookShell::PowerShell, "powershell")
    };
    assert_eq!(hook_shell(&rig.env, kind).err(), Some(TEXT_NO_SHELL));
    if cfg!(windows) {
        for other in [HookShell::Default, HookShell::PowerShell] {
            assert_eq!(
                hook_shell(&rig.env, other).err(),
                Some(TEXT_NO_SHELL),
                "{other:?}"
            );
        }
    } else {
        let sh = hook_shell(&rig.env, HookShell::Bash).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(sh.program, Path::new("/bin/sh"));
    }
    let command = "echo fake-never > ../never.txt";
    rig.write(&[(command, Some(field))]);
    assert_eq!(rig.run(command).err(), Some(TEXT_NO_SHELL.to_string()));
    assert!(rig.asked().is_empty(), "{:?}", rig.asked());
    assert!(!rig.temp.join("never.txt").exists());
}

#[cfg(unix)]
#[test]
fn run_answers_name_the_shell() {
    let mut rig = Rig::new();
    let ps = rig.base.join("ps");
    script(&ps.join("pwsh"), "echo fake-pwsh-ran");
    rig.env = env_of(&rig.home, std::slice::from_ref(&ps), &[]);
    let bash = "echo fake-sh-ran";
    let default = "echo fake-default-ran";
    let pwsh = "Write-Output fake-ps";
    rig.write(&[
        (bash, Some("bash")),
        (default, None),
        (pwsh, Some("powershell")),
    ]);
    let run = rig.ran(bash);
    assert_eq!(
        (
            run.shell.as_deref().unwrap_or_default(),
            run.stdout.as_str()
        ),
        ("/bin/sh", "fake-sh-ran\n")
    );
    let run = rig.ran(default);
    assert_eq!(
        (
            run.shell.as_deref().unwrap_or_default(),
            run.stdout.as_str()
        ),
        ("/bin/sh", "fake-default-ran\n")
    );
    let run = rig.ran(pwsh);
    assert_eq!(
        (
            run.shell.as_deref().unwrap_or_default(),
            run.stdout.as_str()
        ),
        ("pwsh", "fake-pwsh-ran\n")
    );
    let expected = vec![
        (bash.to_string(), "/bin/sh".to_string()),
        (default.to_string(), "/bin/sh".to_string()),
        (pwsh.to_string(), s(&ps.join("pwsh"))),
    ];
    assert_eq!(rig.asked(), expected);
}

#[cfg(windows)]
fn from_runner(name: &str, fallback: &str) -> PathBuf {
    PathBuf::from(std::env::var(name).unwrap_or_else(|_| fallback.to_string()))
}

#[cfg(windows)]
fn same(a: &Path, b: &Path) -> bool {
    matches!((fs::canonicalize(a), fs::canonicalize(b)), (Ok(x), Ok(y)) if x == y)
}

#[cfg(windows)]
#[test]
fn run_answers_name_the_shell() {
    let mut rig = Rig::new();
    let program_files = from_runner("ProgramFiles", r"C:\Program Files");
    let bash = program_files.join(r"Git\bin\bash.exe");
    let pwsh_dir = program_files.join(r"PowerShell\7");
    let local = rig.base.join("local");
    fs::create_dir_all(&local).unwrap();
    let vars = [
        ("CLAUDE_CODE_GIT_BASH_PATH", s(&bash)),
        ("SystemRoot", s(&from_runner("SystemRoot", r"C:\Windows"))),
        ("USERPROFILE", s(&rig.home)),
        ("TEMP", s(&local)),
        ("TMP", s(&local)),
        ("APPDATA", s(&local)),
        ("LOCALAPPDATA", s(&local)),
    ];
    rig.env = env_of(&rig.home, std::slice::from_ref(&pwsh_dir), &vars);
    let sh = "echo fake-sh-ran";
    let pwsh = "Write-Output fake-ps";
    rig.write(&[(sh, Some("bash")), (pwsh, Some("powershell"))]);
    let run = rig.ran(sh);
    assert_eq!(run.shell.as_deref(), Some("bash.exe"), "{run:?}");
    assert!(run.stdout.contains("fake-sh-ran"), "{run:?}");
    let run = rig.ran(pwsh);
    assert_eq!(run.shell.as_deref(), Some("pwsh.exe"), "{run:?}");
    assert!(run.stdout.contains("fake-ps"), "{run:?}");
    let asked = rig.asked();
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert_eq!(asked[0].0, sh);
    assert!(same(Path::new(&asked[0].1), &bash), "{asked:?}");
    assert_eq!(asked[1].0, pwsh);
    assert!(
        same(Path::new(&asked[1].1), &pwsh_dir.join("pwsh.exe")),
        "{asked:?}"
    );
}
