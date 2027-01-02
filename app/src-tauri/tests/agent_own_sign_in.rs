use std::collections::{BTreeMap, HashMap};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use peroun_agents::own::own_sign_in;
use peroun_agents::resolve::Launch;
use peroun_agents::settings::AgentSettings;
use peroun_agents::table::row;
use peroun_lib::agents::agent_account::ConnectionEnv;
use peroun_lib::agents::consent::command_line;
use peroun_lib::agents::own_sign_in::{own_sign_in_with, own_tab_parts};
use peroun_lib::agents::signin::TerminalOpened;
use peroun_lib::agents::{AgentConsent, AgentsState};
use peroun_lib::editor::consent::EditConsent;
use peroun_lib::{AgentHost, PtyHub, SidecarSpec, StartRequest};
use peroun_paths::{Env, Os};
use serde_json::{Value, json};

const WAIT: Duration = Duration::from_secs(20);
const FOLDER_KIND: &str =
    "This agent signs in to a connection of its own; choose one under Connections";
const NOT_FOUND: &str = "The agent program was not found";
const NO_VIBE: &str = "This sign-in needs `vibe`, which was not found";
const OWNER: [(&str, &str); 3] = [
    ("PEROUN_FAKE_OWNER", "1"),
    ("OPENAI_API_KEY", "sk-FAKE-owner-0000"),
    ("GH_TOKEN", "FAKE-owner-gh"),
];

const UNIX_FAKE: &str = "#!/bin/sh\n\
out=\"${0%/*}/${0##*/}\"\n\
pwd > \"$out.cwd\"\n\
export -p > \"$out.env\"\n\
: > \"$out.args\"\n\
for a in \"$@\"; do printf '%s\\n' \"$a\" >> \"$out.args\"; done\n\
printf 'done\\n' > \"$out.done\"\n\
exit 0\n";

const WINDOWS_FAKE: &str = "@echo off\r\n\
cd > \"%~dpn0.cwd\"\r\n\
set > \"%~dpn0.env\"\r\n\
> \"%~dpn0.args\" echo(%*\r\n\
> \"%~dpn0.done\" echo done\r\n\
exit /b 0\r\n";

fn tests_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

fn find_node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join(if cfg!(windows) { "node.exe" } else { "node" }))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

fn host_os() -> Os {
    if cfg!(target_os = "macos") {
        Os::Macos
    } else if cfg!(windows) {
        Os::Windows
    } else {
        Os::Linux
    }
}

// Windows keeps the path as given: its canonical form starts with `\\?\`, which is not plain.
fn plain(path: &Path) -> PathBuf {
    if cfg!(windows) {
        path.to_path_buf()
    } else {
        fs::canonicalize(path).unwrap()
    }
}

fn same(a: &Path, b: &Path) -> bool {
    fs::canonicalize(a).unwrap() == fs::canonicalize(b).unwrap()
}

fn strings(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

fn wait_for<T>(limit: Duration, mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + limit;
    while Instant::now() < end {
        if let Some(v) = f() {
            return Some(v);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    f()
}

// A fake agent program: it writes its words, environment and folder beside itself, then exits.
fn fake(dir: &Path, name: &str) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    if cfg!(windows) {
        let path = dir.join(format!("{name}.cmd"));
        fs::write(&path, WINDOWS_FAKE).unwrap();
        return path;
    }
    let path = dir.join(name);
    fs::write(&path, UNIX_FAKE).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    path
}

fn record_file(program: &Path, ext: &str) -> PathBuf {
    let base = if cfg!(windows) {
        program.with_extension("")
    } else {
        program.to_path_buf()
    };
    let mut name = OsString::from(base.as_os_str());
    name.push(format!(".{ext}"));
    PathBuf::from(name)
}

struct Ran {
    args: Vec<String>,
    env: BTreeMap<String, String>,
    cwd: PathBuf,
}

fn unquote(value: &str) -> &str {
    let value = value.trim_end_matches('\r');
    for q in ['\'', '"'] {
        if let Some(inner) = value.strip_prefix(q).and_then(|v| v.strip_suffix(q)) {
            return inner;
        }
    }
    value
}

fn read_env(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let line = line
                .strip_prefix("export ")
                .or_else(|| line.strip_prefix("declare -x "))
                .unwrap_or(line);
            let (name, value) = line.split_once('=')?;
            Some((name.trim().to_string(), unquote(value).to_string()))
        })
        .collect()
}

fn has_run(program: &Path) -> bool {
    record_file(program, "done").exists()
}

fn ran(program: &Path) -> Ran {
    let done = wait_for(WAIT, || has_run(program).then_some(()));
    assert!(done.is_some(), "{} did not run", program.display());
    let read = |ext| fs::read_to_string(record_file(program, ext)).unwrap();
    Ran {
        args: read("args")
            .split_whitespace()
            .map(str::to_string)
            .collect(),
        env: read_env(&read("env")),
        cwd: PathBuf::from(read("cwd").trim()),
    }
}

#[derive(Default)]
struct TabConsent {
    no: bool,
    asked: Mutex<Vec<(String, String)>>,
}

impl TabConsent {
    fn refusing() -> Self {
        TabConsent {
            no: true,
            ..TabConsent::default()
        }
    }

    fn asked(&self) -> Vec<(String, String)> {
        self.asked.lock().unwrap().clone()
    }
}

impl EditConsent for TabConsent {
    fn confirm_delete(&self, _name: &str, _folder_items: Option<(u32, bool)>) -> bool {
        panic!("an own sign-in never asks to delete")
    }

    fn confirm_discard(&self, _names: &[String], _kept: &[String], _hunk: bool) -> bool {
        panic!("an own sign-in never asks to discard")
    }

    fn confirm_run(&self, title: &str, text: &str) -> bool {
        let mut asked = self.asked.lock().unwrap();
        asked.push((title.to_string(), text.to_string()));
        !self.no
    }
}

// The first-run question: it records the program it was asked about.
struct StartConsent {
    yes: bool,
    asked: Mutex<Vec<PathBuf>>,
}

impl StartConsent {
    fn answering(yes: bool) -> Self {
        StartConsent {
            yes,
            asked: Mutex::default(),
        }
    }

    fn asked(&self) -> Vec<PathBuf> {
        self.asked.lock().unwrap().clone()
    }
}

impl AgentConsent for StartConsent {
    fn ask_start(&self, _command: &str, program: &Path, _launch: &Path) -> bool {
        self.asked.lock().unwrap().push(program.to_path_buf());
        self.yes
    }

    fn ask_add(&self, _command_line: &str, _editing: bool, _secret_warning: bool) -> bool {
        panic!("an own sign-in never adds an agent")
    }

    fn pick_program(&self) -> Option<PathBuf> {
        None
    }
}

fn owner_env(home: &Path) -> Env {
    let mut vars: HashMap<String, String> = OWNER
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    if cfg!(windows) {
        for name in ["SystemRoot", "SYSTEMROOT", "windir"] {
            if let Ok(value) = std::env::var(name) {
                vars.insert(name.to_string(), value);
            }
        }
    }
    Env {
        os: host_os(),
        home: home.to_path_buf(),
        vars,
        path: Vec::new(),
    }
}

struct Lab {
    host: AgentHost,
    ptys: PtyHub,
    agents: AgentsState,
    root: PathBuf,
    bin: PathBuf,
    cwd: PathBuf,
    log: PathBuf,
    _dir: tempfile::TempDir,
}

fn lab() -> Lab {
    let dir = tempfile::tempdir().unwrap();
    let root = plain(dir.path());
    let home = root.join("home");
    let bin = root.join("bin");
    let config = root.join("config");
    let cwd = root.join("data").join("own-sign-in");
    for folder in [&home, &bin, &config, &cwd] {
        fs::create_dir_all(folder).unwrap();
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&cwd, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let log = root.join("requests.jsonl");
    let spec = SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: tests_dir().join("fake-sidecar-signin.mjs"),
        env: vec![("FAKE_LOG".to_string(), log.to_string_lossy().into_owned())],
    };
    let host = AgentHost::new(spec, |_, _| {})
        .with_request_timeout(Duration::from_secs(5))
        .with_env(owner_env(&home));
    let agents = AgentsState {
        folder: config,
        settings: Mutex::new(AgentSettings::default()),
        notice: Mutex::new(None),
    };
    Lab {
        host,
        ptys: PtyHub::default(),
        agents,
        root,
        bin,
        cwd,
        log,
        _dir: dir,
    }
}

impl Lab {
    fn path(&self) -> OsString {
        std::env::join_paths([&self.bin]).unwrap()
    }

    fn home(&self) -> PathBuf {
        self.root.join("home")
    }

    // The row's program in the search folder, also chosen in the agent settings.
    fn install(&self, id: &str) -> PathBuf {
        let name = row(id).unwrap().programs[0];
        let program = fake(&self.bin, name);
        let mut settings = self.agents.settings.lock().unwrap();
        settings.chosen.insert(id.to_string(), program.clone());
        program
    }

    fn consent(&self, program: &Path) {
        self.agents
            .settings
            .lock()
            .unwrap()
            .consent(program)
            .unwrap();
    }

    fn open(
        &self,
        id: &str,
        os: Os,
        start: &StartConsent,
        tab: &TabConsent,
    ) -> Result<Option<TerminalOpened>, String> {
        own_sign_in_with(
            &self.host,
            &self.ptys,
            &self.agents,
            start,
            tab,
            id,
            &self.path(),
            os,
            &self.cwd,
        )
    }

    fn opened(&self, id: &str) -> TerminalOpened {
        let start = StartConsent::answering(true);
        let tab = TabConsent::default();
        let opened = self
            .open(id, host_os(), &start, &tab)
            .unwrap()
            .unwrap_or_else(|| panic!("no tab opened for {id}"));
        let _ = self.ptys.resize(&opened.pty_id, 80, 24);
        opened
    }

    fn sent(&self, method: &str) -> Vec<Value> {
        fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| serde_json::from_str::<Value>(l).unwrap())
            .filter(|e| e["kind"] == "request" && e["method"] == method)
            .map(|e| e["params"].clone())
            .collect()
    }

    fn nothing_opened(&self) {
        std::thread::sleep(Duration::from_millis(1_500));
        assert!(self.ptys.list().is_empty(), "a tab opened");
    }
}

impl Drop for Lab {
    fn drop(&mut self) {
        self.ptys.close_all();
        self.host.shutdown();
    }
}

fn under(path: &Path, folder: &Path) -> bool {
    fs::canonicalize(path)
        .unwrap()
        .starts_with(fs::canonicalize(folder).unwrap())
}

fn documented() -> Vec<(&'static str, &'static [&'static str])> {
    let mut rows: Vec<(&'static str, &'static [&'static str])> = vec![
        ("copilot", &["login"]),
        ("gemini", &[]),
        ("opencode", &["auth", "login"]),
        ("qwen", &[]),
    ];
    if cfg!(windows) {
        rows.push(("kimi", &["login"]));
    }
    rows
}

#[test]
fn the_tab_runs_the_documented_command() {
    let lab = lab();
    for (id, sign_in) in documented() {
        let program = lab.install(id);
        assert!(under(&program, &lab.root));
        let start = StartConsent::answering(true);
        let tab = TabConsent::default();
        let opened = lab
            .open(id, host_os(), &start, &tab)
            .unwrap()
            .unwrap_or_else(|| panic!("no tab opened for {id}"));
        let _ = lab.ptys.resize(&opened.pty_id, 80, 24);
        assert_eq!(opened.title, format!("Sign in: {id}"), "{id}");
        let listed = lab.ptys.list();
        let info = listed.iter().find(|i| i.id == opened.pty_id).unwrap();
        assert_eq!(info.title.as_deref(), Some(opened.title.as_str()), "{id}");

        let seen = ran(&program);
        assert_eq!(
            seen.args,
            strings(sign_in),
            "{id}: the row's own words were added"
        );
        let asked = start.asked();
        assert_eq!(asked.len(), 1, "{id}: {asked:?}");
        assert!(same(&asked[0], &program), "{id}: {asked:?}");
        let questions = tab.asked();
        assert_eq!(questions.len(), 1, "{id}: {questions:?}");
        let (title, text) = &questions[0];
        let shown = format!("{title}\n{text}");
        assert!(
            shown.contains(&format!("Sign in to {id} in a terminal tab:")),
            "{shown}"
        );
        assert!(
            shown.contains(&command_line(&program, &strings(sign_in))),
            "{shown}"
        );

        let own = own_sign_in(id).unwrap();
        let parts = own_tab_parts(row(id).unwrap(), own, &program, host_os()).unwrap();
        if !cfg!(windows) {
            assert_eq!(Path::new(&parts.program), program.as_path(), "{id}");
            assert_eq!(parts.args, strings(sign_in), "{id}");
        }
        assert!(parts.env.is_empty(), "{id}: a variable was added");
        lab.ptys.close_all();
    }
}

#[test]
fn the_question_is_asked_first() {
    let lab = lab();
    let program = lab.install("copilot");
    lab.consent(&program);
    let start = StartConsent::answering(true);
    let tab = TabConsent::refusing();
    let got = lab.open("copilot", host_os(), &start, &tab).unwrap();
    assert!(got.is_none(), "a refused question opened a tab");
    let questions = tab.asked();
    assert_eq!(questions.len(), 1, "{questions:?}");
    let shown = format!("{}\n{}", questions[0].0, questions[0].1);
    assert!(
        shown.contains("Sign in to copilot in a terminal tab:"),
        "{shown}"
    );
    assert!(
        shown.contains(&command_line(&program, &strings(&["login"]))),
        "{shown}"
    );
    assert!(
        start.asked().is_empty(),
        "a consented program was asked again"
    );
    lab.nothing_opened();
    assert!(!has_run(&program), "the program ran before the answer");
}

#[test]
fn the_companion_is_asked_for() {
    let lab = lab();
    let row_program = lab.install("vibe-acp");
    lab.consent(&row_program);
    let vibe = fake(&lab.bin, "vibe");

    let refuse = StartConsent::answering(false);
    let tab = TabConsent::default();
    let got = lab.open("vibe-acp", host_os(), &refuse, &tab);
    assert!(
        !matches!(got, Ok(Some(_))),
        "a refused companion opened a tab"
    );
    let asked = refuse.asked();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(
        same(&asked[0], &vibe),
        "asked for {asked:?}, not the companion"
    );
    assert!(
        tab.asked().is_empty(),
        "the tab was asked for after a refusal"
    );
    lab.nothing_opened();
    assert!(!has_run(&vibe) && !has_run(&row_program));
    assert!(!lab.agents.settings.lock().unwrap().is_consented(&vibe));

    let start = StartConsent::answering(true);
    let opened = lab
        .open("vibe-acp", host_os(), &start, &tab)
        .unwrap()
        .unwrap();
    let _ = lab.ptys.resize(&opened.pty_id, 80, 24);
    let asked = start.asked();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(same(&asked[0], &vibe), "{asked:?}");
    assert_eq!(ran(&vibe).args, strings(&["--setup"]));
    assert!(lab.agents.settings.lock().unwrap().is_consented(&vibe));
    lab.ptys.close_all();

    let again = StartConsent::answering(true);
    let opened = lab
        .open("vibe-acp", host_os(), &again, &tab)
        .unwrap()
        .unwrap();
    let _ = lab.ptys.resize(&opened.pty_id, 80, 24);
    assert!(
        again.asked().is_empty(),
        "a consented companion was asked again"
    );
}

#[test]
fn the_tab_runs_in_an_empty_private_folder() {
    let lab = lab();
    let program = lab.install("opencode");
    lab.opened("opencode");
    let seen = ran(&program);
    assert!(
        same(&seen.cwd, &lab.cwd),
        "{} is not {}",
        seen.cwd.display(),
        lab.cwd.display()
    );
    assert!(
        !same(&seen.cwd, &lab.home()),
        "the tab ran in the home folder"
    );
    assert!(lab.cwd.ends_with(Path::new("data").join("own-sign-in")));
    assert_eq!(
        fs::read_dir(&lab.cwd).unwrap().count(),
        0,
        "the folder is not empty"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&lab.cwd).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
    }
}

#[test]
fn the_companion_signs_in_for_vibe_acp() {
    let lab = lab();
    let chosen = lab.root.join("chosen");
    let row_program = fake(&chosen, "vibe-acp");
    lab.agents
        .settings
        .lock()
        .unwrap()
        .chosen
        .insert("vibe-acp".to_string(), row_program.clone());
    let beside = fake(&chosen, "vibe");
    let on_path = fake(&lab.bin, "vibe");
    for program in [&row_program, &beside, &on_path] {
        lab.consent(program);
    }
    let opened = lab.opened("vibe-acp");
    assert!(opened.title.starts_with("Sign in: "), "{}", opened.title);
    assert!(opened.title.contains("vibe"), "{}", opened.title);
    let seen = ran(&beside);
    assert_eq!(seen.args, strings(&["--setup"]));
    assert!(!has_run(&row_program), "the row's own program ran");
    assert!(
        !has_run(&on_path),
        "the companion on the path ran, not the one beside"
    );

    let own = own_sign_in("vibe-acp").unwrap();
    let parts = own_tab_parts(row("vibe-acp").unwrap(), own, &beside, host_os()).unwrap();
    if !cfg!(windows) {
        assert_eq!(Path::new(&parts.program), beside.as_path());
        assert_eq!(parts.args, strings(&["--setup"]));
    }
    assert!(parts.env.is_empty());
}

const CONNECTION: &str = "fake-codex-connection";

// A session of another agent on a folder connection, live through the fake sidecar.
fn folder_session(lab: &Lab, folder: &Path) -> String {
    let program = fake(&lab.root.join("session-bin"), "codex-acp");
    let launch = Launch {
        agent_id: "codex-acp".to_string(),
        name: "codex-acp".to_string(),
        program,
        args: vec![],
    };
    let work = lab.root.join("work");
    fs::create_dir_all(&work).unwrap();
    let req: StartRequest = serde_json::from_value(json!({
        "cwd": work.to_string_lossy(),
        "agentId": "codex-acp",
        "profileId": CONNECTION,
    }))
    .unwrap();
    let env = ConnectionEnv {
        set: vec![(
            "CODEX_HOME".to_string(),
            folder.to_string_lossy().into_owned(),
        )],
        unset: strings(&["OPENAI_API_KEY", "CODEX_API_KEY"]),
        unset_prefixes: vec![],
    };
    let key = lab.host.start_agent_in(req, &launch, Some(&env)).unwrap();
    let started = wait_for(WAIT, || {
        let starts = lab.sent("session/start");
        (!starts.is_empty()).then_some(starts)
    })
    .expect("the folder session did not start");
    let named = folder.to_string_lossy().into_owned();
    assert_eq!(started[0]["agent"]["env"]["CODEX_HOME"], json!(named));
    assert_eq!(lab.host.session_profile(&key).as_deref(), Some(CONNECTION));
    key
}

#[test]
fn the_tab_runs_in_the_owner_s_setup() {
    let lab = lab();
    let folder = lab.root.join("accounts").join(CONNECTION);
    fs::create_dir_all(&folder).unwrap();
    let key = folder_session(&lab, &folder);
    let program = lab.install("gemini");
    lab.opened("gemini");
    let seen = ran(&program);
    assert_eq!(lab.host.session_profile(&key).as_deref(), Some(CONNECTION));

    for (name, value) in OWNER {
        assert_eq!(
            seen.env.get(name).map(String::as_str),
            Some(value),
            "{name}"
        );
    }
    for name in [
        "CODEX_HOME",
        "KIMI_CODE_HOME",
        "CLAUDE_CONFIG_DIR",
        "CODEX_API_KEY",
    ] {
        // The owner's own value may be there (a test gate sets these); never the connection's.
        assert_eq!(
            seen.env.get(name),
            std::env::var(name).ok().as_ref(),
            "{name} reached the tab"
        );
    }
    let folder_text = folder.to_string_lossy().into_owned();
    let accounts = lab.root.join("accounts").to_string_lossy().into_owned();
    for (name, value) in &seen.env {
        assert!(
            !value.contains(&folder_text) && !value.contains(&accounts),
            "{name}={value} names the connection's folder"
        );
    }
    assert!(!under(&seen.cwd, &lab.root.join("accounts")));
    assert!(same(&seen.cwd, &lab.cwd));

    let own = own_sign_in("gemini").unwrap();
    let parts = own_tab_parts(row("gemini").unwrap(), own, &program, host_os()).unwrap();
    assert!(parts.env.is_empty(), "a variable was added to the tab");
}

fn refused(lab: &Lab, id: &str, os: Os) -> String {
    let start = StartConsent::answering(true);
    let tab = TabConsent::default();
    let err = match lab.open(id, os, &start, &tab) {
        Err(err) => err,
        Ok(got) => panic!("{id} was not refused: {:?}", got.map(|o| o.title)),
    };
    assert!(tab.asked().is_empty(), "{id}: the tab was asked for");
    assert!(start.asked().is_empty(), "{id}: a program was asked for");
    lab.nothing_opened();
    err
}

#[test]
fn a_folder_row_is_refused() {
    let lab = lab();
    let codex_acp = lab.install("codex-acp");
    let codex = fake(&lab.bin, "codex");
    let kimi = lab.install("kimi");
    for program in [&codex_acp, &codex, &kimi] {
        lab.consent(program);
    }
    for os in [Os::Linux, Os::Macos] {
        for id in ["codex-acp", "kimi"] {
            assert_eq!(refused(&lab, id, os), FOLDER_KIND, "{id}: {os:?}");
        }
    }
    for program in [&codex_acp, &codex, &kimi] {
        assert!(!has_run(program), "{}", program.display());
    }
}

#[test]
fn a_missing_program_is_refused() {
    let lab = lab();
    for id in ["copilot", "gemini", "opencode", "qwen", "vibe-acp"] {
        assert_eq!(refused(&lab, id, host_os()), NOT_FOUND, "{id}");
    }
    let gone = lab.root.join("gone").join("copilot");
    lab.agents
        .settings
        .lock()
        .unwrap()
        .chosen
        .insert("copilot".to_string(), gone);
    assert_eq!(refused(&lab, "copilot", host_os()), NOT_FOUND);
}

#[test]
fn a_missing_companion_is_refused() {
    let lab = lab();
    let row_program = lab.install("vibe-acp");
    lab.consent(&row_program);
    assert_eq!(refused(&lab, "vibe-acp", host_os()), NO_VIBE);
    assert!(!has_run(&row_program), "the row's own program ran");
}

#[cfg(windows)]
#[test]
fn windows_runs_a_cmd_through_cmd_exe() {
    let lab = lab();
    let program = lab.install("copilot");
    assert_eq!(
        program.extension().and_then(|e| e.to_str()),
        Some("cmd"),
        "{}",
        program.display()
    );
    let own = own_sign_in("copilot").unwrap();
    let parts = own_tab_parts(row("copilot").unwrap(), own, &program, Os::Windows).unwrap();
    let shell = Path::new(&parts.program);
    assert!(
        shell
            .file_name()
            .unwrap()
            .to_string_lossy()
            .eq_ignore_ascii_case("cmd.exe"),
        "{}",
        shell.display()
    );
    assert!(
        shell
            .parent()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .eq_ignore_ascii_case("System32"),
        "{}",
        shell.display()
    );
    let lower: Vec<String> = parts.args.iter().map(|a| a.to_lowercase()).collect();
    assert_eq!(&lower[..3], &["/d", "/s", "/c"], "{:?}", parts.args);
    let rest = parts.args[3..].join(" ");
    assert!(rest.contains(&*program.to_string_lossy()), "{rest}");
    assert!(rest.ends_with("login"), "{rest}");
    assert!(parts.env.is_empty());

    lab.opened("copilot");
    assert_eq!(ran(&program).args, strings(&["login"]));
}

#[cfg(windows)]
#[test]
fn windows_signs_codex_acp_in_through_codex() {
    let lab = lab();
    let row_program = lab.install("codex-acp");
    let codex = fake(&lab.bin, "codex");
    for program in [&row_program, &codex] {
        lab.consent(program);
    }
    let opened = lab.opened("codex-acp");
    assert!(opened.title.contains("codex"), "{}", opened.title);
    assert_eq!(ran(&codex).args, strings(&["login", "--device-auth"]));
    assert!(!has_run(&row_program), "the row's own program ran");
    let own = own_sign_in("codex-acp").expect("codex-acp signs in its own way here");
    assert_eq!(own.program, Some("codex"));
}
