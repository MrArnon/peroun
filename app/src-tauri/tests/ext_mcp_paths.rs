use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use peroun_cli::command::Scope;
use peroun_cli::run::{Output, RunError, RunSpec};
use peroun_lib::{
    Consent, ConsentRequest, CoreConfig, ErrorCode, ExtEvent, ExtensionsCore, InstallHelper,
    JobError, JobState, McpAddRequest, McpAddServer, Runner, SecretPair,
};
use peroun_secrets::SecretStore;
use serde_json::{Value, json};

const T0: u64 = 1_767_000_000_000;
const ENTRY: &str = "mcp-0123456789abcdef01234567";

type Calls = Arc<Mutex<Vec<String>>>;

struct Agent {
    answer: fn(&[String]) -> Output,
    runs: Calls,
}

fn out(code: i32, stdout: &str) -> Output {
    Output {
        code: Some(code),
        stdout: stdout.as_bytes().to_vec(),
        stderr: String::new(),
        stderr_truncated: false,
    }
}

fn ok_reply(_: &[String]) -> Output {
    out(0, "done\n")
}

impl Runner for Agent {
    fn run(&self, spec: &RunSpec) -> Result<Output, RunError> {
        self.runs.lock().unwrap().push(spec.args.join(" "));
        Ok((self.answer)(&spec.args))
    }
}

struct Asked {
    calls: Calls,
}

impl Consent for Asked {
    fn confirm(&self, request: &ConsentRequest) -> bool {
        self.calls
            .lock()
            .unwrap()
            .push(format!("confirm {request:?}"));
        true
    }

    fn confirm_saving(&self, request: &ConsentRequest, saved: &[String]) -> bool {
        let line = format!("saving {request:?} {saved:?}");
        self.calls.lock().unwrap().push(line);
        true
    }
}

#[derive(Default)]
struct Store {
    map: Mutex<BTreeMap<String, String>>,
    fail_set: bool,
    fail_delete: bool,
}

impl SecretStore for Store {
    fn get(&self, id: &str) -> Result<Option<String>, String> {
        Ok(self.map.lock().unwrap().get(id).cloned())
    }

    fn set(&self, id: &str, secret: &str) -> Result<(), String> {
        if self.fail_set {
            return Err(format!("refused {secret}"));
        }
        self.map.lock().unwrap().insert(id.into(), secret.into());
        Ok(())
    }

    fn delete(&self, id: &str) -> Result<(), String> {
        if self.fail_delete {
            return Err("refused".into());
        }
        self.map.lock().unwrap().remove(id);
        Ok(())
    }
}

struct H {
    core: ExtensionsCore,
    _root: tempfile::TempDir,
    work: PathBuf,
    settings: PathBuf,
    store: Arc<Store>,
    runs: Calls,
    asked: Calls,
    events: Arc<Mutex<Vec<ExtEvent>>>,
}

struct Opts {
    answer: fn(&[String]) -> Output,
    store: Store,
    helper: bool,
    settings: Option<Value>,
    blocked_settings: bool,
}

impl Default for Opts {
    fn default() -> Self {
        Opts {
            answer: ok_reply,
            store: Store::default(),
            helper: true,
            settings: None,
            blocked_settings: false,
        }
    }
}

fn harness(opts: Opts) -> H {
    let root = tempfile::tempdir().unwrap();
    let make = |name: &str| {
        let dir = root.path().join(name);
        fs::create_dir_all(&dir).unwrap();
        dir
    };
    let (home, work, bin) = (make("home"), make("work"), make("bin"));
    let program = bin.join("agent");
    fs::write(&program, "").unwrap();
    let mut settings = make("data").join("extensions.json");
    if opts.blocked_settings {
        fs::write(root.path().join("file"), "").unwrap();
        settings = root.path().join("file").join("extensions.json");
    }
    if let Some(value) = &opts.settings {
        fs::write(&settings, value.to_string()).unwrap();
    }
    let (runs, asked): (Calls, Calls) = Default::default();
    let events = Arc::new(Mutex::new(Vec::new()));
    let store = Arc::new(opts.store);
    let sink = Arc::clone(&events);
    let known = vec![work.clone()];
    let core = ExtensionsCore::new(CoreConfig {
        program: Some(program),
        home,
        env_extra: Vec::new(),
        runner: Arc::new(Agent {
            answer: opts.answer,
            runs: Arc::clone(&runs),
        }),
        consent: Arc::new(Asked {
            calls: Arc::clone(&asked),
        }),
        known: Arc::new(move || known.clone()),
        emit: Arc::new(move |e| sink.lock().unwrap().push(e)),
        secrets: store.clone(),
        mcp_helper: if opts.helper {
            bin.join("peroun-mcp-env")
        } else {
            PathBuf::new()
        },
        settings_file: settings.clone(),
        pick_program: Arc::new(|| None),
        clock: Arc::new(|| T0),
        sessions: Arc::new(Vec::new),
    });
    H {
        core,
        _root: root,
        work,
        settings,
        store,
        runs,
        asked,
        events,
    }
}

impl H {
    fn finish(&self, id: &str) -> Result<Value, JobError> {
        self.core.wait_idle();
        let events = self.events.lock().unwrap();
        let text = format!("{events:?}");
        assert!(!text.contains("fake-value-77"), "{text}");
        events
            .iter()
            .rev()
            .find_map(|e| match e {
                ExtEvent::Job(j) if j.job_id == id && j.state == JobState::Done => {
                    Some(Ok(j.result.clone().unwrap_or(Value::Null)))
                }
                ExtEvent::Job(j) if j.job_id == id && j.state == JobState::Failed => {
                    Some(Err(j.error.clone().unwrap()))
                }
                _ => None,
            })
            .expect("the job finished")
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }

    fn runs(&self) -> Vec<String> {
        self.runs.lock().unwrap().clone()
    }
}

fn pair(name: &str) -> Vec<SecretPair> {
    vec![SecretPair {
        name: name.into(),
        value: "fake-value-77".into(),
    }]
}

fn stdio(args: &[&str], env: Vec<SecretPair>) -> McpAddRequest {
    McpAddRequest {
        name: "demo".into(),
        scope: Scope::User,
        folder: None,
        server: McpAddServer::Stdio {
            command: "node".into(),
            args: args.iter().map(|a| (*a).to_string()).collect(),
            env,
        },
    }
}

fn web(url: &str, headers: Vec<SecretPair>) -> McpAddRequest {
    McpAddRequest {
        name: "demo".into(),
        scope: Scope::User,
        folder: None,
        server: McpAddServer::Sse {
            url: url.into(),
            headers,
        },
    }
}

#[test]
fn last_dialog_names_the_saved_values() {
    let h = harness(Opts::default());
    let id = h
        .core
        .mcp_add(stdio(&["--api-key", "x"], pair("TOKEN")))
        .unwrap();
    h.finish(&id).unwrap();
    let asked = h.asked();
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert!(asked[0].starts_with("confirm StoreInClear"), "{asked:?}");
    assert!(asked[1].starts_with("saving AddProgramServer"), "{asked:?}");
    assert!(asked[1].ends_with("[\"TOKEN\"]"), "{asked:?}");

    let h = harness(Opts::default());
    let id = h
        .core
        .mcp_add(web("https://u:p@h.invalid/sse", pair("Authorization")))
        .unwrap();
    h.finish(&id).unwrap();
    let asked = h.asked();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(asked[0].starts_with("saving StoreInClear"), "{asked:?}");
    assert!(asked[0].ends_with("[\"Authorization\"]"), "{asked:?}");
    assert!(h.runs()[0].starts_with("mcp add-json --scope user demo -"));
}

#[test]
fn keychain_failure_runs_nothing() {
    let h = harness(Opts {
        store: Store {
            fail_set: true,
            ..Store::default()
        },
        ..Opts::default()
    });
    let id = h.core.mcp_add(stdio(&[], pair("TOKEN"))).unwrap();
    let error = h.finish(&id).unwrap_err();
    assert_eq!(error.message, "Could not save the values in the keychain");
    assert!(h.runs().is_empty());
    assert!(!h.settings.exists());
}

#[test]
fn record_failure_deletes_the_entry() {
    let h = harness(Opts {
        blocked_settings: true,
        ..Opts::default()
    });
    let id = h.core.mcp_add(stdio(&[], pair("TOKEN"))).unwrap();
    let error = h.finish(&id).unwrap_err();
    assert_eq!(error.message, "Could not record the keychain entry");
    assert!(h.store.map.lock().unwrap().is_empty());
    assert!(h.runs().is_empty());
}

#[test]
fn without_the_helper_only_plain_servers_are_added() {
    let h = harness(Opts {
        helper: false,
        ..Opts::default()
    });
    let error = h.core.mcp_add(stdio(&[], pair("TOKEN"))).unwrap_err();
    assert_eq!(error.code, ErrorCode::Failed);
    assert!(h.events.lock().unwrap().is_empty());
    let id = h.core.mcp_add(stdio(&["server.mjs"], Vec::new())).unwrap();
    h.finish(&id).unwrap();
    for bad in [
        stdio(
            &[],
            pair("TOKEN").into_iter().chain(pair("TOKEN")).collect(),
        ),
        web("not a url", Vec::new()),
        McpAddRequest {
            server: McpAddServer::Json { json: "[1]".into() },
            ..stdio(&[], Vec::new())
        },
        McpAddRequest {
            scope: Scope::Local,
            ..stdio(&[], Vec::new())
        },
    ] {
        assert_eq!(
            h.core.mcp_add(bad).unwrap_err().code,
            ErrorCode::InvalidInput
        );
    }
}

fn garbage(_: &[String]) -> Output {
    out(0, "nothing to see\n")
}

fn record_file(work: &Path, server: &str) -> Value {
    let folder = fs::canonicalize(work).unwrap();
    json!({
        "version": 1, "intervalMinutes": 5, "healthCommands": {
            "demo": { "program": "/no/such/health-program", "args": [] }
        },
        "keychainEntries": [{
            "server": server, "scope": "local", "folder": folder.to_string_lossy(),
            "entry": ENTRY, "envNames": ["TOKEN"], "headerNames": []
        }],
    })
}

#[test]
fn details_without_a_server_are_a_parse_error() {
    let h = harness(Opts {
        answer: garbage,
        ..Opts::default()
    });
    let id = h.core.mcp_get("demo", None).unwrap();
    assert_eq!(h.finish(&id).unwrap_err().code, ErrorCode::Parse);
    assert_eq!(
        h.core.mcp_get("-x", None).unwrap_err().code,
        ErrorCode::InvalidInput
    );
}

#[test]
fn a_failed_delete_is_reported_and_the_record_dropped() {
    let h = harness(Opts {
        store: Store {
            fail_delete: true,
            ..Store::default()
        },
        ..Opts::default()
    });
    fs::write(&h.settings, record_file(&h.work, "demo").to_string()).unwrap();
    let config = CoreConfig {
        runner: Arc::new(Agent {
            answer: removed_from_local,
            runs: Arc::clone(&h.runs),
        }),
        ..rebuilt(&h, Arc::new(|| T0))
    };
    let h = H {
        core: ExtensionsCore::new(config),
        ..h
    };
    let folder = h.work.to_string_lossy().into_owned();
    let id = h
        .core
        .mcp_remove("demo", Scope::Local, Some(&folder), false)
        .unwrap();
    let message = h.finish(&id).unwrap()["message"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(message.contains("could not delete"), "{message}");
    let left: Value = serde_json::from_str(&fs::read_to_string(&h.settings).unwrap()).unwrap();
    assert_eq!(left["keychainEntries"], json!([]));
    assert_eq!(h.runs(), ["mcp remove --scope local demo"]);
}

fn rebuilt(h: &H, clock: peroun_lib::Clock) -> CoreConfig {
    let known = vec![h.work.clone()];
    let sink = Arc::clone(&h.events);
    CoreConfig {
        program: Some(h.work.join("..").join("bin").join("agent")),
        home: h.work.clone(),
        env_extra: Vec::new(),
        runner: Arc::new(Agent {
            answer: ok_reply,
            runs: Arc::clone(&h.runs),
        }),
        consent: Arc::new(Asked {
            calls: Arc::clone(&h.asked),
        }),
        known: Arc::new(move || known.clone()),
        emit: Arc::new(move |e| sink.lock().unwrap().push(e)),
        secrets: h.store.clone(),
        mcp_helper: PathBuf::new(),
        settings_file: h.settings.clone(),
        pick_program: Arc::new(|| None),
        clock,
        sessions: Arc::new(Vec::new),
    }
}

#[test]
fn a_due_tick_runs_the_health_commands_too() {
    let h = harness(Opts::default());
    fs::write(&h.settings, record_file(&h.work, "demo").to_string()).unwrap();
    let calls = std::sync::atomic::AtomicU64::new(0);
    let clock = move || {
        T0 + 300_000
            * calls
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
                .min(1)
    };
    let h = H {
        core: ExtensionsCore::new(rebuilt(&h, Arc::new(clock))),
        ..h
    };
    h.core.tick();
    h.core.wait_idle();
    assert!(h.events.lock().unwrap().is_empty(), "nothing is watched");
    assert_eq!(
        h.core
            .health_watch(true, Some("/no/such/folder"))
            .unwrap_err()
            .code,
        ErrorCode::UnknownFolder
    );
    h.core.health_watch(true, None).unwrap();
    h.core.tick();
    h.core.wait_idle();
    let events = h.events.lock().unwrap();
    let rows: Vec<Value> = events
        .iter()
        .filter_map(|e| match e {
            ExtEvent::Job(j) if j.state == JobState::Done => j.result.clone(),
            _ => None,
        })
        .collect();
    assert_eq!(rows.len(), 2, "a list and a health run");
    assert!(rows.contains(&json!([{
        "server": "demo", "healthy": false, "line": "program not found", "ranAtMs": T0 + 300_000
    }])));
}

#[test]
fn arguments_need_a_program_and_consent() {
    let h = harness(Opts::default());
    let error = h
        .core
        .health_set_args("demo", vec!["-q".into()])
        .unwrap_err();
    assert_eq!(error.message, "Choose a program first");
    assert_eq!(
        h.core.health_set_args("-x", vec![]).unwrap_err().code,
        ErrorCode::InvalidInput
    );
    h.core.health_remove("absent").unwrap();
    assert_eq!(
        h.core.sessions_in_folder("relative").unwrap_err().code,
        ErrorCode::UnknownFolder
    );
}

#[test]
fn a_corrupt_settings_file_is_kept_before_the_first_write() {
    let h = harness(Opts::default());
    fs::write(&h.settings, "{ not json").unwrap();
    let h = H {
        core: ExtensionsCore::new(rebuilt(&h, Arc::new(|| T0))),
        ..h
    };
    assert_eq!(h.core.health_settings().interval_minutes, 0);
    let error = h.core.health_set_interval(5).unwrap_err();
    assert_eq!(error.code, ErrorCode::Failed);
    assert!(
        error.message.contains("could not be read; it was kept as"),
        "{}",
        error.message
    );
    let dir = h.settings.parent().unwrap();
    let kept: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().contains("extensions.json.corrupt-"))
        .collect();
    assert_eq!(kept.len(), 1);
    assert_eq!(fs::read_to_string(&kept[0]).unwrap(), "{ not json");
    h.core.health_set_interval(5).unwrap();
    assert_eq!(h.core.health_settings().interval_minutes, 5);
    assert_eq!(fs::read_to_string(&kept[0]).unwrap(), "{ not json");
}

#[test]
fn a_failed_helper_install_is_tried_again_by_the_next_add() {
    let h = harness(Opts {
        helper: false,
        ..Opts::default()
    });
    let tries = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = Arc::clone(&tries);
    let copy = h.work.join("helper-copy");
    let install: InstallHelper = Arc::new(move || {
        if counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
            Err("Permission denied (os error 13)".to_string())
        } else {
            Ok(copy.clone())
        }
    });
    let h = H {
        core: ExtensionsCore::new(rebuilt(&h, Arc::new(|| T0))).with_helper_install(install),
        ..h
    };
    let error = h.core.mcp_add(stdio(&[], pair("TOKEN"))).unwrap_err();
    assert_eq!(error.code, ErrorCode::Failed);
    assert_eq!(
        error.message,
        "Peroun could not install its helper for saved values: Permission denied (os error 13)"
    );
    let id = h.core.mcp_add(stdio(&[], pair("TOKEN"))).unwrap();
    h.finish(&id).unwrap();
    let id = h.core.mcp_add(stdio(&[], pair("TOKEN"))).unwrap();
    h.finish(&id).unwrap();
    assert_eq!(
        tries.load(std::sync::atomic::Ordering::SeqCst),
        2,
        "installed once"
    );
}

fn list_without_demo(_: &[String]) -> Output {
    out(
        0,
        "Checking MCP server health…\n\nother: node x.js - ✔ Connected\n",
    )
}

fn list_with_demo(_: &[String]) -> Output {
    out(
        0,
        "Checking MCP server health…\n\ndemo: node x.js - ✔ Connected\n",
    )
}

fn list_with_an_unread_row(_: &[String]) -> Output {
    out(
        0,
        "Checking MCP server health…\n\nbad name: node x.js - ✔ Connected\n",
    )
}

fn listed(answer: fn(&[String]) -> Output) -> (H, Value) {
    let h = harness(Opts::default());
    h.store.map.lock().unwrap().insert(ENTRY.into(), "v".into());
    fs::write(&h.settings, record_file(&h.work, "demo").to_string()).unwrap();
    let config = CoreConfig {
        runner: Arc::new(Agent {
            answer,
            runs: Arc::clone(&h.runs),
        }),
        ..rebuilt(&h, Arc::new(|| T0))
    };
    let h = H {
        core: ExtensionsCore::new(config),
        ..h
    };
    let folder = h.work.to_string_lossy().into_owned();
    let id = h.core.mcp_list(Some(&folder)).unwrap();
    h.finish(&id).unwrap();
    let file: Value = serde_json::from_str(&fs::read_to_string(&h.settings).unwrap()).unwrap();
    (h, file)
}

#[test]
fn a_list_never_deletes_saved_values() {
    for answer in [list_without_demo, list_with_demo, list_with_an_unread_row] {
        let (h, file) = listed(answer);
        assert_eq!(file["keychainEntries"].as_array().unwrap().len(), 1);
        assert!(h.store.map.lock().unwrap().contains_key(ENTRY));
    }
}

fn recorded(answer: fn(&[String]) -> Output) -> H {
    let h = harness(Opts::default());
    h.store.map.lock().unwrap().insert(ENTRY.into(), "v".into());
    fs::write(&h.settings, record_file(&h.work, "demo").to_string()).unwrap();
    let config = CoreConfig {
        runner: Arc::new(Agent {
            answer,
            runs: Arc::clone(&h.runs),
        }),
        mcp_helper: h.work.join("helper"),
        ..rebuilt(&h, Arc::new(|| T0))
    };
    H {
        core: ExtensionsCore::new(config),
        ..h
    }
}

fn entries(h: &H) -> Vec<Value> {
    let file: Value = serde_json::from_str(&fs::read_to_string(&h.settings).unwrap()).unwrap();
    file["keychainEntries"].as_array().unwrap().clone()
}

#[test]
fn an_add_drops_older_records_of_the_same_server() {
    let h = recorded(ok_reply);
    let folder = h.work.to_string_lossy().into_owned();
    let id = h
        .core
        .mcp_add(McpAddRequest {
            scope: Scope::Local,
            folder: Some(folder),
            ..stdio(&[], pair("TOKEN"))
        })
        .unwrap();
    h.finish(&id).unwrap();
    let left = entries(&h);
    assert_eq!(left.len(), 1);
    assert_ne!(left[0]["entry"], json!(ENTRY));
    let store = h.store.map.lock().unwrap();
    assert!(!store.contains_key(ENTRY));
    assert!(store.contains_key(left[0]["entry"].as_str().unwrap()));
}

fn no_such_server(_: &[String]) -> Output {
    Output {
        stderr: "No MCP server named \"demo\" in local scope\n".into(),
        ..out(1, "")
    }
}

fn other_failure(_: &[String]) -> Output {
    Output {
        stderr: "could not write the config\n".into(),
        ..out(1, "")
    }
}

#[test]
fn a_remove_of_a_server_already_gone_deletes_its_values() {
    let h = recorded(no_such_server);
    let folder = h.work.to_string_lossy().into_owned();
    let id = h
        .core
        .mcp_remove("demo", Scope::Local, Some(&folder), true)
        .unwrap();
    let error = h.finish(&id).unwrap_err();
    assert!(
        error.message.contains("deleted the values"),
        "{}",
        error.message
    );
    assert!(entries(&h).is_empty());
    assert!(h.store.map.lock().unwrap().is_empty());

    let h = recorded(other_failure);
    let id = h
        .core
        .mcp_remove("demo", Scope::Local, Some(&folder_of(&h)), true)
        .unwrap();
    let error = h.finish(&id).unwrap_err();
    assert!(!error.message.contains("deleted"), "{}", error.message);
    assert_eq!(entries(&h).len(), 1);
    assert!(h.store.map.lock().unwrap().contains_key(ENTRY));
}

fn folder_of(h: &H) -> String {
    h.work.to_string_lossy().into_owned()
}

struct TimesOut {
    runs: Calls,
}

impl Runner for TimesOut {
    fn run(&self, spec: &RunSpec) -> Result<Output, RunError> {
        self.runs.lock().unwrap().push(spec.args.join(" "));
        Err(RunError::Timeout(std::time::Duration::from_secs(1)))
    }
}

#[test]
fn an_add_that_times_out_keeps_its_values() {
    let h = harness(Opts::default());
    let config = CoreConfig {
        runner: Arc::new(TimesOut {
            runs: Arc::clone(&h.runs),
        }),
        mcp_helper: h.work.join("helper"),
        ..rebuilt(&h, Arc::new(|| T0))
    };
    let h = H {
        core: ExtensionsCore::new(config),
        ..h
    };
    let id = h.core.mcp_add(stdio(&[], pair("TOKEN"))).unwrap();
    let error = h.finish(&id).unwrap_err();
    assert_eq!(error.code, ErrorCode::Timeout);
    assert_eq!(
        error.message,
        "The agent did not finish; check the server list."
    );
    assert_eq!(h.store.map.lock().unwrap().len(), 1);
    let file: Value = serde_json::from_str(&fs::read_to_string(&h.settings).unwrap()).unwrap();
    assert_eq!(file["keychainEntries"].as_array().unwrap().len(), 1);
}

struct Gate {
    runs: Calls,
    open: Mutex<std::sync::mpsc::Receiver<()>>,
}

impl Runner for Gate {
    fn run(&self, spec: &RunSpec) -> Result<Output, RunError> {
        self.runs.lock().unwrap().push(spec.args.join(" "));
        let _ = self
            .open
            .lock()
            .unwrap()
            .recv_timeout(std::time::Duration::from_secs(10));
        Ok(out(0, "ok\n"))
    }
}

#[test]
fn health_runs_are_coalesced_per_folder() {
    let h = harness(Opts::default());
    let program = h.work.join("check");
    fs::write(&program, "").unwrap();
    let mut file = record_file(&h.work, "demo");
    file["healthCommands"]["demo"]["program"] = json!(program.to_string_lossy());
    fs::write(&h.settings, file.to_string()).unwrap();
    let (release, open) = std::sync::mpsc::channel();
    let config = CoreConfig {
        runner: Arc::new(Gate {
            runs: Arc::clone(&h.runs),
            open: Mutex::new(open),
        }),
        ..rebuilt(&h, Arc::new(|| T0))
    };
    let h = H {
        core: ExtensionsCore::new(config),
        ..h
    };
    let folder = h.work.to_string_lossy().into_owned();
    let first = h.core.health_run(Some(&folder)).unwrap();
    let second = h.core.health_run(Some(&folder)).unwrap();
    assert_eq!(first, second);
    release.send(()).unwrap();
    h.finish(&first).unwrap();
    let third = h.core.health_run(Some(&folder)).unwrap();
    assert_ne!(third, first, "a finished run is not reused");
    release.send(()).unwrap();
    h.finish(&third).unwrap();
    assert_eq!(h.runs().len(), 2);
}

#[test]
fn a_secret_looking_command_asks_before_it_is_kept_in_clear() {
    let h = harness(Opts::default());
    let request = McpAddRequest {
        server: McpAddServer::Stdio {
            command: "https://u:fake-pass-77@h.invalid/run".into(),
            args: Vec::new(),
            env: Vec::new(),
        },
        ..stdio(&[], Vec::new())
    };
    assert!(!format!("{request:?}").contains("fake-pass-77"));
    let id = h.core.mcp_add(request).unwrap();
    h.finish(&id).unwrap();
    let asked = h.asked();
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert!(asked[0].starts_with("confirm StoreInClear"), "{asked:?}");
    assert!(asked[1].starts_with("saving AddProgramServer"), "{asked:?}");
    assert!(!asked[1].contains("fake-pass-77"), "{asked:?}");
}

#[test]
fn secret_looking_health_arguments_get_one_accurate_dialog() {
    let h = harness(Opts::default());
    fs::write(&h.settings, record_file(&h.work, "demo").to_string()).unwrap();
    let h = H {
        core: ExtensionsCore::new(rebuilt(&h, Arc::new(|| T0))),
        ..h
    };
    let args = vec!["--api-key".to_string(), "fake-value-77".to_string()];
    h.core.health_set_args("demo", args.clone()).unwrap();
    let asked = h.asked();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(asked[0].starts_with("confirm HealthCommand"), "{asked:?}");
    assert!(!asked[0].contains("fake-value-77"), "{asked:?}");
    assert_eq!(h.core.health_settings().commands["demo"].args, args);

    let shown = h.core.health_settings().redacted();
    assert!(!format!("{shown:?}").contains("fake-value-77"));
    assert_eq!(shown.commands["demo"].args.len(), 2);
    assert_eq!(shown.commands["demo"].program, "/no/such/health-program");

    let masked = shown.commands["demo"].args.clone();
    let error = h.core.health_set_args("demo", masked).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidInput);
    assert_eq!(h.core.health_settings().commands["demo"].args, args);
}

fn list_with_demo_and_other(_: &[String]) -> Output {
    out(
        0,
        "Checking MCP server health…\n\ndemo: node x.js - ✔ Connected\nother: node y.js - ✔ Connected\n",
    )
}

#[test]
fn list_rows_take_their_scope_from_peroun_s_record() {
    let h = recorded(list_with_demo_and_other);
    let id = h.core.mcp_list(Some(&folder_of(&h))).unwrap();
    let result = h.finish(&id).unwrap();
    let rows = result["servers"].as_array().unwrap();
    let row = |name: &str| rows.iter().find(|r| r["name"] == json!(name)).unwrap();
    assert_eq!(row("demo")["scope"], json!("local"));
    assert_eq!(row("demo")["inKeychain"], json!(true));
    assert_eq!(row("other")["scope"], Value::Null);
    assert_eq!(row("other")["inKeychain"], json!(false));
}

fn in_several_scopes(_: &[String]) -> Output {
    Output {
        stderr: "MCP server \"demo\" exists in multiple scopes:\n  - local\n  - user\n".into(),
        ..out(1, "")
    }
}

fn removed_from_local(_: &[String]) -> Output {
    out(
        0,
        "Removed MCP server demo from local config\nFile modified: /x\n",
    )
}

#[test]
fn a_remove_without_a_scope_lets_the_agent_choose() {
    let h = recorded(in_several_scopes);
    let id = h
        .core
        .mcp_remove("demo", None, Some(&folder_of(&h)), true)
        .unwrap();
    let error = h.finish(&id).unwrap_err();
    assert_eq!(
        error.message,
        "This server is set up in more than one scope. Open its details to choose which to remove."
    );
    assert_eq!(h.runs(), ["mcp remove demo"]);
    assert_eq!(entries(&h).len(), 1);
    assert!(h.store.map.lock().unwrap().contains_key(ENTRY));

    let h = recorded(removed_from_local);
    let id = h
        .core
        .mcp_remove("demo", None, Some(&folder_of(&h)), true)
        .unwrap();
    h.finish(&id).unwrap();
    assert!(entries(&h).is_empty());
    assert!(h.store.map.lock().unwrap().is_empty());

    let h = recorded(ok_reply);
    let id = h
        .core
        .mcp_remove("demo", None, Some(&folder_of(&h)), true)
        .unwrap();
    let message = h.finish(&id).unwrap()["message"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(message.contains("could not tell which scope"), "{message}");
    assert_eq!(entries(&h).len(), 1, "no scope named, nothing guessed");
    assert!(h.store.map.lock().unwrap().contains_key(ENTRY));
}

fn unknown_server(_: &[String]) -> Output {
    let text = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/cli/errors/unknown-server.txt"
    ))
    .unwrap();
    Output {
        stderr: text.replace("\"nope\"", "\"demo\""),
        ..out(1, "")
    }
}

#[test]
fn the_scope_less_unknown_server_answer_deletes_nothing() {
    for scope in [None, Some(Scope::Local)] {
        let h = recorded(unknown_server);
        let id = h
            .core
            .mcp_remove("demo", scope, Some(&folder_of(&h)), true)
            .unwrap();
        let error = h.finish(&id).unwrap_err();
        assert!(
            error.message.contains("No MCP server named"),
            "{}",
            error.message
        );
        assert!(!error.message.contains("deleted"), "{}", error.message);
        assert_eq!(entries(&h).len(), 1, "{scope:?}");
        assert!(h.store.map.lock().unwrap().contains_key(ENTRY), "{scope:?}");
    }
}

fn removed_without_a_scope(_: &[String]) -> Output {
    out(0, "Removed MCP server demo\n")
}

#[test]
fn a_scoped_remove_needs_the_scope_named_to_delete() {
    let h = recorded(removed_without_a_scope);
    let id = h
        .core
        .mcp_remove("demo", Scope::Local, Some(&folder_of(&h)), true)
        .unwrap();
    let message = h.finish(&id).unwrap()["message"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(message.contains("could not tell which scope"), "{message}");
    assert_eq!(entries(&h).len(), 1);
    assert!(h.store.map.lock().unwrap().contains_key(ENTRY));
}

fn removed_from_user(_: &[String]) -> Output {
    out(
        0,
        "Removed MCP server demo from user config\nFile modified: /x\n",
    )
}

fn removed_kind(h: &H, scope: Option<Scope>) -> Result<Value, JobError> {
    let id = h
        .core
        .mcp_remove("demo", scope, Some(&folder_of(h)), true)
        .unwrap();
    h.finish(&id).map(|result| result["keychain"].clone())
}

#[test]
fn remove_outcomes_carry_stable_codes() {
    let error = removed_kind(&recorded(in_several_scopes), None).unwrap_err();
    assert_eq!(error.code, ErrorCode::ManyScopes);
    assert_eq!(
        serde_json::to_value(&error).unwrap()["code"],
        json!("manyScopes")
    );

    let clean = removed_kind(&recorded(removed_from_local), None).unwrap();
    assert_eq!(clean, Value::Null);
    let unknown = removed_kind(&recorded(ok_reply), None).unwrap();
    assert_eq!(unknown, json!("left"));
    let no_record = harness(Opts {
        answer: removed_from_user,
        ..Opts::default()
    });
    assert_eq!(
        removed_kind(&no_record, Some(Scope::User)).unwrap(),
        json!("left")
    );

    let h = harness(Opts {
        store: Store {
            fail_delete: true,
            ..Store::default()
        },
        ..Opts::default()
    });
    fs::write(&h.settings, record_file(&h.work, "demo").to_string()).unwrap();
    let config = CoreConfig {
        runner: Arc::new(Agent {
            answer: removed_from_local,
            runs: Arc::clone(&h.runs),
        }),
        ..rebuilt(&h, Arc::new(|| T0))
    };
    let h = H {
        core: ExtensionsCore::new(config),
        ..h
    };
    assert_eq!(removed_kind(&h, None).unwrap(), json!("notDeleted"));
}

fn removed_two_lines(_: &[String]) -> Output {
    out(
        0,
        "Removed MCP server demo from local config\nFile modified: /home/someone/.agent.json\n",
    )
}

fn modified_only(_: &[String]) -> Output {
    out(0, "File modified: /home/someone/.agent.json\nDone\n")
}

fn removed_message(h: &H, scope: Option<Scope>) -> String {
    let id = h
        .core
        .mcp_remove("demo", scope, Some(&folder_of(h)), true)
        .unwrap();
    h.finish(&id).unwrap()["message"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn a_remove_message_never_names_the_modified_file() {
    for scope in [None, Some(Scope::Local)] {
        let message = removed_message(&recorded(removed_two_lines), scope);
        assert_eq!(message, "Removed MCP server demo from local config");
    }
    let message = removed_message(&recorded(modified_only), Some(Scope::Local));
    assert!(message.starts_with("Done"), "{message}");
    assert!(!message.contains("File modified"), "{message}");
    assert!(!message.contains(".agent.json"), "{message}");
}

#[test]
fn a_failed_settings_write_leaves_the_values_and_says_so() {
    let h = recorded(removed_from_local);
    let data = h.settings.parent().unwrap().to_path_buf();
    fs::remove_dir_all(&data).unwrap();
    fs::write(&data, "").unwrap();
    let id = h
        .core
        .mcp_remove("demo", None, Some(&folder_of(&h)), true)
        .unwrap();
    let result = h.finish(&id).unwrap();
    assert_eq!(result["keychain"], json!("left"));
    let message = result["message"].as_str().unwrap();
    assert!(
        message.contains("could not update its settings"),
        "{message}"
    );
    assert!(h.store.map.lock().unwrap().contains_key(ENTRY));
}
