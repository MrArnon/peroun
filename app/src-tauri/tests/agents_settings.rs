use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use peroun_agents::resolve::{Launch, Resolved, resolve};
use peroun_agents::settings::{AgentSettings, CustomAgent, SETTINGS_FILE, canonical};
use peroun_agents::table::{AGENT_PATHEXT, find, row};
use peroun_lib::agents::consent::{SECRET_WARNING, add_text, command_line, start_text};
use peroun_lib::agents::settings as cmd;
use peroun_lib::agents::{AgentConsent, AgentsState};
use tempfile::TempDir;

const NOTICE: &str =
    "Agent settings could not be read; they were kept as agents.json.bad and reset";
const HIDDEN: &str = "This program's path holds hidden characters";
const NOT_HERE: &str = "This program is not on this computer";
#[cfg(unix)]
const NOT_STARTED: &str = "The agent was not started";
const ROW_IDS: [&str; 7] = [
    "codex-acp",
    "gemini",
    "copilot",
    "opencode",
    "qwen",
    "vibe-acp",
    "kimi",
];

#[derive(Clone, Debug, PartialEq, Eq)]
enum Call {
    Start {
        command: String,
        program: PathBuf,
        launch: PathBuf,
    },
    Add {
        command_line: String,
        editing: bool,
        secret: bool,
    },
    Pick,
}

struct Fake {
    start: bool,
    add: bool,
    pick: Option<PathBuf>,
    calls: Mutex<Vec<Call>>,
}

impl Fake {
    fn new(start: bool, add: bool, pick: Option<PathBuf>) -> Self {
        Self {
            start,
            add,
            pick,
            calls: Mutex::new(Vec::new()),
        }
    }

    fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap().clone()
    }
}

impl AgentConsent for Fake {
    fn ask_start(&self, command: &str, program: &Path, launch: &Path) -> bool {
        self.calls.lock().unwrap().push(Call::Start {
            command: command.to_string(),
            program: program.to_path_buf(),
            launch: launch.to_path_buf(),
        });
        self.start
    }

    fn ask_add(&self, command_line: &str, editing: bool, secret_warning: bool) -> bool {
        self.calls.lock().unwrap().push(Call::Add {
            command_line: command_line.to_string(),
            editing,
            secret: secret_warning,
        });
        self.add
    }

    fn pick_program(&self) -> Option<PathBuf> {
        self.calls.lock().unwrap().push(Call::Pick);
        self.pick.clone()
    }
}

struct Env {
    _tmp: TempDir,
    root: PathBuf,
    config: PathBuf,
    bin: PathBuf,
}

fn env() -> Env {
    let tmp = TempDir::new().unwrap();
    let root = canonical(tmp.path()).unwrap();
    let (config, bin) = (root.join("config"), root.join("bin"));
    fs::create_dir_all(&config).unwrap();
    fs::create_dir_all(&bin).unwrap();
    Env {
        _tmp: tmp,
        root,
        config,
        bin,
    }
}

fn program(dir: &Path, name: &str) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    let file = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    let path = dir.join(file);
    fs::write(&path, b"#!/bin/sh\nexit 0\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    path
}

fn pathext() -> Option<&'static OsStr> {
    cfg!(windows).then(|| OsStr::new(AGENT_PATHEXT))
}

fn path_of(dirs: &[&Path]) -> OsString {
    std::env::join_paths(dirs).unwrap()
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

fn state(folder: &Path) -> AgentsState {
    let (settings, notice) = AgentSettings::load(folder).unwrap();
    AgentsState {
        folder: folder.to_path_buf(),
        settings: Mutex::new(settings),
        notice: Mutex::new(notice),
    }
}

fn saved(folder: &Path) -> AgentSettings {
    let (settings, notice) = AgentSettings::load(folder).unwrap();
    assert_eq!(notice, None);
    settings
}

fn file_bytes(folder: &Path) -> Option<Vec<u8>> {
    fs::read(folder.join(SETTINGS_FILE)).ok()
}

fn with_custom(st: &AgentsState, name: &str, program: &Path, args: &[&str]) -> String {
    let mut s = st.settings.lock().unwrap();
    peroun_agents::custom::add_custom(&mut s, name, program.to_path_buf(), strings(args)).unwrap()
}

fn launch_of(resolved: Resolved) -> Launch {
    match resolved {
        Resolved::Ready(launch) | Resolved::NeedsConsent(launch) => launch,
        other => panic!("{other:?}"),
    }
}

#[test]
fn agents_list_shapes() {
    let e = env();
    fs::write(e.config.join(SETTINGS_FILE), b"{not json").unwrap();
    let gemini = program(&e.bin, "gemini");
    let build = program(&e.root.join("builds"), "fake-opencode-build");
    let mine = program(&e.root.join("own"), "fake-own-agent");
    let st = state(&e.config);
    st.settings
        .lock()
        .unwrap()
        .chosen
        .insert("opencode".to_string(), build.clone());
    let id = with_custom(&st, "My agent", &mine, &["--acp"]);
    st.settings.lock().unwrap().consent(&gemini).unwrap();
    let path = path_of(&[&e.bin]);

    let list = cmd::agents_list(&st, &path, pathext());
    assert_eq!(list.notice.as_deref(), Some(NOTICE));
    let ids: Vec<&str> = list.agents.iter().map(|a| a.id.as_str()).collect();
    let mut expected = ROW_IDS.to_vec();
    expected.push(&id);
    assert_eq!(ids, expected);
    let by = |id: &str| list.agents.iter().find(|a| a.id == id).unwrap().clone();

    let found = find(row("gemini").unwrap(), &path, pathext()).unwrap();
    let g = by("gemini");
    assert_eq!(g.command, "gemini --acp");
    assert_eq!(g.found, Some(text(&found)));
    assert_eq!(g.chosen, None);
    assert_eq!(g.hint.as_deref(), Some("npm"));
    assert_eq!(g.licence.as_deref(), Some("Apache-2.0"));
    assert!(!g.custom);
    assert!(g.consented);

    let o = by("opencode");
    assert_eq!(o.found, Some(text(&build)));
    assert_eq!(o.chosen, Some(text(&build)));
    assert_eq!(o.licence.as_deref(), Some("MIT"));
    assert!(!o.consented);

    let c = by("codex-acp");
    assert_eq!((c.found, c.chosen, c.consented), (None, None, false));
    assert_eq!(c.hint.as_deref(), Some("npm"));
    assert_eq!(by("vibe-acp").hint.as_deref(), Some("uv"));

    let m = by(&id);
    assert_eq!(id, "custom-1");
    assert_eq!(m.name, "My agent");
    assert_eq!(m.found, Some(text(&mine)));
    assert_eq!((m.chosen, m.hint, m.licence), (None, None, None));
    assert!(m.custom);
    assert!(!m.consented);

    let again = cmd::agents_list(&st, &path, pathext());
    assert_eq!(again.notice, None);
    assert_eq!(again.agents, list.agents);

    cmd::clear_program(&st, "opencode").unwrap();
    assert!(!saved(&e.config).chosen.contains_key("opencode"));
    let cleared = cmd::agents_list(&st, &path, pathext());
    let o = cleared.agents.iter().find(|a| a.id == "opencode").unwrap();
    assert_eq!((o.found.clone(), o.chosen.clone()), (None, None));
}

#[test]
fn agents_dto_shapes() {
    let e = env();
    program(&e.bin, "gemini");
    let st = state(&e.config);
    with_custom(&st, "My agent", &program(&e.bin, "fake-own"), &[]);
    let list = cmd::agents_list(&st, &path_of(&[&e.bin]), pathext());
    let value = serde_json::to_value(&list).unwrap();
    let keys: BTreeSet<&str> = value
        .as_object()
        .unwrap()
        .keys()
        .map(|k| k.as_str())
        .collect();
    assert_eq!(keys, BTreeSet::from(["agents", "notice"]));
    assert!(value["notice"].is_null());
    let agents = value["agents"].as_array().unwrap();
    assert_eq!(agents.len(), ROW_IDS.len() + 1);
    let want = BTreeSet::from([
        "id",
        "name",
        "command",
        "found",
        "chosen",
        "hint",
        "licence",
        "custom",
        "consented",
    ]);
    for agent in agents {
        let keys: BTreeSet<&str> = agent
            .as_object()
            .unwrap()
            .keys()
            .map(|k| k.as_str())
            .collect();
        assert_eq!(keys, want, "{agent}");
    }
    assert!(agents[0]["found"].is_null());
    assert!(agents[1]["found"].is_string());
    assert_eq!(agents[1]["custom"], false);
    assert_eq!(agents[7]["custom"], true);
    assert!(agents[7]["hint"].is_null());
    assert!(agents[7]["licence"].is_null());
}

#[test]
fn add_custom_confirms_the_command_line() {
    let e = env();
    let prog = program(&e.bin, "fake-own-agent");
    assert!(!text(&prog).contains(char::is_whitespace));
    let st = state(&e.config);
    let args = strings(&["--flag", "two words", "", "a  b"]);
    let expected = format!("{} --flag \"two words\" \"\" \"a  b\"", text(&prog));
    assert_eq!(command_line(&prog, &args), expected);

    let fake = Fake::new(true, true, Some(prog.clone()));
    let path = path_of(&[&e.bin]);
    let info = cmd::add_custom(
        &st,
        &fake,
        "My agent".to_string(),
        args.clone(),
        &path,
        pathext(),
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        fake.calls(),
        vec![
            Call::Pick,
            Call::Add {
                command_line: expected,
                editing: false,
                secret: false,
            },
        ]
    );
    assert_eq!(info.id, "custom-1");
    assert_eq!(info.name, "My agent");
    assert!(info.custom);
    assert_eq!(info.found, Some(text(&prog)));
    let kept = CustomAgent {
        id: "custom-1".to_string(),
        name: "My agent".to_string(),
        program: prog,
        args,
    };
    assert_eq!(saved(&e.config).custom, vec![kept.clone()]);
    assert_eq!(st.settings.lock().unwrap().custom, vec![kept]);

    let spaced = if cfg!(windows) {
        PathBuf::from("C:\\fake tools\\agent.exe")
    } else {
        PathBuf::from("/fake tools/agent")
    };
    assert_eq!(
        command_line(&spaced, &strings(&["x"])),
        format!("\"{}\" x", text(&spaced))
    );
    assert_eq!(command_line(&spaced, &[]), format!("\"{}\"", text(&spaced)));
}

#[test]
fn secret_arguments_are_warned() {
    assert_eq!(
        SECRET_WARNING,
        "An argument looks like a secret. It will be kept in clear in Peroun's agent settings \
         and passed on the agent's command line; the agent's own configuration is a safer \
         place for it."
    );
    let e = env();
    let prog = program(&e.bin, "fake-own-agent");
    let st = state(&e.config);
    let path = path_of(&[&e.bin]);
    let secret = strings(&["--api-key", "sk-abcdefghijklmnop"]);
    let fake = Fake::new(true, true, Some(prog.clone()));
    cmd::add_custom(
        &st,
        &fake,
        "My agent".to_string(),
        secret.clone(),
        &path,
        pathext(),
    )
    .unwrap()
    .unwrap();
    let line = command_line(&prog, &secret);
    assert_eq!(
        fake.calls()[1],
        Call::Add {
            command_line: line.clone(),
            editing: false,
            secret: true,
        }
    );
    let (title, body, ok) = add_text(&line, false, true);
    let shown = format!("{title}\n{body}");
    assert!(shown.contains("Add this agent?"), "{shown}");
    assert!(shown.contains("Peroun will start this program:"), "{shown}");
    assert!(body.contains(&line), "{body}");
    assert!(body.ends_with(SECRET_WARNING), "{body}");
    assert_eq!(ok, "Add");

    let plain = strings(&["--verbose"]);
    let fake = Fake::new(true, true, Some(prog.clone()));
    cmd::add_custom(
        &st,
        &fake,
        "Quiet agent".to_string(),
        plain.clone(),
        &path,
        pathext(),
    )
    .unwrap()
    .unwrap();
    let quiet = command_line(&prog, &plain);
    assert_eq!(
        fake.calls()[1],
        Call::Add {
            command_line: quiet.clone(),
            editing: false,
            secret: false,
        }
    );
    let (_, body, _) = add_text(&quiet, false, false);
    assert!(body.contains(&quiet));
    assert!(!body.contains(SECRET_WARNING), "{body}");

    let fake = Fake::new(true, true, None);
    let info = cmd::update_custom(
        &st,
        &fake,
        "custom-2",
        "Quiet agent".to_string(),
        secret.clone(),
        &path,
        pathext(),
    )
    .unwrap()
    .unwrap();
    assert_eq!(info.id, "custom-2");
    assert_eq!(
        fake.calls(),
        vec![Call::Add {
            command_line: line.clone(),
            editing: true,
            secret: true,
        }]
    );
    assert_eq!(add_text(&line, true, true).2, "Save");
    assert_eq!(saved(&e.config).custom[1].args, secret);
}

#[test]
fn the_start_dialog_names_the_program_and_how_it_starts() {
    let e = env();
    let real = program(&e.bin, "fake-real-agent");
    let launch = program(&e.root.join("other"), "fake-start-agent");
    let command = command_line(&launch, &strings(&["--acp"]));

    let (title, body, ok) = start_text(&command, &real, &real);
    assert_eq!(title, "Start agent?");
    assert_eq!(ok, "Start");
    assert_eq!(
        body,
        format!(
            "Start {command} as an agent? It runs as you, with your environment, can read and \
             change files in the folders it works in, and talks to its own service.\n\n\
             Program: {}",
            real.display()
        )
    );

    let (_, started, _) = start_text(&command, &real, &launch);
    assert_eq!(started, format!("{body}\nStarted as: {}", launch.display()));
}

#[cfg(unix)]
#[test]
fn the_start_dialog_shows_the_recorded_path() {
    let e = env();
    let real = program(&e.bin, "fake-real-agent");
    let link = e.bin.join("fake-link-agent");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let st = state(&e.config);
    let id = with_custom(&st, "My agent", &link, &["--acp"]);
    let path = path_of(&[&e.bin]);
    let launch = launch_of(resolve(&st.settings.lock().unwrap(), &id, &path, pathext()));
    assert_eq!(launch.program, link);
    let command = command_line(&link, &launch.args);

    let fake = Fake::new(true, true, None);
    assert_eq!(cmd::ensure_consent(&st, &launch, &fake), Ok(()));
    assert_eq!(
        fake.calls(),
        vec![Call::Start {
            command: command.clone(),
            program: real.clone(),
            launch: link.clone(),
        }]
    );
    assert!(st.settings.lock().unwrap().is_consented(&link));
    assert_eq!(saved(&e.config).consented, BTreeSet::from([real.clone()]));
    assert_eq!(cmd::ensure_consent(&st, &launch, &fake), Ok(()));
    assert_eq!(fake.calls().len(), 1);

    let (title, body, ok) = start_text(&command, &real, &link);
    let shown = format!("{title}\n{body}");
    assert!(shown.contains(&command), "{shown}");
    assert!(shown.contains("as an agent"), "{shown}");
    assert!(
        body.contains(&format!("Program: {}", real.display())),
        "{body}"
    );
    assert!(
        body.contains(&format!("Started as: {}", link.display())),
        "{body}"
    );
    assert_eq!(ok, "Start");
    let (_, same, _) = start_text(&command, &real, &real);
    assert!(
        same.contains(&format!("Program: {}", real.display())),
        "{same}"
    );
    assert!(!same.contains("Started as:"), "{same}");

    let other = env();
    let st = state(&other.config);
    let refuse = Fake::new(false, true, None);
    assert_eq!(
        cmd::ensure_consent(&st, &launch, &refuse),
        Err(NOT_STARTED.to_string())
    );
    assert!(!st.settings.lock().unwrap().is_consented(&link));
    assert!(saved(&other.config).consented.is_empty());
}

#[test]
fn removing_a_custom_agent_forgets_its_sessions() {
    let e = env();
    let st = state(&e.config);
    let id = with_custom(&st, "My agent", &program(&e.bin, "fake-own"), &[]);
    let other = with_custom(&st, "Other agent", &program(&e.bin, "fake-other"), &[]);
    st.settings.lock().unwrap().save(&e.config).unwrap();

    let mut seen = Vec::new();
    cmd::remove_custom(&st, &id, |forgotten| {
        let on_disk = saved(&e.config);
        seen.push((
            forgotten.to_string(),
            on_disk.custom.iter().any(|c| c.id == forgotten),
        ));
        Ok(())
    })
    .unwrap();
    assert_eq!(seen, vec![(id.clone(), false)]);
    let ids: Vec<String> = saved(&e.config).custom.into_iter().map(|c| c.id).collect();
    assert_eq!(ids, vec![other.clone()]);
    assert!(
        st.settings
            .lock()
            .unwrap()
            .custom
            .iter()
            .all(|c| c.id != id)
    );

    cmd::remove_custom_in(&st, None, &other).unwrap();
    assert!(saved(&e.config).custom.is_empty());
}

#[test]
fn consent_names_the_command_that_runs() {
    let e = env();
    program(&e.bin, "gemini");
    let mine = program(&e.root.join("own"), "fake-own-agent");
    let st = state(&e.config);
    let id = with_custom(&st, "My agent", &mine, &["--acp", "fake value"]);
    let path = path_of(&[&e.bin]);
    let (row_launch, own_launch) = {
        let s = st.settings.lock().unwrap();
        (
            launch_of(resolve(&s, "gemini", &path, pathext())),
            launch_of(resolve(&s, &id, &path, pathext())),
        )
    };

    let fake = Fake::new(true, true, None);
    cmd::ensure_consent(&st, &row_launch, &fake).unwrap();
    match &fake.calls()[..] {
        [
            Call::Start {
                command, launch, ..
            },
        ] => {
            assert_eq!(command, "gemini --acp");
            assert_eq!(launch, &row_launch.program);
        }
        other => panic!("{other:?}"),
    }

    let fake = Fake::new(true, true, None);
    cmd::ensure_consent(&st, &own_launch, &fake).unwrap();
    let calls = fake.calls();
    match &calls[..] {
        [Call::Start { command, .. }] => {
            assert_eq!(
                command,
                &command_line(&own_launch.program, &own_launch.args)
            );
        }
        other => panic!("{other:?}"),
    }
    assert!(!format!("{calls:?}").contains("My agent"), "{calls:?}");
}

#[test]
fn network_and_hidden_program_paths_are_refused_early() {
    let e = env();
    let path = path_of(&[&e.bin]);
    let cases = [
        (PathBuf::from(r"\\host\share\a.exe"), NOT_HERE),
        (PathBuf::from("//host/a"), NOT_HERE),
        (e.bin.join("fake\u{202E}agent"), HIDDEN),
    ];
    for (bad, line) in cases {
        let st = state(&e.config);
        assert_eq!(file_bytes(&e.config), None);

        let fake = Fake::new(true, true, Some(bad.clone()));
        assert_eq!(
            cmd::pick_program(&st, &fake, "gemini"),
            Err(line.to_string()),
            "{}",
            bad.display()
        );
        assert_eq!(fake.calls(), vec![Call::Pick]);
        assert!(st.settings.lock().unwrap().chosen.is_empty());
        assert_eq!(file_bytes(&e.config), None);

        let fake = Fake::new(true, true, Some(bad.clone()));
        let added = cmd::add_custom(
            &st,
            &fake,
            "My agent".to_string(),
            strings(&["--acp"]),
            &path,
            pathext(),
        );
        assert_eq!(added, Err(line.to_string()), "{}", bad.display());
        assert_eq!(fake.calls(), vec![Call::Pick]);
        assert!(st.settings.lock().unwrap().custom.is_empty());
        assert_eq!(file_bytes(&e.config), None);

        let kept = AgentSettings {
            custom: vec![CustomAgent {
                id: "custom-1".to_string(),
                name: "My agent".to_string(),
                program: bad.clone(),
                args: vec![],
            }],
            next_custom: 1,
            ..AgentSettings::default()
        };
        assert_eq!(
            resolve(&kept, "custom-1", &path, pathext()),
            Resolved::Refused {
                reason: line.to_string()
            }
        );
    }
}

#[cfg(windows)]
#[test]
fn chosen_programs_are_kept_in_plain_form() {
    let e = env();
    let prog = program(&e.bin, "gemini");
    assert!(!text(&prog).starts_with(r"\\"));
    let verbatim = PathBuf::from(format!(r"\\?\{}", text(&prog)));
    let st = state(&e.config);
    let fake = Fake::new(true, true, Some(verbatim));
    assert_eq!(
        cmd::pick_program(&st, &fake, "gemini"),
        Ok(Some(text(&prog)))
    );
    assert_eq!(saved(&e.config).chosen.get("gemini"), Some(&prog));
    let list = cmd::agents_list(&st, OsStr::new(""), pathext());
    let gemini = list.agents.iter().find(|a| a.id == "gemini").unwrap();
    assert_eq!(gemini.chosen, Some(text(&prog)));
    assert_eq!(gemini.found, Some(text(&prog)));
}

#[test]
fn custom_programs_come_from_the_dialog() {
    let e = env();
    let prog = program(&e.bin, "fake-dialog-agent");
    let other = program(&e.bin, "fake-other-agent");
    let st = state(&e.config);
    let path = path_of(&[&e.bin]);
    let args = vec!["--config".to_string(), text(&other)];

    let fake = Fake::new(true, true, Some(prog.clone()));
    assert!(cmd::add_custom(&st, &fake, String::new(), args.clone(), &path, pathext()).is_err());
    assert!(fake.calls().is_empty());

    let fake = Fake::new(true, true, Some(prog.clone()));
    let info = cmd::add_custom(
        &st,
        &fake,
        "My agent".to_string(),
        args.clone(),
        &path,
        pathext(),
    )
    .unwrap()
    .unwrap();
    assert_eq!(info.found, Some(text(&prog)));
    assert_eq!(fake.calls()[0], Call::Pick);
    let kept = &saved(&e.config).custom[0];
    assert_eq!(kept.program, prog);
    assert_eq!(kept.args, args);
    let launch = launch_of(resolve(
        &st.settings.lock().unwrap(),
        &info.id,
        &path,
        pathext(),
    ));
    assert_eq!(launch.program, prog);
    assert_eq!(launch.args, args);

    let fake = Fake::new(true, true, None);
    assert_eq!(
        cmd::update_custom(
            &st,
            &fake,
            &info.id,
            "Renamed".to_string(),
            vec![],
            &path,
            pathext()
        )
        .unwrap()
        .map(|i| i.found),
        Some(Some(text(&prog)))
    );
    assert!(!fake.calls().contains(&Call::Pick));
    assert_eq!(saved(&e.config).custom[0].program, prog);
}

#[test]
fn cancelled_dialogs_change_nothing() {
    let e = env();
    let prog = program(&e.bin, "fake-own-agent");
    let st = state(&e.config);
    let id = with_custom(&st, "My agent", &prog, &["--acp"]);
    st.settings.lock().unwrap().save(&e.config).unwrap();
    let before = file_bytes(&e.config).unwrap();
    let settings_before = st.settings.lock().unwrap().clone();
    let path = path_of(&[&e.bin]);
    let unchanged = |st: &AgentsState| {
        assert_eq!(file_bytes(&e.config).as_deref(), Some(&before[..]));
        assert_eq!(*st.settings.lock().unwrap(), settings_before);
    };

    let fake = Fake::new(true, true, None);
    assert_eq!(cmd::pick_program(&st, &fake, "gemini"), Ok(None));
    unchanged(&st);

    let fake = Fake::new(true, true, None);
    let added = cmd::add_custom(
        &st,
        &fake,
        "New agent".to_string(),
        vec![],
        &path,
        pathext(),
    );
    assert_eq!(added, Ok(None));
    assert_eq!(fake.calls(), vec![Call::Pick]);
    unchanged(&st);

    let fake = Fake::new(true, false, Some(prog.clone()));
    let added = cmd::add_custom(
        &st,
        &fake,
        "New agent".to_string(),
        vec![],
        &path,
        pathext(),
    );
    assert_eq!(added, Ok(None));
    assert_eq!(fake.calls().len(), 2);
    unchanged(&st);

    let fake = Fake::new(true, false, None);
    let updated = cmd::update_custom(
        &st,
        &fake,
        &id,
        "Renamed".to_string(),
        vec![],
        &path,
        pathext(),
    );
    assert_eq!(updated, Ok(None));
    unchanged(&st);
}
