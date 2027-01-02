use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fmt::Debug;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use peroun_agents::own::{
    FOLDER_WHY, OwnSignIn, RowConnection, connection_on, connection_on_with, own_sign_in,
};
use peroun_agents::resolve::Launch;
use peroun_agents::rows::rows;
use peroun_agents::settings::{AgentSettings, CustomAgent};
use peroun_agents::table::{
    AccountSpec, AgentRow, Answer, FixedConfig, SignOut, StatusProbe, account_on, row,
};
use peroun_lib::agent::acp::start_refusal;
use peroun_lib::agent::commands::{start_request, start_request_in};
use peroun_lib::agent::connection_start::launch_env;
use peroun_lib::agents::agent_account::{ConnectionEnv, companion};
use peroun_lib::agents::own_sign_in::{
    AgentAccountRow, account_rows_with, own_sign_in_with, own_tab_parts,
};
use peroun_lib::agents::{AgentConsent, AgentsState};
use peroun_lib::editor::consent::EditConsent;
use peroun_lib::{
    AgentHost, Profile, ProfileKind, ProfileStore, PtyHub, SidecarSpec, StartRequest,
};
use peroun_paths::Os;
use peroun_secrets::MemoryStore;
use serde_json::{Value, json};

const WAIT: Duration = Duration::from_secs(10);
const CLAUDE: &str = "/opt/tools/claude";
const NO_PROFILES: &str = "Only the default agent uses connection profiles";
const OTHER_AGENT: &str = "This connection is for another agent";
const CONNECTION: &str = "agent-fake-1";

const FAKE_SPEC: AccountSpec = AccountSpec {
    program: Some("fake-companion"),
    home_var: "FAKE_AGENT_HOME",
    sign_in: &["fake-login"],
    status: StatusProbe {
        args: &["fake-status"],
        signed_in: Answer {
            exit: 0,
            line: None,
        },
        signed_out: Answer {
            exit: 1,
            line: Some("Fake signed out"),
        },
    },
    sign_out: SignOut::ClearFolder,
    clear_env: &["FAKE_AGENT_KEY", "FAKE_AGENT_MODEL_*"],
    fixed_env: &[("FAKE_AGENT_STORE", "file")],
    fixed_config: Some(FixedConfig {
        file: "fake.toml",
        key: "fake_store",
        value: "file",
    }),
    systems: &[Os::Linux, Os::Macos],
};

// Every system but the one the test runs on.
#[cfg(target_os = "macos")]
const ELSEWHERE: &[Os] = &[Os::Linux, Os::Windows];
#[cfg(windows)]
const ELSEWHERE: &[Os] = &[Os::Linux, Os::Macos];
#[cfg(not(any(target_os = "macos", windows)))]
const ELSEWHERE: &[Os] = &[Os::Macos, Os::Windows];

const ELSEWHERE_SPEC: AccountSpec = AccountSpec {
    systems: ELSEWHERE,
    ..FAKE_SPEC
};

const FAKE_ROW: AgentRow = AgentRow {
    id: "fake-folder-agent",
    programs: &["fake-row"],
    args: &["--fake-acp"],
    hint: "npm",
    licence: "Apache-2.0",
    account: Some(&FAKE_SPEC),
};

const ELSEWHERE_ROW: AgentRow = AgentRow {
    id: "fake-elsewhere-agent",
    account: Some(&ELSEWHERE_SPEC),
    ..FAKE_ROW
};

const BARE_ROW: AgentRow = AgentRow {
    id: "fake-bare-agent",
    programs: &["fake-bare"],
    args: &[],
    hint: "npm",
    licence: "Apache-2.0",
    account: None,
};

const FAKE_OWN: OwnSignIn = OwnSignIn {
    program: None,
    sign_in: &["fake-own-login"],
    step: Some("Fake step."),
    sign_out: None,
    why: "Fake reason.",
};

fn host_os() -> Os {
    if cfg!(target_os = "macos") {
        Os::Macos
    } else if cfg!(windows) {
        Os::Windows
    } else {
        Os::Linux
    }
}

fn find_node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join(if cfg!(windows) { "node.exe" } else { "node" }))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

// A placeholder program; the fake sidecar never runs it.
fn write_program(dir: &Path, name: &str) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    let file = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    let path = dir.join(file);
    fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    path
}

fn same(a: &Path, b: &Path) -> bool {
    fs::canonicalize(a).ok().is_some() && fs::canonicalize(a).ok() == fs::canonicalize(b).ok()
}

struct Lab {
    host: AgentHost,
    log: PathBuf,
    dir: tempfile::TempDir,
}

fn lab() -> Lab {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("requests.jsonl");
    let spec = SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-sidecar-acp-host.mjs"),
        env: vec![("FAKE_LOG".to_string(), log.to_string_lossy().into_owned())],
    };
    let host = AgentHost::new(spec, |_, _| {}).with_request_timeout(Duration::from_secs(5));
    Lab { host, log, dir }
}

impl Lab {
    fn work(&self, name: &str) -> PathBuf {
        let path = self.dir.path().join(name);
        fs::create_dir_all(&path).unwrap();
        if cfg!(windows) {
            path
        } else {
            fs::canonicalize(&path).unwrap()
        }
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

    fn wait_state(&self, key: &str, want: &str) {
        let end = Instant::now() + WAIT;
        while Instant::now() < end {
            if self
                .host
                .list()
                .iter()
                .any(|s| s.key == key && s.state == want)
            {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("{key} never reached {want}");
    }
}

fn request(cwd: &Path, extra: Value) -> StartRequest {
    let mut body = json!({ "cwd": cwd.to_string_lossy() });
    for (k, v) in extra.as_object().unwrap() {
        body[k] = v.clone();
    }
    serde_json::from_value(body).unwrap()
}

fn launch(program: &Path) -> Launch {
    Launch {
        agent_id: "custom-1".to_string(),
        name: "Fake agent".to_string(),
        program: program.to_path_buf(),
        args: vec!["--fake-acp".to_string()],
    }
}

fn agents_state(folder: &Path, settings: AgentSettings) -> AgentsState {
    AgentsState {
        folder: folder.to_path_buf(),
        settings: Mutex::new(settings),
        notice: Mutex::new(None),
    }
}

#[derive(Default)]
struct FakeConsent {
    start: bool,
    asked: Mutex<Vec<PathBuf>>,
}

impl FakeConsent {
    fn answering(start: bool) -> Self {
        FakeConsent {
            start,
            asked: Mutex::default(),
        }
    }
}

impl AgentConsent for FakeConsent {
    fn ask_start(&self, _command: &str, program: &Path, _launch: &Path) -> bool {
        self.asked.lock().unwrap().push(program.to_path_buf());
        self.start
    }

    fn ask_add(&self, _command_line: &str, _editing: bool, _secret_warning: bool) -> bool {
        false
    }

    fn pick_program(&self) -> Option<PathBuf> {
        None
    }
}

// Answers no to the terminal's question, so no tab opens.
#[derive(Default)]
struct NoTab {
    asked: Mutex<usize>,
}

impl EditConsent for NoTab {
    fn confirm_delete(&self, _name: &str, _folder_items: Option<(u32, bool)>) -> bool {
        panic!("a sign-in never asks to delete")
    }

    fn confirm_discard(&self, _names: &[String], _kept: &[String], _hunk: bool) -> bool {
        panic!("a sign-in never asks to discard")
    }

    fn confirm_run(&self, _title: &str, _text: &str) -> bool {
        *self.asked.lock().unwrap() += 1;
        false
    }
}

fn profile(id: &str, kind: ProfileKind) -> Profile {
    Profile {
        id: id.into(),
        name: "Fake connection".into(),
        kind,
        models: None,
        default_model: None,
        has_secret: false,
    }
}

fn agent_profile(id: &str, agent: &str) -> Profile {
    profile(
        id,
        ProfileKind::AgentAccount {
            agent: agent.into(),
        },
    )
}

fn store_in(app: &Path) -> ProfileStore {
    ProfileStore::new(&app.join("profiles.json"), Box::new(MemoryStore::new()))
}

// Stored as a saved file holds it, whether or not `save` takes it on this system.
fn stored(app: &Path, profiles: &[Profile]) -> ProfileStore {
    fs::write(
        app.join("profiles.json"),
        serde_json::to_string(profiles).unwrap(),
    )
    .unwrap();
    store_in(app)
}

fn source(rel: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

// The names inside lib.rs's `generate_handler!`, each as its last path segment.
fn handler_names(lib: &str) -> BTreeSet<String> {
    let start = lib
        .find("generate_handler!")
        .expect("lib.rs registers its commands");
    let rest = &lib[start..];
    let open = rest.find('[').expect("the handler's list opens");
    let close = rest[open..].find(']').expect("the handler's list closes") + open;
    rest[open + 1..close]
        .split(',')
        .map(|item| {
            item.trim()
                .rsplit("::")
                .next()
                .unwrap_or("")
                .trim()
                .to_string()
        })
        .filter(|name| !name.is_empty())
        .collect()
}

// The text before `fn <name>(` back to the blank line above it: its attributes.
fn attributes_of<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let at = text
        .find(&format!("fn {name}("))
        .or_else(|| text.find(&format!("fn {name}<")))?;
    let start = text[..at].rfind("\n\n").unwrap_or(0);
    Some(&text[start..at])
}

fn registered_command(name: &str) {
    let names = handler_names(&source("src/lib.rs"));
    assert!(names.contains(name), "{name} is registered: {names:?}");
    let own = source("src/agents/own_sign_in.rs");
    let head = attributes_of(&own, name)
        .unwrap_or_else(|| panic!("{name} is defined in agents/own_sign_in.rs"));
    assert!(
        head.contains("tauri::command"),
        "{name} is a command: {head}"
    );
}

fn plain_data<T: Clone + Copy + Debug + PartialEq + Eq>(value: &T) -> T {
    *value
}

#[test]
fn the_row_types_compile_with_no_account() {
    let bare = AgentRow {
        id: "fake-bare-agent",
        programs: &["fake-bare"],
        args: &[],
        hint: "npm",
        licence: "Apache-2.0",
        account: None,
    };
    assert!(bare.account.is_none());
    let spec: Option<&'static AccountSpec> = FAKE_ROW.account;
    let spec = spec.expect("a row may carry a spec");
    assert_eq!(plain_data(spec), FAKE_SPEC);
    assert_eq!(plain_data(&spec.status), FAKE_SPEC.status);
    assert_eq!(
        plain_data(&spec.status.signed_out).line,
        Some("Fake signed out")
    );
    assert_eq!(plain_data(&spec.sign_out), SignOut::ClearFolder);
    assert_ne!(SignOut::Args(&["fake-logout"]), SignOut::ClearFolder);
    assert_eq!(plain_data(&spec.fixed_config.unwrap()).key, "fake_store");
    assert_eq!(plain_data(&FAKE_OWN), FAKE_OWN);
    assert_ne!(plain_data(&RowConnection::Folder), RowConnection::Own);
    let _: fn(&AgentRow, Os) -> Option<&'static AccountSpec> = account_on;
    let _: fn(&AgentRow, Os) -> Option<RowConnection> = connection_on;
    let _: fn(&AgentRow, Os, Option<&OwnSignIn>) -> Option<RowConnection> = connection_on_with;
    let _: fn(&str) -> Option<&'static OwnSignIn> = own_sign_in;
    assert_eq!(
        FOLDER_WHY,
        "It keeps its sign-in in a folder Peroun gives it, so it can have more than one account."
    );
    let specs: Vec<&str> = rows()
        .iter()
        .filter(|r| r.account.is_some())
        .map(|r| r.id)
        .collect();
    assert_eq!(specs, ["codex-acp", "kimi"]);
}

#[test]
fn account_on_reads_systems() {
    const ALL: [Os; 3] = [Os::Linux, Os::Macos, Os::Windows];
    assert_eq!(account_on(&FAKE_ROW, Os::Linux), Some(&FAKE_SPEC));
    assert_eq!(account_on(&FAKE_ROW, Os::Macos), Some(&FAKE_SPEC));
    assert_eq!(account_on(&FAKE_ROW, Os::Windows), None);
    for os in ALL {
        assert_eq!(account_on(&BARE_ROW, os), None, "{os:?}");
        assert_eq!(
            account_on(&ELSEWHERE_ROW, os).is_some(),
            ELSEWHERE.contains(&os),
            "{os:?}"
        );
    }
    for id in ["codex-acp", "kimi"] {
        let r = row(id).unwrap();
        for os in [Os::Linux, Os::Macos] {
            assert!(account_on(r, os).is_some(), "{id} on {os:?}");
        }
        assert_eq!(account_on(r, Os::Windows), None, "{id} on Windows");
    }
    for r in rows().iter().filter(|r| r.account.is_none()) {
        for os in ALL {
            assert_eq!(account_on(r, os), None, "{} on {os:?}", r.id);
        }
    }
}

#[test]
fn the_kind_serialises_as_agent_account() {
    let kind = ProfileKind::AgentAccount {
        agent: "codex-acp".into(),
    };
    let wire = json!({ "type": "agentAccount", "agent": "codex-acp" });
    assert_eq!(serde_json::to_value(&kind).unwrap(), wire);
    let back: ProfileKind = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(back, kind);
    let saved = serde_json::to_value(agent_profile(CONNECTION, "codex-acp")).unwrap();
    assert_eq!(saved["id"], CONNECTION);
    assert_eq!(saved["kind"], wire);
    let read: Profile = serde_json::from_value(saved).unwrap();
    assert_eq!(read.kind, kind);
}

#[test]
fn the_default_agent_never_takes_the_kind() {
    let dir = tempfile::tempdir().unwrap();
    let app = dir.path().join("app");
    fs::create_dir_all(&app).unwrap();
    let helper = dir.path().join("peroun-key");
    fs::write(&helper, "").unwrap();
    let store = store_in(&app);
    let saved = store.save(agent_profile(CONNECTION, "codex-acp"), None);
    let store = match saved {
        Ok(()) => store,
        Err(e) if cfg!(windows) => {
            eprintln!("not saved on this system ({e}); stored as a file holds it");
            stored(&app, &[agent_profile(CONNECTION, "codex-acp")])
        }
        Err(e) => panic!("a codex-acp connection saves here: {e}"),
    };

    assert_eq!(
        store.settings_for_start(CONNECTION, &helper).unwrap_err(),
        OTHER_AGENT
    );
    assert_eq!(store.config_dir_for(CONNECTION), None);
    let roots = store.account_roots();
    assert!(
        roots.iter().all(|(id, _)| id != CONNECTION),
        "the default agent's index never takes the kind's folder: {roots:?}"
    );
    assert!(
        store
            .settings_for_start("inherit", &helper)
            .unwrap()
            .is_none()
    );
}

#[test]
fn connection_on_answers_the_kinds() {
    assert_eq!(
        connection_on_with(&FAKE_ROW, Os::Linux, None),
        Some(RowConnection::Folder)
    );
    assert_eq!(
        connection_on_with(&FAKE_ROW, Os::Linux, Some(&FAKE_OWN)),
        Some(RowConnection::Folder)
    );
    assert_eq!(connection_on_with(&FAKE_ROW, Os::Windows, None), None);
    assert_eq!(
        connection_on_with(&FAKE_ROW, Os::Windows, Some(&FAKE_OWN)),
        Some(RowConnection::Own)
    );
    assert_eq!(
        connection_on_with(&BARE_ROW, Os::Linux, Some(&FAKE_OWN)),
        Some(RowConnection::Own)
    );
    assert_eq!(connection_on_with(&BARE_ROW, Os::Linux, None), None);
    for id in ["codex-acp", "kimi"] {
        for os in [Os::Linux, Os::Macos] {
            assert_eq!(
                connection_on(row(id).unwrap(), os),
                Some(RowConnection::Folder),
                "{id} on {os:?}"
            );
        }
    }
}

#[test]
fn the_companion_is_found_beside_the_row_first() {
    let dir = tempfile::tempdir().unwrap();
    let beside = dir.path().join("row-bin");
    let on_path = dir.path().join("path-bin");
    let empty = dir.path().join("empty-bin");
    fs::create_dir_all(&empty).unwrap();
    let row_program = write_program(&beside, "fake-row");
    let near = write_program(&beside, "fake-companion");
    let far = write_program(&on_path, "fake-companion");
    let path = std::env::join_paths([&empty, &on_path]).unwrap();
    let find =
        |found: Option<&Path>, path: &OsStr| companion(&FAKE_ROW, "fake-companion", found, path);

    let got =
        find(Some(row_program.as_path()), path.as_os_str()).expect("the companion beside the row");
    assert!(same(&got, &near), "{got:?}");
    let got = find(None, path.as_os_str()).expect("the companion on the path");
    assert!(same(&got, &far), "{got:?}");

    let alone = write_program(&dir.path().join("alone-bin"), "fake-row");
    let got = find(Some(alone.as_path()), path.as_os_str()).expect("the path when none is beside");
    assert!(same(&got, &far), "{got:?}");

    let nowhere = std::env::join_paths([&empty]).unwrap();
    assert_eq!(find(Some(alone.as_path()), nowhere.as_os_str()), None);
    assert_eq!(find(None, nowhere.as_os_str()), None);
    let got = find(Some(row_program.as_path()), nowhere.as_os_str())
        .expect("beside, with nothing on the path");
    assert!(same(&got, &near), "{got:?}");
    assert_eq!(
        companion(
            &FAKE_ROW,
            "fake-missing",
            Some(row_program.as_path()),
            path.as_os_str()
        ),
        None
    );
}

#[test]
fn agent_params_carry_the_env_only_when_given() {
    let lab = lab();
    let cwd = lab.work("work");
    let program = write_program(&lab.work("bin"), "fake-agent");
    let plain = json!({
        "program": program.to_string_lossy(),
        "args": ["--fake-acp"],
        "name": "Fake agent",
    });
    let req = || request(&cwd, json!({ "agentId": "custom-1" }));

    let kept = lab.host.start_agent(req(), &launch(&program)).unwrap();
    lab.wait_state(&kept, "ready");
    let none = lab
        .host
        .start_agent_in(req(), &launch(&program), None)
        .unwrap();
    lab.wait_state(&none, "ready");
    let env = ConnectionEnv {
        set: vec![
            ("FAKE_AGENT_HOME".into(), "/tmp/fake-connection-a".into()),
            ("FAKE_AGENT_STORE".into(), "file".into()),
        ],
        unset: vec!["FAKE_AGENT_KEY".into(), "OPENAI_API_KEY".into()],
        unset_prefixes: vec![],
    };
    let on = request(
        &cwd,
        json!({ "agentId": "custom-1", "profileId": CONNECTION }),
    );
    let with = lab
        .host
        .start_agent_in(on, &launch(&program), Some(&env))
        .unwrap();
    lab.wait_state(&with, "ready");

    let starts = lab.sent("session/start");
    assert_eq!(starts.len(), 3, "{starts:?}");
    let of = |key: &str| -> Value {
        starts
            .iter()
            .find(|s| s["sessionKey"] == key)
            .unwrap_or_else(|| panic!("no start for {key}: {starts:?}"))
            .clone()
    };
    for key in [&kept, &none] {
        let sent = of(key.as_str());
        assert_eq!(sent["agent"], plain, "{key}");
        for absent in ["env", "unset", "unsetPrefixes", "connection"] {
            assert!(sent["agent"].get(absent).is_none(), "{absent}: {sent}");
            assert!(sent.get(absent).is_none(), "{absent}: {sent}");
        }
    }
    let sent = of(with.as_str());
    let agent = &sent["agent"];
    for field in ["program", "args", "name"] {
        assert_eq!(agent[field], plain[field], "{field}");
    }
    assert_eq!(
        agent["env"],
        json!({ "FAKE_AGENT_HOME": "/tmp/fake-connection-a", "FAKE_AGENT_STORE": "file" })
    );
    assert_eq!(agent["unset"], json!(["FAKE_AGENT_KEY", "OPENAI_API_KEY"]));
    assert_eq!(
        agent["unsetPrefixes"],
        json!([]),
        "present, even when empty"
    );
    assert!(sent.get("env").is_none(), "{sent}");
    lab.host.shutdown();
}

fn fake_env(folder: &str) -> ConnectionEnv {
    ConnectionEnv {
        set: vec![("FAKE_AGENT_HOME".into(), folder.into())],
        unset: vec!["FAKE_AGENT_KEY".into()],
        unset_prefixes: vec!["FAKE_AGENT_MODEL_".into()],
    }
}

#[test]
fn a_session_keeps_its_profile() {
    let lab = lab();
    let cwd = lab.work("work");
    let program = write_program(&lab.work("bin"), "fake-agent");
    let on = request(
        &cwd,
        json!({ "agentId": "custom-1", "profileId": CONNECTION }),
    );
    let agent = lab
        .host
        .start_agent_in(on, &launch(&program), Some(&fake_env("/tmp/fake-a")))
        .unwrap();
    lab.wait_state(&agent, "ready");
    let mine = request(
        &cwd,
        json!({ "agentId": "custom-1", "profileId": "inherit" }),
    );
    let inherit = lab.host.start_agent(mine, &launch(&program)).unwrap();
    lab.wait_state(&inherit, "ready");
    let plain = lab
        .host
        .start_agent(
            request(&cwd, json!({ "agentId": "custom-1" })),
            &launch(&program),
        )
        .unwrap();
    lab.wait_state(&plain, "ready");
    let default = lab
        .host
        .start(
            request(&cwd, json!({ "profileId": "fake-profile-1" })),
            Path::new(CLAUDE),
            None,
        )
        .unwrap();
    lab.wait_state(&default, "ready");

    let profile = |key: &str| lab.host.session_profile(key);
    assert_eq!(profile(agent.as_str()).as_deref(), Some(CONNECTION));
    assert_eq!(profile(inherit.as_str()).as_deref(), Some("inherit"));
    assert_eq!(profile(plain.as_str()), None);
    assert_eq!(profile(default.as_str()).as_deref(), Some("fake-profile-1"));
    assert_eq!(profile("fake-no-such-session"), None);
    lab.host.shutdown();
}

#[test]
fn a_session_on_a_connection_sends_its_connection() {
    let lab = lab();
    let cwd = lab.work("work");
    let program = write_program(&lab.work("bin"), "fake-agent");
    let start = |profile: &str, env: Option<&ConnectionEnv>| {
        let req = request(&cwd, json!({ "agentId": "custom-1", "profileId": profile }));
        let key = lab
            .host
            .start_agent_in(req, &launch(&program), env)
            .unwrap();
        lab.wait_state(&key, "ready");
        key
    };
    let first = start(CONNECTION, Some(&fake_env("/tmp/fake-a")));
    let second = start("agent-fake-2", Some(&fake_env("/tmp/fake-b")));
    let mine = start("inherit", None);

    let starts = lab.sent("session/start");
    let agent_of = |key: &str| -> Value {
        starts
            .iter()
            .find(|s| s["sessionKey"] == key)
            .unwrap_or_else(|| panic!("no start for {key}: {starts:?}"))["agent"]
            .clone()
    };
    let one = agent_of(first.as_str());
    assert_eq!(one["connection"], CONNECTION);
    assert_eq!(one["env"], json!({ "FAKE_AGENT_HOME": "/tmp/fake-a" }));
    assert_eq!(one["unsetPrefixes"], json!(["FAKE_AGENT_MODEL_"]));
    let two = agent_of(second.as_str());
    assert_eq!(two["connection"], "agent-fake-2");
    assert_eq!(two["env"], json!({ "FAKE_AGENT_HOME": "/tmp/fake-b" }));
    let own = agent_of(mine.as_str());
    for absent in ["connection", "env", "unset", "unsetPrefixes"] {
        assert!(own.get(absent).is_none(), "{absent}: {own}");
    }
    lab.host.shutdown();
}

#[test]
fn agents_account_rows_is_registered() {
    registered_command("agents_account_rows");
    let listed = AgentAccountRow {
        id: "fake-own-agent".into(),
        command: "fake-own".into(),
        kind: Some("own".into()),
        ready: false,
        missing: Some("fake-companion".into()),
        unavailable: None,
        why: Some("Fake reason.".into()),
        step: None,
        sign_out: Some("Fake sign-out.".into()),
    };
    let wire = serde_json::to_value(&listed).unwrap();
    let keys: BTreeSet<&str> = wire
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    let want: BTreeSet<&str> = [
        "id",
        "command",
        "kind",
        "ready",
        "missing",
        "unavailable",
        "why",
        "step",
        "signOut",
    ]
    .into_iter()
    .collect();
    assert_eq!(keys, want);
    assert_eq!(wire["signOut"], "Fake sign-out.");
    assert_eq!(wire["unavailable"], Value::Null);

    let found = |_: &AgentRow| -> Option<PathBuf> { None };
    let empty = tempfile::tempdir().unwrap();
    let path = std::env::join_paths([empty.path()]).unwrap();
    let listed = account_rows_with(host_os(), &found, path.as_os_str());
    let ids: Vec<&str> = listed.iter().map(|r| r.id.as_str()).collect();
    assert!(listed.len() <= rows().len(), "{ids:?}");
    assert!(listed.iter().all(|r| !r.ready), "nothing is found: {ids:?}");
    let order: Vec<&str> = rows().iter().map(|r| r.id).collect();
    assert!(
        ids.iter().all(|id| order.contains(id)),
        "only table rows: {ids:?}"
    );
    let mut sorted = ids.clone();
    sorted.sort_by_key(|id| order.iter().position(|o| o == id));
    assert_eq!(ids, sorted, "in the table's order");
}

#[test]
fn agents_own_sign_in_is_registered() {
    registered_command("agents_own_sign_in");
}

fn custom(program: &Path) -> AgentSettings {
    let mut settings = AgentSettings {
        custom: vec![CustomAgent {
            id: "custom-1".to_string(),
            name: "Fake agent".to_string(),
            program: program.to_path_buf(),
            args: vec!["--fake-acp".to_string()],
        }],
        next_custom: 1,
        ..AgentSettings::default()
    };
    settings.consent(program).unwrap();
    settings
}

#[test]
fn a_profile_for_a_row_without_a_spec_is_refused_as_before() {
    let lab = lab();
    let cwd = lab.work("work");
    let bin = lab.work("bin");
    let program = write_program(&bin, "fake-agent");
    let copilot = write_program(&bin, "copilot");
    let mut settings = custom(&program);
    settings.consent(&copilot).unwrap();
    let agents = agents_state(&lab.work("config"), settings);
    let app = lab.work("app");
    let store = stored(&app, &[agent_profile(CONNECTION, "copilot")]);
    let consent = FakeConsent::answering(true);
    let path = std::env::join_paths([&bin]).unwrap();
    let req = |agent: &str, profile: &str| {
        request(&cwd, json!({ "agentId": agent, "profileId": profile }))
    };

    let err = start_request(
        &lab.host,
        &agents,
        &consent,
        req("custom-1", "fake-profile-1"),
    );
    assert_eq!(err.unwrap_err(), NO_PROFILES);
    for profile in ["fake-profile-1", CONNECTION] {
        for profiles in [None, Some(&store)] {
            let got = start_request_in(
                &lab.host,
                &agents,
                profiles,
                &consent,
                req("copilot", profile),
                path.as_os_str(),
            );
            assert_eq!(got.unwrap_err(), NO_PROFILES, "{profile}");
            let got = start_request_in(
                &lab.host,
                &agents,
                profiles,
                &consent,
                req("custom-1", profile),
                path.as_os_str(),
            );
            assert_eq!(got.unwrap_err(), NO_PROFILES, "{profile}");
        }
    }
    assert!(lab.sent("session/start").is_empty());
    assert!(lab.host.list().is_empty());
    lab.host.shutdown();
}

#[test]
fn a_spec_row_off_its_systems_passes_the_refusal() {
    let cwd = tempfile::tempdir().unwrap();
    let on = request(
        cwd.path(),
        json!({ "agentId": ELSEWHERE_ROW.id, "profileId": CONNECTION }),
    );
    let refusal = |req: &StartRequest, row: Option<&AgentRow>| {
        start_refusal(req, row).map(|line| line.to_string())
    };
    assert!(account_on(&ELSEWHERE_ROW, host_os()).is_none());
    assert_eq!(refusal(&on, Some(&ELSEWHERE_ROW)), None);
    assert_eq!(refusal(&on, Some(&FAKE_ROW)), None);
    assert_eq!(refusal(&on, Some(&BARE_ROW)).as_deref(), Some(NO_PROFILES));
    assert_eq!(refusal(&on, None).as_deref(), Some(NO_PROFILES));
    let mine = request(
        cwd.path(),
        json!({ "agentId": BARE_ROW.id, "profileId": "inherit" }),
    );
    assert_eq!(refusal(&mine, Some(&BARE_ROW)), None);
    let bare = request(cwd.path(), json!({ "agentId": BARE_ROW.id }));
    assert_eq!(refusal(&bare, Some(&BARE_ROW)), None);
}

fn env_object(env: &ConnectionEnv) -> Value {
    Value::Object(
        env.set
            .iter()
            .map(|(k, v)| (k.clone(), Value::String(v.clone())))
            .collect(),
    )
}

// Whatever `launch_env` answers for a start is what reaches the sidecar, or the refusal.
#[test]
fn start_request_passes_the_connection_env() {
    let lab = lab();
    let cwd = lab.work("work");
    let bin = lab.work("bin");
    let program = write_program(&bin, "codex-acp");
    let mut settings = AgentSettings::default();
    settings.consent(&program).unwrap();
    let agents = agents_state(&lab.work("config"), settings);
    let app = lab.work("app");
    let store = store_in(&app);
    let saved = store.save(agent_profile(CONNECTION, "codex-acp"), None);
    let store = match saved {
        Ok(()) => store,
        Err(e) if cfg!(windows) => {
            eprintln!("not saved on this system ({e}); stored as a file holds it");
            stored(&app, &[agent_profile(CONNECTION, "codex-acp")])
        }
        Err(e) => panic!("a codex-acp connection saves here: {e}"),
    };
    let consent = FakeConsent::answering(true);
    let path = std::env::join_paths([&bin]).unwrap();
    let req = |profile: &str| {
        request(
            &cwd,
            json!({ "agentId": "codex-acp", "profileId": profile }),
        )
    };

    let expected = launch_env(Some(&store), &req(CONNECTION));
    let started = start_request_in(
        &lab.host,
        &agents,
        Some(&store),
        &consent,
        req(CONNECTION),
        path.as_os_str(),
    );
    match expected {
        Err(line) => {
            assert_eq!(started.unwrap_err(), line);
            assert!(lab.sent("session/start").is_empty());
        }
        Ok(env) => {
            let key = started.expect("the start goes on to the host");
            lab.wait_state(&key, "ready");
            let starts = lab.sent("session/start");
            assert_eq!(starts.len(), 1, "{starts:?}");
            let agent = &starts[0]["agent"];
            assert!(same(
                Path::new(agent["program"].as_str().unwrap()),
                &program
            ));
            match env {
                None => {
                    for absent in ["env", "unset", "unsetPrefixes", "connection"] {
                        assert!(agent.get(absent).is_none(), "{absent}: {agent}");
                    }
                }
                Some(env) => {
                    assert_eq!(agent["env"], env_object(&env));
                    assert_eq!(agent["unset"], json!(env.unset));
                    assert_eq!(agent["unsetPrefixes"], json!(env.unset_prefixes));
                    assert_eq!(agent["connection"], CONNECTION);
                }
            }
            assert_eq!(lab.host.session_profile(&key).as_deref(), Some(CONNECTION));
        }
    }

    assert_eq!(launch_env(Some(&store), &req("inherit")), Ok(None));
    let before = lab.sent("session/start").len();
    let key = start_request_in(
        &lab.host,
        &agents,
        Some(&store),
        &consent,
        req("inherit"),
        path.as_os_str(),
    )
    .unwrap();
    lab.wait_state(&key, "ready");
    let starts = lab.sent("session/start");
    assert_eq!(starts.len(), before + 1);
    let agent = &starts[before]["agent"];
    for absent in ["env", "unset", "unsetPrefixes", "connection"] {
        assert!(agent.get(absent).is_none(), "{absent}: {agent}");
    }
    lab.host.shutdown();
}

// Only a temporary search path and a test hub: nothing of the owner's setup is reached.
#[test]
fn own_sign_in_with_is_the_seam() {
    let lab = lab();
    let ptys = PtyHub::default();
    let empty = lab.work("empty-bin");
    let cwd = lab.work("own-sign-in");
    let agents = agents_state(&lab.work("config"), AgentSettings::default());
    let agent_consent = FakeConsent::answering(false);
    let tab_consent = NoTab::default();
    let path = std::env::join_paths([&empty]).unwrap();
    for id in ["fake-unknown-agent", "copilot", "codex-acp"] {
        let got = own_sign_in_with(
            &lab.host,
            &ptys,
            &agents,
            &agent_consent,
            &tab_consent,
            id,
            path.as_os_str(),
            host_os(),
            &cwd,
        );
        assert!(got.is_err(), "{id}: nothing to sign in with here");
    }
    assert!(agent_consent.asked.lock().unwrap().is_empty());
    assert_eq!(*tab_consent.asked.lock().unwrap(), 0);
    assert!(ptys.list().is_empty());

    let program = write_program(&lab.work("bin"), "fake-bare");
    let _parts: Result<_, String> = own_tab_parts(&BARE_ROW, &FAKE_OWN, &program, host_os());
    assert!(ptys.list().is_empty());
    assert!(lab.sent("session/start").is_empty());
    lab.host.shutdown();
}
