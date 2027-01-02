// Shared by the agent connection tests: fake agent programs in a temporary folder that print the
// probe's synthetic answers and record each run (arguments, whole environment, the fixed config),
// a temporary home and app folder, a recording consent and Trash.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use peroun_agents::table::{AccountSpec, AgentRow, row};
use peroun_edit::files::{FileError, Trash};
use peroun_lib::agents::agent_account::{AgentAccountDeps, companion};
use peroun_lib::editor::consent::EditConsent;
use peroun_lib::{Profile, ProfileKind, ProfileStore};
use peroun_paths::Os;
use peroun_secrets::MemoryStore;

pub const WAIT: Duration = Duration::from_secs(20);
pub const NO_KIND: &str = "This agent has no account connection on this system";
pub const OTHER_AGENT: &str = "This connection is for another agent";
pub const UNSAFE: &str = "This connection's settings file could not be made safe";
pub const SESSIONS: &str = "Close this connection's sessions first";
pub const NOT_FINISHED: &str = "The last sign-out did not finish; sign out again.";
pub const SIGNED_IN_ALREADY: &str = "This connection is signed in already";
pub const NO_CODE: &str = "This sign-in takes no code here";
pub const IN_A_TERMINAL: &str = "This agent signs in in a terminal";
pub const MARKER: &str = ".peroun-clearing";
pub const CONFIG: &str = "config.toml";
pub const KEY_LINE: &str = "cli_auth_credentials_store = \"file\"";

pub const CODEX_SIGNED_IN: &str = "API key configured - sk-FAKE-***-0000\n";
pub const CODEX_SIGNED_OUT: &str = "Not logged in\n";
pub const KIMI_SIGNED_IN: &str = "managed:kimi-code  type=kimi  models=1 source=fake\n";
pub const KIMI_SIGNED_OUT: &str = "No providers configured.\n";
pub const KIMI_PREFIX_SEEDED: &str = "KIMI_MODEL_FAKE";

// No session runs on the connection.
pub fn nobody(_profile: &str) -> bool {
    false
}

// One script plays every program: its name picks the control files, `<name>.<args…>.*`.
const FAKE: &str = r#"#!/bin/sh
name="${0##*/}"
lab="${0%/*}/.."
rec="$lab/runs/$$"
{
  echo "program $name"
  for a in "$@"; do echo "arg $a"; done
  if [ -t 0 ]; then echo "tty yes"; else echo "tty no"; fi
} > "$rec.tmp"
env > "$rec.env"
folder="${CODEX_HOME:-$KIMI_CODE_HOME}"
if [ -n "$folder" ] && [ -f "$folder/config.toml" ]; then cp "$folder/config.toml" "$rec.config"; fi
mv "$rec.tmp" "$rec.run"
key="$name"
for a in "$@"; do key="$key.$a"; done
ctl="$lab/ctl/$key"
if [ -f "$ctl.hang" ]; then exec sleep 60; fi
if [ -f "$ctl.out" ]; then cat "$ctl.out"; fi
if [ -f "$ctl.wait" ]; then
  cat <&0 >> "$lab/ctl/$name.input" &
  while [ ! -f "$lab/ctl/end" ]; do sleep 0.1; done
  kill $! 2>/dev/null
fi
if [ -f "$ctl.exit" ]; then exit "$(cat "$ctl.exit")"; fi
exit 0
"#;

// The same fake for Windows, run by node behind a `.cmd` named like the program; `at` orders
// the runs there, where process ids are not increasing.
const FAKE_NODE: &str = r#"const fs = require("node:fs");
const path = require("node:path");
const [name, ...args] = process.argv.slice(2);
const lab = path.dirname(process.argv[1]);
const rec = path.join(lab, "runs", String(process.pid));
let text = `program ${name}\n`;
for (const a of args) text += `arg ${a}\n`;
text += `tty ${process.stdin.isTTY ? "yes" : "no"}\nat ${Date.now()}\n`;
fs.writeFileSync(rec + ".tmp", text);
const env = Object.entries(process.env).map(([k, v]) => `${k}=${v}`).join("\n");
fs.writeFileSync(rec + ".env", env + "\n");
const folder = process.env.CODEX_HOME || process.env.KIMI_CODE_HOME;
if (folder && fs.existsSync(path.join(folder, "config.toml"))) {
  fs.copyFileSync(path.join(folder, "config.toml"), rec + ".config");
}
fs.renameSync(rec + ".tmp", rec + ".run");
const ctl = path.join(lab, "ctl", [name, ...args].join("."));
const has = (what) => fs.existsSync(`${ctl}.${what}`);
const finish = () => {
  const code = has("exit") ? parseInt(fs.readFileSync(`${ctl}.exit`, "utf8"), 10) : 0;
  process.exit(code);
};
if (has("hang")) {
  setTimeout(() => {}, 60000);
} else {
  if (has("out")) fs.writeSync(1, fs.readFileSync(`${ctl}.out`));
  if (has("wait")) {
    const input = path.join(lab, "ctl", `${name}.input`);
    process.stdin.on("data", (d) => fs.appendFileSync(input, d));
    process.stdin.on("error", () => {});
    const end = path.join(lab, "ctl", "end");
    setInterval(() => {
      if (fs.existsSync(end)) finish();
    }, 100);
  } else {
    finish();
  }
}
"#;

pub const PROGRAMS: [&str; 4] = ["codex", "codex-acp", "kimi", "claude"];

fn find_node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join(if cfg!(windows) { "node.exe" } else { "node" }))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

// The file a program name is found as: the `.cmd` on Windows, as the program lookup finds it.
pub fn program_file(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.cmd")
    } else {
        name.to_string()
    }
}

fn write_fakes(root: &Path, bin: &Path) {
    if cfg!(windows) {
        let script = root.join("fake.cjs");
        fs::write(&script, FAKE_NODE).unwrap();
        let node = find_node();
        for name in PROGRAMS {
            let shim = format!(
                "@echo off\r\n\"{}\" \"{}\" {name} %*\r\nexit /b %ERRORLEVEL%\r\n",
                node.display(),
                script.display()
            );
            fs::write(bin.join(program_file(name)), shim).unwrap();
        }
        return;
    }
    for name in PROGRAMS {
        let program = bin.join(name);
        fs::write(&program, FAKE).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
}

pub fn this_os() -> Os {
    if cfg!(windows) {
        Os::Windows
    } else if cfg!(target_os = "macos") {
        Os::Macos
    } else {
        Os::Linux
    }
}

pub fn agent_row(agent: &str) -> &'static AgentRow {
    row(agent).unwrap_or_else(|| panic!("{agent} is a table row"))
}

pub fn spec_of(agent: &str) -> &'static AccountSpec {
    agent_row(agent)
        .account
        .unwrap_or_else(|| panic!("{agent} carries an account spec"))
}

// Each plain `clear_env` name, and for a `*` entry one seeded name under its prefix.
pub fn seeded_names(spec: &AccountSpec) -> Vec<String> {
    spec.clear_env
        .iter()
        .map(|entry| match entry.strip_suffix('*') {
            Some(prefix) => format!("{prefix}FAKE"),
            None => entry.to_string(),
        })
        .collect()
}

pub fn plain_names(spec: &AccountSpec) -> Vec<String> {
    spec.clear_env
        .iter()
        .filter(|e| !e.ends_with('*'))
        .map(|e| e.to_string())
        .collect()
}

pub fn connection(id: &str, name: &str, agent: &str) -> Profile {
    Profile {
        id: id.into(),
        name: name.into(),
        kind: ProfileKind::AgentAccount {
            agent: agent.into(),
        },
        models: None,
        default_model: None,
        has_secret: false,
    }
}

#[derive(Debug, Clone, Default)]
pub struct Run {
    pub pid: u32,
    pub at: u64,
    pub program: String,
    pub args: Vec<String>,
    pub tty: bool,
    pub env: BTreeMap<String, String>,
    pub config: Option<String>,
}

impl Run {
    pub fn is(&self, program: &str, args: &[&str]) -> bool {
        self.program == program && self.args == args
    }
    pub fn blank(&self, name: &str) -> bool {
        self.env.get(name).is_none_or(|v| v.is_empty())
    }
}

pub fn value<'a>(env: &'a [(String, String)], name: &str) -> Vec<&'a str> {
    env.iter()
        .filter(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
        .collect()
}

pub fn absent_or_blank(env: &[(String, String)], name: &str) -> bool {
    value(env, name).iter().all(|v| v.is_empty())
}

pub fn same(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

// Answers every question as set and keeps each one as (what, text).
pub struct RecordingConsent {
    yes: AtomicBool,
    asked: Mutex<Vec<(String, String)>>,
}

impl RecordingConsent {
    pub fn answering(yes: bool) -> RecordingConsent {
        RecordingConsent {
            yes: AtomicBool::new(yes),
            asked: Mutex::new(Vec::new()),
        }
    }
    pub fn set(&self, yes: bool) {
        self.yes.store(yes, Ordering::SeqCst);
    }
    pub fn asked(&self) -> Vec<(String, String)> {
        self.asked.lock().unwrap().clone()
    }
    pub fn forget(&self) {
        self.asked.lock().unwrap().clear();
    }
    fn ask(&self, what: &str, text: &str) -> bool {
        self.asked
            .lock()
            .unwrap()
            .push((what.to_string(), text.to_string()));
        self.yes.load(Ordering::SeqCst)
    }
}

impl EditConsent for RecordingConsent {
    fn confirm_delete(&self, name: &str, _folder_items: Option<(u32, bool)>) -> bool {
        self.ask("delete", name)
    }
    fn confirm_discard(&self, names: &[String], _kept: &[String], _hunk: bool) -> bool {
        self.ask("discard", &names.join(", "))
    }
    fn confirm_run(&self, title: &str, text: &str) -> bool {
        self.ask(title, text)
    }
}

// An agent connection is never moved to the Trash; a call is kept so a test can say so.
#[derive(Default)]
pub struct RecordingTrash {
    calls: Mutex<Vec<PathBuf>>,
}

impl RecordingTrash {
    pub fn calls(&self) -> Vec<PathBuf> {
        self.calls.lock().unwrap().clone()
    }
}

impl Trash for RecordingTrash {
    fn delete(&self, path: &Path) -> Result<(), FileError> {
        self.calls.lock().unwrap().push(path.to_path_buf());
        Ok(())
    }
}

#[cfg(unix)]
pub fn alive(pid: u32) -> bool {
    let out = std::process::Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    let stat = String::from_utf8_lossy(&out.stdout);
    out.status.success() && !stat.trim().is_empty() && !stat.trim().starts_with('Z')
}

#[cfg(windows)]
pub fn alive(pid: u32) -> bool {
    let out = std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).contains(&format!("\"{pid}\""))
}

#[cfg(not(any(unix, windows)))]
pub fn alive(_pid: u32) -> bool {
    false
}

pub fn gone_within(pid: u32, wait: Duration) -> bool {
    let until = Instant::now() + wait;
    while Instant::now() < until {
        if !alive(pid) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    !alive(pid)
}

pub struct Lab {
    pub root: tempfile::TempDir,
    pub bin: PathBuf,
    pub ctl: PathBuf,
    pub runs: PathBuf,
    pub home: PathBuf,
    pub app: PathBuf,
    pub owner_env: Vec<(String, String)>,
    pub store: ProfileStore,
    pub consent: RecordingConsent,
    pub trash: RecordingTrash,
}

impl Lab {
    pub fn new() -> Lab {
        let root = tempfile::Builder::new()
            .prefix("peroun-agent-account-")
            .tempdir()
            .unwrap();
        let [bin, ctl, runs, home, app] =
            ["bin", "ctl", "runs", "home", "app"].map(|d| root.path().join(d));
        for dir in [&bin, &ctl, &runs, &home, &app] {
            fs::create_dir_all(dir).unwrap();
        }
        write_fakes(root.path(), &bin);
        let mut owner_env: Vec<(String, String)> = ["PATH", "SystemRoot", "TEMP", "TMP"]
            .iter()
            .filter_map(|n| std::env::var(n).ok().map(|v| (n.to_string(), v)))
            .collect();
        let shown = home.display().to_string();
        owner_env.push(("HOME".into(), shown.clone()));
        owner_env.push(("USERPROFILE".into(), shown));
        owner_env.push(("BROWSER".into(), "/nonexistent/peroun-fake-browser".into()));
        owner_env.push(("PEROUN_FAKE_OWNER".into(), "FAKE-owner-kept".into()));
        for agent in ["codex-acp", "kimi"] {
            if let Some(spec) = agent_row(agent).account {
                for name in seeded_names(spec) {
                    if !owner_env.iter().any(|(k, _)| *k == name) {
                        let seeded = format!("FAKE-{name}");
                        owner_env.push((name, seeded));
                    }
                }
            }
        }
        if !owner_env.iter().any(|(k, _)| k == KIMI_PREFIX_SEEDED) {
            owner_env.push((KIMI_PREFIX_SEEDED.into(), "FAKE-model".into()));
        }
        let store = ProfileStore::new(&app.join("profiles.json"), Box::new(MemoryStore::new()));
        Lab {
            root,
            bin,
            ctl,
            runs,
            home,
            app,
            owner_env,
            store,
            consent: RecordingConsent::answering(true),
            trash: RecordingTrash::default(),
        }
    }

    pub fn folder(&self, id: &str) -> PathBuf {
        self.app.join("accounts").join(id)
    }

    // Saves a connection of `agent`; where the kind is not on this system, the refusal.
    pub fn save(&self, id: &str, agent: &str) -> Result<PathBuf, String> {
        self.store
            .save(connection(id, &format!("Fake {agent}"), agent), None)
            .map_err(|e| e.to_string())?;
        Ok(self.folder(id))
    }

    // Saved where the kind is offered; elsewhere refused, then kept as a profiles file written
    // on another system holds it, with its folder.
    pub fn place(&self, id: &str, agent: &str) -> PathBuf {
        if peroun_agents::table::account_on(agent_row(agent), this_os()).is_some() {
            return self.save(id, agent).unwrap();
        }
        assert_eq!(self.save(id, agent), Err(NO_KIND.to_string()));
        let file = self.app.join("profiles.json");
        let mut text: serde_json::Value = fs::read_to_string(&file)
            .map(|t| serde_json::from_str(&t).unwrap())
            .unwrap_or_else(|_| serde_json::json!([]));
        let list = match text.as_array_mut() {
            Some(_) => &mut text,
            None => text
                .as_object_mut()
                .unwrap()
                .values_mut()
                .find(|v| v.is_array())
                .expect("the profiles list"),
        };
        let record = connection(id, &format!("Fake {agent}"), agent);
        list.as_array_mut()
            .unwrap()
            .push(serde_json::to_value(record).unwrap());
        fs::write(&file, text.to_string()).unwrap();
        let folder = self.folder(id);
        fs::create_dir_all(&folder).unwrap();
        assert!(self.listed(id), "a stored connection is listed");
        folder
    }

    pub fn listed(&self, id: &str) -> bool {
        self.store.list().unwrap().iter().any(|p| p.id == id)
    }

    pub fn program(&self, name: &str) -> PathBuf {
        self.bin.join(program_file(name))
    }

    // The program a call runs: `codex-acp`'s companion found beside it, or the row's own.
    pub fn program_for(&self, agent: &str) -> PathBuf {
        let row = agent_row(agent);
        match spec_of(agent).program {
            Some(name) => companion(
                row,
                name,
                Some(self.program(row.id).as_path()),
                OsStr::new(""),
            )
            .unwrap_or_else(|| panic!("{name} is found beside {}", row.id)),
            None => self.program(row.id),
        }
    }

    pub fn deps<'a>(&'a self, agent: &str, id: &str, consented: bool) -> AgentAccountDeps<'a> {
        let folder: &'a Path = Box::leak(self.folder(id).into_boxed_path());
        let program: &'a Path = Box::leak(self.program_for(agent).into_boxed_path());
        AgentAccountDeps {
            program,
            folder,
            spec: spec_of(agent),
            owner_env: &self.owner_env,
            consent: &self.consent,
            trash: &self.trash,
            consented,
        }
    }

    // A folder that is no longer fresh: a synthetic sign-in file beside the fixed config.
    pub fn signed_in_file(&self, id: &str) {
        let folder = self.folder(id);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("auth.json"), "{\"fake\":\"FAKE_TOKEN_0000\"}").unwrap();
    }

    fn ctl_file(&self, program: &str, args: &[&str], what: &str) -> PathBuf {
        let mut key = program.to_string();
        for a in args {
            key.push('.');
            key.push_str(a);
        }
        self.ctl.join(format!("{key}.{what}"))
    }

    pub fn answer(&self, program: &str, args: &[&str], out: &str, exit: i32) {
        fs::write(self.ctl_file(program, args, "out"), out).unwrap();
        fs::write(self.ctl_file(program, args, "exit"), exit.to_string()).unwrap();
    }

    pub fn hang(&self, program: &str, args: &[&str]) {
        fs::write(self.ctl_file(program, args, "hang"), "").unwrap();
    }

    // The run prints `out`, then reads its input until `end` is marked.
    pub fn waits(&self, program: &str, args: &[&str], out: &str) {
        fs::write(self.ctl_file(program, args, "out"), out).unwrap();
        fs::write(self.ctl_file(program, args, "wait"), "").unwrap();
    }

    pub fn end(&self) {
        fs::write(self.ctl.join("end"), "").unwrap();
    }

    pub fn input(&self, program: &str) -> String {
        fs::read_to_string(self.ctl.join(format!("{program}.input"))).unwrap_or_default()
    }

    pub fn runs(&self) -> Vec<Run> {
        let mut runs = Vec::new();
        for entry in fs::read_dir(&self.runs).unwrap() {
            let path = entry.unwrap().path();
            if path.extension() != Some(OsStr::new("run")) {
                continue;
            }
            let mut run = Run {
                pid: path.file_stem().unwrap().to_str().unwrap().parse().unwrap(),
                ..Run::default()
            };
            for line in fs::read_to_string(&path).unwrap().lines() {
                let (key, rest) = line.split_once(' ').unwrap_or((line, ""));
                match key {
                    "program" => run.program = rest.to_string(),
                    "arg" => run.args.push(rest.to_string()),
                    "tty" => run.tty = rest == "yes",
                    "at" => run.at = rest.trim().parse().unwrap_or(0),
                    _ => {}
                }
            }
            let env = fs::read_to_string(path.with_extension("env")).unwrap_or_default();
            for line in env.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    run.env.insert(k.to_string(), v.to_string());
                }
            }
            run.config = fs::read_to_string(path.with_extension("config")).ok();
            runs.push(run);
        }
        runs.sort_by_key(|r| (r.at, r.pid));
        runs
    }

    pub fn runs_of(&self, program: &str, args: &[&str]) -> Vec<Run> {
        self.runs()
            .into_iter()
            .filter(|r| r.is(program, args))
            .collect()
    }

    pub fn wait_run(&self, program: &str, args: &[&str]) -> Run {
        let until = Instant::now() + WAIT;
        loop {
            if let Some(run) = self.runs_of(program, args).pop() {
                return run;
            }
            assert!(
                Instant::now() < until,
                "{program} {args:?} never ran: {:?}",
                self.runs()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    pub fn config_text(&self, id: &str) -> Option<String> {
        fs::read_to_string(self.folder(id).join(CONFIG)).ok()
    }
}

// The answer's JSON as text, for lines that may sit in any field.
pub fn text_of<T: serde::Serialize>(answer: &T) -> String {
    serde_json::to_value(answer).unwrap().to_string()
}

pub fn state_of<T: serde::Serialize>(status: &T) -> String {
    serde_json::to_value(status).unwrap()["state"]
        .as_str()
        .unwrap_or("")
        .to_string()
}

// Where the kind is not on this system, each test only checks that saving it is refused.
pub fn refused_here(lab: &Lab, agent: &str) -> bool {
    let id = "conn-fake-refused";
    if peroun_agents::table::account_on(agent_row(agent), this_os()).is_some() {
        return false;
    }
    assert_eq!(lab.save(id, agent), Err(NO_KIND.to_string()));
    assert!(!lab.listed(id));
    true
}
