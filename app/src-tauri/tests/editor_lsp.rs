use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use peroun_lib::ResolvedPaths;
use peroun_lib::editor::lsp::{
    HubConfig, HubEvent, IDLE_STOP, LspHub, MAX_FOLDERS, MAX_RESTARTS, MAX_SERVERS,
};
use peroun_lib::editor::lsp_types::{Position, TextChange};
use peroun_lib::viewer::access::{Origin, ViewerState};
use peroun_lsp::table::Row;
use serde_json::{Value, json};

const EXT: &str = "fakelang";
const TOO_MANY: &str = "Too many language servers are running";
const RUNNING: [&str; 3] = ["starting", "indexing", "ready"];

type Events = Arc<Mutex<Vec<(String, Value)>>>;

fn s(p: &Path) -> String {
    p.to_str().unwrap().to_string()
}

fn leak(text: &str) -> &'static str {
    Box::leak(text.to_string().into_boxed_str())
}

fn leak_all(items: &[&str]) -> &'static [&'static str] {
    let v: Vec<&'static str> = items.iter().map(|t| leak(t)).collect();
    Box::leak(v.into_boxed_slice())
}

fn no_settings() -> Value {
    json!({})
}

fn fake_lsp() -> PathBuf {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/editor/fake-lsp.mjs");
    fs::canonicalize(p).unwrap()
}

fn write_json(path: &Path, value: &Value) -> PathBuf {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
    path.to_path_buf()
}

fn write(path: &Path, text: &str) -> PathBuf {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    fs::canonicalize(path).unwrap()
}

fn dir(path: &Path) -> PathBuf {
    fs::create_dir_all(path).unwrap();
    fs::canonicalize(path).unwrap()
}

fn row(group: &str, ext: &str, programs: &[&str], scenario: &Path, markers: &[&str]) -> Row {
    let files: &'static [(&'static str, &'static str)] =
        Box::leak(vec![(leak(ext), leak(ext))].into_boxed_slice());
    Row {
        group: leak(group),
        name: leak(&format!("Fake {group}")),
        files,
        programs: leak_all(programs),
        args: leak_all(&[&s(&fake_lsp()), &s(scenario)]),
        root_markers: leak_all(markers),
        topmost_root: false,
        hint: "fake-install-command",
        settings: no_settings,
        init_options: no_settings,
    }
}

fn node_row(base: &Path, scenario: Value, markers: &[&str]) -> Vec<Row> {
    let path = write_json(&base.join("scenarios").join("fake.json"), &scenario);
    vec![row("fake", EXT, &["node"], &path, markers)]
}

fn hub_with(rows: Vec<Row>, settings: &Path) -> (Arc<LspHub>, Events) {
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    let events: Events = Arc::new(Mutex::new(Vec::new()));
    let sink_events = Arc::clone(&events);
    let sink = Box::new(move |event: HubEvent| {
        let item = match event {
            HubEvent::Diagnostics(d) => ("diagnostics".to_string(), serde_json::to_value(&d)),
            HubEvent::Status(st) => ("status".to_string(), serde_json::to_value(&st)),
        };
        sink_events.lock().unwrap().push((item.0, item.1.unwrap()));
    });
    let config = HubConfig {
        rows,
        path_var: std::env::var_os("PATH").unwrap_or_default(),
        env: std::env::vars().collect(),
        settings_file: settings.to_path_buf(),
    };
    (Arc::new(LspHub::new(config, sink)), events)
}

struct Lab {
    _tmp: tempfile::TempDir,
    base: PathBuf,
    settings: PathBuf,
    hub: Arc<LspHub>,
    events: Events,
    viewer: Arc<ViewerState>,
}

impl Lab {
    fn new(make_rows: impl FnOnce(&Path) -> Vec<Row>) -> Lab {
        let tmp = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        let rows = make_rows(&base);
        let settings = base.join("config").join("editor.json");
        let (hub, events) = hub_with(rows, &settings);
        Lab {
            _tmp: tmp,
            base,
            settings,
            hub,
            events,
            viewer: Arc::new(ViewerState::default()),
        }
    }

    fn with_scenario(scenario: Value) -> Lab {
        Lab::new(|base| node_row(base, scenario, &[]))
    }

    fn log(&self) -> PathBuf {
        self.base.join("server.log")
    }

    fn folder(&self, name: &str) -> PathBuf {
        dir(&self.base.join(name))
    }

    fn grant(&self, file: &Path, known: &[PathBuf]) -> String {
        let (id, _granted) = self
            .viewer
            .admit(&s(file), &ResolvedPaths::new(8), known)
            .expect("the viewer admits the file");
        id
    }

    fn open_id(&self, id: &str, known: &[PathBuf], text: &str) -> Value {
        let doc = self
            .hub
            .open(&self.viewer, known, id, 1, text)
            .expect("open answers");
        serde_json::to_value(&doc).unwrap()
    }

    fn open(&self, file: &Path, known: &[PathBuf]) -> Value {
        let id = self.grant(file, known);
        self.open_id(&id, known, "fake text\n")
    }

    fn turn_on(&self, folder: &Path) {
        self.hub
            .set_folder(&s(folder), true)
            .expect("the folder turns on");
    }

    /// Opens once for the consent answer, turns the folder on, then opens again.
    fn start(&self, file: &Path, folder: &Path, known: &[PathBuf]) -> Value {
        let first = self.open(file, known);
        assert_eq!(state(&first), "consent", "{first}");
        self.turn_on(folder);
        let doc = self.open(file, known);
        assert!(RUNNING.contains(&state(&doc).as_str()), "{doc}");
        doc
    }

    fn statuses(&self) -> Vec<Value> {
        self.of_kind("status")
    }

    fn diagnostics(&self) -> Vec<Value> {
        self.of_kind("diagnostics")
    }

    fn of_kind(&self, kind: &str) -> Vec<Value> {
        let events = self.events.lock().unwrap();
        events
            .iter()
            .filter(|(k, _)| k == kind)
            .map(|(_, v)| v.clone())
            .collect()
    }

    fn wait(&self, what: &str, done: impl FnMut() -> bool) {
        wait_for(&self.hub, what, Duration::from_secs(15), done);
    }
}

fn wait_for(hub: &LspHub, what: &str, limit: Duration, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + limit;
    loop {
        if done() {
            return;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        hub.tick(Instant::now());
        thread::sleep(Duration::from_millis(25));
    }
}

fn state(doc: &Value) -> String {
    doc["status"]["state"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

fn doc_id(doc: &Value) -> String {
    doc["docId"].as_str().expect("a docId").to_string()
}

fn same_path(shown: &str, path: &Path) -> bool {
    match (fs::canonicalize(shown), fs::canonicalize(path)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn received(log: &Path) -> Vec<Value> {
    let Ok(text) = fs::read_to_string(log) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|entry| entry.get("received").cloned())
        .collect()
}

fn with_method(log: &Path, method: &str) -> Vec<Value> {
    received(log)
        .into_iter()
        .filter(|m| m["method"] == method)
        .collect()
}

fn count(log: &Path, method: &str) -> usize {
    with_method(log, method).len()
}

fn at(line: u32, character: u32) -> Position {
    serde_json::from_value(json!({ "line": line, "character": character })).unwrap()
}

fn change(range: Option<Value>, text: &str) -> TextChange {
    serde_json::from_value(json!({ "range": range, "text": text })).unwrap()
}

fn range(a: (u32, u32), b: (u32, u32)) -> Value {
    json!({
        "start": { "line": a.0, "character": a.1 },
        "end": { "line": b.0, "character": b.1 },
    })
}

fn file_uri(path: &Path) -> String {
    url::Url::from_file_path(path).unwrap().to_string()
}

fn sorted_keys(v: &Value) -> Vec<String> {
    let mut keys: Vec<String> = v.as_object().expect("an object").keys().cloned().collect();
    keys.sort();
    keys
}

fn assert_keys(v: &Value, expected: &[&str]) {
    let mut want: Vec<String> = expected.iter().map(|k| k.to_string()).collect();
    want.sort();
    assert_eq!(sorted_keys(v), want, "{v}");
}

#[test]
fn no_server_starts_without_consent() {
    let lab = Lab::new(|base| node_row(base, json!({ "log": s(&base.join("server.log")) }), &[]));
    let folder = lab.folder("alpha");
    let file = write(&folder.join("beta.fakelang"), "fake text\n");
    let known = [folder.clone()];

    let doc = lab.open(&file, &known);
    assert_eq!(state(&doc), "consent", "{doc}");
    assert!(
        same_path(doc["status"]["folder"].as_str().unwrap(), &folder),
        "{doc}"
    );
    thread::sleep(Duration::from_millis(500));
    assert!(!lab.log().exists(), "a server started before consent");
    assert!(lab.hub.folders().is_empty());

    lab.turn_on(&folder);
    let doc = lab.open(&file, &known);
    assert!(RUNNING.contains(&state(&doc).as_str()), "{doc}");
    lab.wait("initialize", || count(&lab.log(), "initialize") == 1);
}

#[test]
fn consent_is_kept_per_folder() {
    let lab = Lab::with_scenario(json!({}));
    let first = lab.folder("first");
    let file = write(&first.join("a.fakelang"), "fake\n");
    lab.start(&file, &first, std::slice::from_ref(&first));

    let saved: Value = serde_json::from_slice(&fs::read(&lab.settings).unwrap()).unwrap();
    let listed = saved["lspFolders"].as_array().expect("lspFolders");
    assert!(
        listed
            .iter()
            .any(|f| same_path(f.as_str().unwrap(), &first)),
        "{saved}"
    );
    assert!(saved["lspPrograms"].is_object(), "{saved}");

    let rows = node_row(&lab.base, json!({}), &[]);
    let (again, _events) = hub_with(rows, &lab.settings);
    assert!(again.folders().iter().any(|f| same_path(f, &first)));

    let broken = lab.base.join("config").join("broken.json");
    fs::write(&broken, "{ fake not json").unwrap();
    let (hub, _events) = hub_with(node_row(&lab.base, json!({}), &[]), &broken);
    assert!(hub.folders().is_empty());
    let id = lab.grant(&file, std::slice::from_ref(&first));
    hub.open(&lab.viewer, std::slice::from_ref(&first), &id, 1, "fake\n")
        .unwrap();
    hub.set_folder(&s(&first), true).unwrap();
    let saved: Value = serde_json::from_slice(&fs::read(&broken).unwrap()).unwrap();
    assert_eq!(
        saved["lspFolders"].as_array().map(Vec::len),
        Some(1),
        "{saved}"
    );

    let extra = lab.base.join("config").join("extra.json");
    write_json(
        &extra,
        &json!({ "lspFolders": [], "lspPrograms": {}, "fakeUnknown": { "keep": [1, 2] } }),
    );
    let (hub, _events) = hub_with(node_row(&lab.base, json!({}), &[]), &extra);
    let id = lab.grant(&file, std::slice::from_ref(&first));
    hub.open(&lab.viewer, std::slice::from_ref(&first), &id, 1, "fake\n")
        .unwrap();
    hub.set_folder(&s(&first), true).unwrap();
    let saved: Value = serde_json::from_slice(&fs::read(&extra).unwrap()).unwrap();
    assert_eq!(saved["fakeUnknown"], json!({ "keep": [1, 2] }), "{saved}");
    assert_eq!(
        saved["lspFolders"].as_array().map(Vec::len),
        Some(1),
        "{saved}"
    );

    assert_eq!(MAX_FOLDERS, 1_000);
    let many = lab.base.join("config").join("many.json");
    let (hub, _events) = hub_with(node_row(&lab.base, json!({}), &[]), &many);
    let folders: Vec<PathBuf> = (0..=MAX_FOLDERS)
        .map(|n| lab.folder(&format!("many/f{n}")))
        .collect();
    for folder in &folders {
        let file = write(&folder.join("a.fakelang"), "fake\n");
        let known = std::slice::from_ref(folder);
        let id = lab.grant(&file, known);
        let doc = hub.open(&lab.viewer, known, &id, 1, "fake\n").unwrap();
        assert_eq!(
            serde_json::to_value(&doc).unwrap()["status"]["state"],
            "consent"
        );
        hub.set_folder(&s(folder), true).unwrap();
    }
    let kept = hub.folders();
    assert_eq!(kept.len(), MAX_FOLDERS);
    assert!(
        !kept.iter().any(|f| same_path(f, &folders[0])),
        "the oldest is dropped"
    );
    assert!(kept.iter().any(|f| same_path(f, &folders[1])));
    assert!(kept.iter().any(|f| same_path(f, &folders[MAX_FOLDERS])));
}

#[test]
fn only_known_folder_files_start_servers() {
    let lab = Lab::new(|base| node_row(base, json!({ "log": s(&base.join("server.log")) }), &[]));
    let known_dir = lab.folder("known");
    let outside = lab.folder("outside");
    let known = [known_dir.clone()];
    let linked = write(&known_dir.join("linked.fakelang"), "fake\n");
    let readme = write(&known_dir.join("docs").join("readme.md"), "# Fake\n");
    write(&known_dir.join("docs").join("rel.fakelang"), "fake\n");
    let served = write(&known_dir.join("served.fakelang"), "fake\n");
    let picked = write(&outside.join("picked.fakelang"), "fake\n");
    let chat_out = write(&outside.join("chat.fakelang"), "fake\n");

    let links = ResolvedPaths::new(8);
    links.remember(s(&linked), known_dir.clone());
    links.remember(s(&chat_out), outside.clone());
    let (link_id, _g) = lab.viewer.admit(&s(&linked), &links, &[]).unwrap();
    assert_eq!(lab.viewer.origin(&link_id), Some(Origin::Link));
    let doc = lab.open_id(&link_id, &known, "fake\n");
    assert_eq!(state(&doc), "consent", "{doc}");
    lab.turn_on(&known_dir);

    let (picked_id, _g) = lab.viewer.admit_picked(&picked).unwrap();
    let doc = lab.open_id(&picked_id, &known, "fake\n");
    assert_eq!(state(&doc), "none", "picked outside: {doc}");

    let (chat_id, _g) = lab.viewer.admit(&s(&chat_out), &links, &[]).unwrap();
    let doc = lab.open_id(&chat_id, &known, "fake\n");
    assert_eq!(state(&doc), "none", "chat link outside: {doc}");

    assert!(lab.viewer.grant_read(&served));
    let (served_id, _g) = lab
        .viewer
        .admit(&s(&served), &ResolvedPaths::new(8), &[])
        .unwrap();
    assert_eq!(lab.viewer.origin(&served_id), Some(Origin::Server));
    let doc = lab.open_id(&served_id, &known, "fake\n");
    assert_eq!(state(&doc), "none", "a server-named file: {doc}");
    thread::sleep(Duration::from_millis(300));
    assert!(!lab.log().exists(), "nothing started yet");

    let doc = lab.open_id(&link_id, &known, "fake\n");
    assert!(
        RUNNING.contains(&state(&doc).as_str()),
        "chat link inside: {doc}"
    );
    let readme_id = lab.grant(&readme, &known);
    let (rel_id, _g) = lab
        .viewer
        .admit_relative(&readme_id, "rel.fakelang")
        .unwrap();
    assert_eq!(lab.viewer.origin(&rel_id), Some(Origin::Relative));
    let doc = lab.open_id(&rel_id, &known, "fake\n");
    assert!(
        RUNNING.contains(&state(&doc).as_str()),
        "relative open inside: {doc}"
    );
    lab.wait("both documents", || {
        count(&lab.log(), "textDocument/didOpen") == 2
    });
}

#[test]
fn nested_known_folders_use_the_innermost() {
    let lab = Lab::with_scenario(json!({}));
    let outer = lab.folder("outer");
    let inner = dir(&outer.join("repo"));
    let stranger = lab.folder("stranger");
    let file = write(&inner.join("src").join("x.fakelang"), "fake\n");
    let known = [outer.clone(), inner.clone()];

    let doc = lab.open(&file, &known);
    assert_eq!(state(&doc), "consent", "{doc}");
    assert!(
        same_path(doc["status"]["folder"].as_str().unwrap(), &inner),
        "{doc}"
    );

    assert!(lab.hub.set_folder(&s(&stranger), true).is_err());
    assert!(
        lab.hub
            .set_folder(&s(&lab.base.join("fake-missing")), true)
            .is_err()
    );
    assert!(lab.hub.folders().is_empty());

    lab.turn_on(&inner);
    assert!(lab.hub.folders().iter().any(|f| same_path(f, &inner)));
    let doc = lab.open(&file, &known);
    assert!(RUNNING.contains(&state(&doc).as_str()), "{doc}");
    assert!(
        same_path(doc["status"]["folder"].as_str().unwrap(), &inner),
        "{doc}"
    );
}

#[test]
fn missing_programs_say_not_found() {
    let missing = ["peroun-fake-missing-one", "peroun-fake-missing-two"];
    let lab = Lab::new(|base| {
        let scenario = write_json(&base.join("scenarios").join("fake.json"), &json!({}));
        vec![row("fake", EXT, &missing, &scenario, &[])]
    });
    let folder = lab.folder("alpha");
    let file = write(&folder.join("beta.fakelang"), "fake\n");
    let known = [folder.clone()];

    lab.open(&file, &known);
    lab.turn_on(&folder);
    let doc = lab.open(&file, &known);
    assert_eq!(state(&doc), "notFound", "{doc}");
    let shown = doc["status"].to_string();
    for program in missing {
        assert!(shown.contains(program), "the status names {program}: {doc}");
    }

    let languages = serde_json::to_value(lab.hub.languages()).unwrap();
    let info = languages
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["group"] == "fake")
        .expect("the row's language")
        .clone();
    assert_eq!(info["programs"], json!(missing), "{info}");
    assert_eq!(info["found"], Value::Null, "{info}");
    assert_eq!(info["chosen"], Value::Null, "{info}");
    assert_eq!(info["hint"], "fake-install-command", "{info}");
    assert_eq!(info["name"], "Fake fake", "{info}");
}

#[cfg(unix)]
#[test]
fn uris_use_canonical_paths() {
    let lab = Lab::new(|base| node_row(base, json!({ "log": s(&base.join("server.log")) }), &[]));
    let spelt = tempfile::Builder::new()
        .prefix("peroun-fake-")
        .tempdir_in("/tmp")
        .unwrap();
    let real = spelt.path().join("alpha");
    fs::create_dir_all(&real).unwrap();
    fs::write(real.join("beta.fakelang"), "fake\n").unwrap();
    let link = spelt.path().join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let canonical_root = fs::canonicalize(&real).unwrap();
    let canonical_file = canonical_root.join("beta.fakelang");
    if cfg!(target_os = "macos") {
        assert!(
            canonical_root.starts_with("/private/tmp"),
            "{canonical_root:?}"
        );
    }
    let through_link = link.join("beta.fakelang");
    let known = [link.clone()];

    let links = ResolvedPaths::new(8);
    links.remember(s(&through_link), canonical_root.clone());
    let (id, _g) = lab.viewer.admit(&s(&through_link), &links, &[]).unwrap();
    let doc = lab.open_id(&id, &known, "fake\n");
    assert_eq!(state(&doc), "consent", "{doc}");
    lab.hub.set_folder(&s(&link), true).unwrap();
    let doc = lab.open_id(&id, &known, "fake\n");
    assert!(RUNNING.contains(&state(&doc).as_str()), "{doc}");
    lab.wait("didOpen", || count(&lab.log(), "textDocument/didOpen") == 1);

    let root_uri = file_uri(&canonical_root);
    let init = with_method(&lab.log(), "initialize").remove(0);
    assert_eq!(init["params"]["rootUri"], root_uri.as_str(), "{init}");
    assert_eq!(
        init["params"]["workspaceFolders"][0]["uri"],
        root_uri.as_str(),
        "{init}"
    );
    let opened = with_method(&lab.log(), "textDocument/didOpen").remove(0);
    assert_eq!(
        opened["params"]["textDocument"]["uri"],
        file_uri(&canonical_file).as_str(),
        "{opened}"
    );
    let text = fs::read_to_string(lab.log()).unwrap();
    assert!(
        !text.contains(&file_uri(&link)),
        "a URI spelt through the link"
    );
}

#[test]
fn one_server_per_group_and_root() {
    let lab = Lab::new(|base| {
        node_row(
            base,
            json!({ "log": s(&base.join("server.log")) }),
            &["fake.root"],
        )
    });
    let folder = lab.folder("known");
    let known = [folder.clone()];
    let a = dir(&folder.join("a"));
    write(&a.join("fake.root"), "");
    let one = write(&a.join("one.fakelang"), "fake\n");
    let two = write(&a.join("sub").join("two.fakelang"), "fake\n");
    let b = dir(&folder.join("b"));
    write(&b.join("fake.root"), "");
    let three = write(&b.join("three.fakelang"), "fake\n");

    let doc = lab.start(&one, &folder, &known);
    assert!(
        same_path(doc["status"]["root"].as_str().unwrap(), &a),
        "{doc}"
    );
    let doc = lab.open(&two, &known);
    assert!(
        same_path(doc["status"]["root"].as_str().unwrap(), &a),
        "{doc}"
    );
    lab.wait("two opens", || {
        count(&lab.log(), "textDocument/didOpen") == 2
    });
    assert_eq!(count(&lab.log(), "initialize"), 1);

    let doc = lab.open(&three, &known);
    assert!(
        same_path(doc["status"]["root"].as_str().unwrap(), &b),
        "{doc}"
    );
    lab.wait("a second server", || count(&lab.log(), "initialize") == 2);
    lab.wait("three opens", || {
        count(&lab.log(), "textDocument/didOpen") == 3
    });
}

/// Roots `r0`, `r1`, ... inside one known folder, each with its own server log (the fake server
/// runs in its root, so a relative log lands there).
fn roots(folder: &Path, n: usize) -> Vec<(PathBuf, PathBuf)> {
    (0..n)
        .map(|i| {
            let root = dir(&folder.join(format!("r{i}")));
            write(&root.join("fake.root"), "");
            let file = write(&root.join("f.fakelang"), "fake\n");
            (root, file)
        })
        .collect()
}

fn root_log(root: &Path) -> PathBuf {
    root.join("fake-lsp.log")
}

#[test]
fn servers_are_capped_at_eight() {
    assert_eq!(MAX_SERVERS, 8);
    let lab = Lab::new(|base| node_row(base, json!({ "log": "fake-lsp.log" }), &["fake.root"]));
    let folder = lab.folder("known");
    let known = [folder.clone()];
    let all = roots(&folder, 10);

    let first = lab.open(&all[0].1, &known);
    assert_eq!(state(&first), "consent", "{first}");
    lab.turn_on(&folder);
    let mut docs = Vec::new();
    for (root, file) in &all[..8] {
        let doc = lab.open(file, &known);
        assert!(RUNNING.contains(&state(&doc).as_str()), "{doc}");
        docs.push(doc_id(&doc));
        lab.wait("initialized", || count(&root_log(root), "initialized") == 1);
    }

    lab.hub.close(&docs[0]);
    thread::sleep(Duration::from_millis(50));
    lab.hub.close(&docs[1]);
    thread::sleep(Duration::from_millis(50));

    let doc = lab.open(&all[8].1, &known);
    assert!(
        RUNNING.contains(&state(&doc).as_str()),
        "the ninth starts: {doc}"
    );
    lab.wait("r0 stops", || count(&root_log(&all[0].0), "shutdown") == 1);
    lab.wait("r8 starts", || {
        count(&root_log(&all[8].0), "initialized") == 1
    });
    assert_eq!(
        count(&root_log(&all[1].0), "shutdown"),
        0,
        "r1 was used later"
    );

    let doc = lab.open(&all[1].1, &known);
    assert!(RUNNING.contains(&state(&doc).as_str()), "{doc}");
    lab.wait("r1 reopened", || {
        count(&root_log(&all[1].0), "textDocument/didOpen") == 2
    });
    assert_eq!(
        count(&root_log(&all[1].0), "initialize"),
        1,
        "r1's server was kept"
    );

    let doc = lab.open(&all[9].1, &known);
    assert_eq!(state(&doc), "stopped", "{doc}");
    let message = doc["status"]["message"].as_str().unwrap_or_default();
    assert!(message.contains(TOO_MANY), "{doc}");
    thread::sleep(Duration::from_millis(300));
    assert!(!root_log(&all[9].0).exists(), "no tenth server");
}

#[test]
fn idle_servers_stop() {
    let lab = Lab::new(|base| node_row(base, json!({ "log": s(&base.join("server.log")) }), &[]));
    let folder = lab.folder("alpha");
    let file = write(&folder.join("beta.fakelang"), "fake\n");
    let doc = lab.start(&file, &folder, std::slice::from_ref(&folder));
    lab.wait("initialized", || count(&lab.log(), "initialized") == 1);
    lab.hub.close(&doc_id(&doc));
    lab.wait("didClose", || {
        count(&lab.log(), "textDocument/didClose") == 1
    });

    lab.hub.tick(Instant::now() + Duration::from_secs(60));
    thread::sleep(Duration::from_millis(400));
    assert_eq!(
        count(&lab.log(), "shutdown"),
        0,
        "stopped before five minutes"
    );

    assert_eq!(IDLE_STOP, Duration::from_secs(300));
    lab.hub
        .tick(Instant::now() + IDLE_STOP + Duration::from_secs(1));
    lab.wait("shutdown and exit", || {
        count(&lab.log(), "shutdown") == 1 && count(&lab.log(), "exit") == 1
    });
}

#[test]
fn restarts_are_limited() {
    assert_eq!(MAX_RESTARTS, 3);
    let lab = Lab::new(|base| {
        let log = s(&base.join("server.log"));
        node_row(
            base,
            json!({ "log": log, "exitOn": "textDocument/didOpen" }),
            &[],
        )
    });
    let folder = lab.folder("alpha");
    let file = write(&folder.join("beta.fakelang"), "fake\n");
    let doc = lab.start(&file, &folder, std::slice::from_ref(&folder));

    lab.wait("three restarts", || {
        count(&lab.log(), "initialize") == 1 + MAX_RESTARTS
    });
    lab.wait("reopened each time", || {
        count(&lab.log(), "textDocument/didOpen") == 1 + MAX_RESTARTS
    });
    let settle = Instant::now() + Duration::from_secs(2);
    while Instant::now() < settle {
        lab.hub.tick(Instant::now());
        thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(
        count(&lab.log(), "initialize"),
        1 + MAX_RESTARTS,
        "no fourth restart"
    );
    let last = lab.statuses().pop().expect("status events");
    assert_eq!(last["state"], "stopped", "{last}");

    let again = lab.hub.restart(&doc_id(&doc)).expect("restart answers");
    let again = serde_json::to_value(&again).unwrap();
    assert!(RUNNING.contains(&state(&again).as_str()), "{again}");
    // The manual restart clears the budget, so automatic restarts may follow it at once.
    lab.wait("a manual restart", || {
        count(&lab.log(), "initialize") >= 2 + MAX_RESTARTS
    });
}

#[test]
fn doc_ids_are_opaque_and_closed() {
    let lab = Lab::new(|base| {
        let log = s(&base.join("server.log"));
        let hover = json!({ "contents": { "kind": "markdown", "value": "fake hover text" } });
        node_row(
            base,
            json!({ "log": log, "replies": { "textDocument/hover": hover } }),
            &[],
        )
    });
    let folder = lab.folder("alpha");
    let file = write(&folder.join("beta.fakelang"), "fake\n");
    let other = write(&folder.join("gamma.fakelang"), "fake\n");
    let known = [folder.clone()];
    lab.open(&file, &known);
    lab.turn_on(&folder);

    let id = lab.grant(&file, &known);
    let first = doc_id(&lab.open_id(&id, &known, "fake\n"));
    let second = doc_id(&lab.open_id(&id, &known, "fake\n"));
    let third = doc_id(&lab.open(&other, &known));
    for d in [&first, &second, &third] {
        assert_eq!(d.len(), 32, "{d}");
        assert!(
            d.chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
            "{d}"
        );
    }
    assert_ne!(first, second);
    assert_ne!(second, third);
    lab.wait("the first closed", || {
        count(&lab.log(), "textDocument/didClose") == 1
    });

    let hover = lab
        .hub
        .hover(&second, at(0, 1))
        .expect("the open document answers");
    let hover = serde_json::to_value(&hover).unwrap();
    assert!(
        hover["markdown"]
            .as_str()
            .unwrap()
            .contains("fake hover text"),
        "{hover}"
    );
    assert!(lab.hub.hover(&first, at(0, 1)).is_none());
    assert!(
        lab.hub
            .definition(&lab.viewer, &known, &first, at(0, 1))
            .is_empty()
    );
    let list = serde_json::to_value(lab.hub.complete(&first, at(0, 1), None)).unwrap();
    assert_eq!(list["items"], json!([]), "{list}");
    assert!(lab.hub.resolve(&first, 0).is_none());

    lab.hub.close(&second);
    assert!(lab.hub.hover(&second, at(0, 1)).is_none());
    assert!(
        lab.hub
            .hover("0123456789abcdef0123456789abcdef", at(0, 1))
            .is_none()
    );
}

fn did_change(log: &Path, version: i64) -> Vec<Value> {
    with_method(log, "textDocument/didChange")
        .into_iter()
        .filter(|m| m["params"]["textDocument"]["version"] == version)
        .collect()
}

#[test]
fn changes_reach_the_server_and_resync() {
    let lab = Lab::new(|base| node_row(base, json!({ "log": s(&base.join("server.log")) }), &[]));
    let folder = lab.folder("alpha");
    let file = write(&folder.join("beta.fakelang"), "alpha\nbeta\n");
    let doc = lab.start(&file, &folder, std::slice::from_ref(&folder));
    let doc = doc_id(&doc);
    let answer = |v: i32, changes: &[TextChange]| {
        serde_json::to_value(lab.hub.change(&doc, v, changes)).unwrap()
    };

    let a = answer(2, &[change(Some(range((0, 0), (0, 5))), "gamma")]);
    assert_eq!(a, json!({ "resync": false }));
    lab.wait("version 2", || did_change(&lab.log(), 2).len() == 1);
    let sent = &did_change(&lab.log(), 2)[0]["params"]["contentChanges"];
    assert_eq!(sent[0]["range"], range((0, 0), (0, 5)), "{sent}");
    assert_eq!(sent[0]["text"], "gamma", "{sent}");

    let a = answer(3, &[change(Some(range((99, 0), (99, 1))), "fake")]);
    assert_eq!(a, json!({ "resync": true }));

    let a = answer(4, &[change(None, "fake whole text\n")]);
    assert_eq!(a, json!({ "resync": false }));
    lab.wait("version 4", || did_change(&lab.log(), 4).len() == 1);
    let sent = &did_change(&lab.log(), 4)[0]["params"]["contentChanges"];
    assert_eq!(sent.as_array().map(Vec::len), Some(1), "{sent}");
    assert_eq!(sent[0]["text"], "fake whole text\n", "{sent}");
    assert!(sent[0].get("range").is_none_or(Value::is_null), "{sent}");

    answer(2, &[change(None, "fake stale text\n")]);
    thread::sleep(Duration::from_millis(400));
    let text = fs::read_to_string(lab.log()).unwrap();
    assert!(
        !text.contains("fake stale text"),
        "an old version reached the server"
    );
    assert!(
        did_change(&lab.log(), 3).is_empty(),
        "a resync sends nothing"
    );
}

fn publish(uri: &str, version: Option<i32>, message: &str) -> Value {
    json!({
        "method": "textDocument/publishDiagnostics",
        "params": {
            "uri": uri,
            "version": version,
            "diagnostics": [{
                "range": range((0, 0), (0, 4)),
                "severity": 1,
                "message": message,
            }],
        },
    })
}

#[test]
fn diagnostics_events_name_the_doc() {
    let lab = Lab::with_scenario(json!({
        "onOpen": [
            publish("$uri", Some(1), "fake error"),
            publish("file:///fake-nowhere/none.fakelang", Some(1), "fake elsewhere"),
        ],
    }));
    let folder = lab.folder("alpha");
    let file = write(&folder.join("beta.fakelang"), "fake\n");
    let doc = doc_id(&lab.start(&file, &folder, std::slice::from_ref(&folder)));

    lab.wait("diagnostics", || !lab.diagnostics().is_empty());
    thread::sleep(Duration::from_millis(600));
    let events = lab.diagnostics();
    assert_eq!(events.len(), 1, "{events:?}");
    let event = &events[0];
    assert_eq!(event["docId"], doc.as_str(), "{event}");
    assert_eq!(event["version"], 1, "{event}");
    assert_eq!(event["items"].as_array().map(Vec::len), Some(1), "{event}");
    assert_eq!(event["items"][0]["message"], "fake error", "{event}");
    assert_eq!(event["items"][0]["severity"], "error", "{event}");
}

#[test]
fn diagnostics_are_coalesced() {
    let sets: Vec<Value> = (0..50)
        .map(|n| publish("$uri", None, &format!("fake set {n}")))
        .collect();
    let lab = Lab::with_scenario(json!({ "onOpen": sets }));
    let folder = lab.folder("alpha");
    let file = write(&folder.join("beta.fakelang"), "fake\n");
    let doc = doc_id(&lab.start(&file, &folder, std::slice::from_ref(&folder)));

    lab.wait("diagnostics", || !lab.diagnostics().is_empty());
    thread::sleep(Duration::from_millis(1_000));
    let events = lab.diagnostics();
    assert!(
        !events.is_empty() && events.len() <= 2,
        "{} events",
        events.len()
    );
    let last = events.last().unwrap();
    assert_eq!(last["docId"], doc.as_str(), "{last}");
    assert_eq!(last["items"][0]["message"], "fake set 49", "{last}");
}

const PNG: &[u8] =
    b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\xc4\x89";

#[test]
fn definition_targets_are_checked_and_granted() {
    let mut paths = (PathBuf::new(), PathBuf::new(), PathBuf::new());
    let lab = Lab::new(|base| {
        let known = dir(&base.join("known"));
        let outside = dir(&base.join("outside"));
        let inside = write(&known.join("inside.ts"), "export const fakeInside = 1;\n");
        let out = write(
            &outside.join("outside.ts"),
            "export const fakeOutside = 2;\n",
        );
        let png = known.join("pic.png");
        fs::write(&png, PNG).unwrap();
        let missing = known.join("missing.ts");
        let target = |uri: String| json!({ "uri": uri, "range": range((1, 2), (1, 6)) });
        let targets = json!([
            target(file_uri(&inside)),
            target(file_uri(&out)),
            target(file_uri(&png)),
            target(file_uri(&missing)),
            target("https://example.invalid/fake.ts".to_string()),
        ]);
        paths = (known, inside, out);
        node_row(
            base,
            json!({ "replies": { "textDocument/definition": targets } }),
            &[],
        )
    });
    let (known_dir, inside, outside) = paths;
    let known = [known_dir.clone()];
    let file = write(&known_dir.join("main.fakelang"), "fake\n");
    let doc = doc_id(&lab.start(&file, &known_dir, &known));
    assert!(
        lab.viewer
            .admit(&s(&outside), &ResolvedPaths::new(8), &known)
            .is_err()
    );

    let targets =
        serde_json::to_value(lab.hub.definition(&lab.viewer, &known, &doc, at(0, 1))).unwrap();
    let targets = targets.as_array().unwrap().clone();
    assert_eq!(targets.len(), 2, "{targets:?}");
    let kept = targets
        .iter()
        .find(|t| t["known"] == true)
        .expect("the known target");
    assert!(same_path(kept["path"].as_str().unwrap(), &inside), "{kept}");
    assert_eq!(kept["range"], range((1, 2), (1, 6)), "{kept}");
    let granted = targets
        .iter()
        .find(|t| t["known"] == false)
        .expect("the outside target");
    let granted_path = granted["path"].as_str().unwrap();
    assert!(same_path(granted_path, &outside), "{granted}");

    let (id, _g) = lab
        .viewer
        .admit(granted_path, &ResolvedPaths::new(8), &known)
        .expect("a named file is granted for reading");
    assert_eq!(lab.viewer.origin(&id), Some(Origin::Server));
}

fn completion_lab() -> Lab {
    let items = json!([
        { "label": "fakeOne", "kind": 3, "documentation": "fake doc one" },
        {
            "label": "fakeTwo",
            "kind": 6,
            "documentation": { "kind": "markdown", "value": "fake doc two" },
            "data": { "fake": 2 },
        },
        { "label": "fakeThree", "kind": 14, "documentation": "fake doc three" },
    ]);
    Lab::new(|base| {
        let log = s(&base.join("server.log"));
        let replies = json!({
            "textDocument/completion": { "isIncomplete": false, "items": items },
            "completionItem/resolve": { "label": "fakeTwo", "documentation": "fake resolved two" },
        });
        node_row(base, json!({ "log": log, "replies": replies }), &[])
    })
}

fn completion_doc(lab: &Lab) -> String {
    let folder = lab.folder("alpha");
    let file = write(&folder.join("beta.fakelang"), "fake\n");
    let doc = doc_id(&lab.start(&file, &folder, std::slice::from_ref(&folder)));
    lab.wait("initialized", || count(&lab.log(), "initialized") == 1);
    doc
}

#[test]
fn completion_items_are_numbered_and_resolved() {
    let lab = completion_lab();
    let doc = completion_doc(&lab);
    let list = serde_json::to_value(lab.hub.complete(&doc, at(0, 4), Some("."))).unwrap();
    let items = list["items"].as_array().expect("items").clone();
    let labels: Vec<&str> = items.iter().map(|i| i["label"].as_str().unwrap()).collect();
    assert_eq!(labels, ["fakeOne", "fakeTwo", "fakeThree"], "{list}");
    let indexes: Vec<u64> = items.iter().map(|i| i["index"].as_u64().unwrap()).collect();
    assert_eq!(indexes, [0, 1, 2], "{list}");

    let item = lab.hub.resolve(&doc, 1).expect("the second item resolves");
    let item = serde_json::to_value(&item).unwrap();
    assert_eq!(item["documentation"], "fake resolved two", "{item}");
    lab.wait("resolve", || {
        count(&lab.log(), "completionItem/resolve") == 1
    });
    let sent = with_method(&lab.log(), "completionItem/resolve").remove(0);
    assert_eq!(sent["params"]["label"], "fakeTwo", "{sent}");
    assert_eq!(sent["params"]["data"], json!({ "fake": 2 }), "{sent}");
}

#[test]
fn completion_lists_carry_no_documentation() {
    let lab = completion_lab();
    let doc = completion_doc(&lab);
    let list = serde_json::to_value(lab.hub.complete(&doc, at(0, 4), None)).unwrap();
    let items = list["items"].as_array().expect("items");
    assert_eq!(items.len(), 3, "{list}");
    for item in items {
        assert_eq!(item["documentation"], Value::Null, "{item}");
    }
    let resolved = serde_json::to_value(lab.hub.resolve(&doc, 0).expect("resolves")).unwrap();
    assert!(resolved["documentation"].is_string(), "{resolved}");
}

/// Processes whose command line names `needle`; a reaped or zombie process shows no arguments.
#[cfg(unix)]
fn processes_naming(needle: &str) -> usize {
    let out = std::process::Command::new("ps")
        .args(["-A", "-ww", "-o", "args="])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| l.contains(needle))
        .count()
}

#[test]
fn shutdown_all_takes_at_most_3_s_with_eight_stuck_servers() {
    let mut scenario = PathBuf::new();
    let lab = Lab::new(|base| {
        let rows = node_row(
            base,
            json!({ "ignoreShutdown": true, "log": "fake-lsp.log" }),
            &["fake.root"],
        );
        scenario = base.join("scenarios").join("fake.json");
        rows
    });
    assert!(scenario.exists());
    let folder = lab.folder("known");
    let known = [folder.clone()];
    let all = roots(&folder, 8);
    lab.open(&all[0].1, &known);
    lab.turn_on(&folder);
    for (root, file) in &all {
        let doc = lab.open(file, &known);
        assert!(RUNNING.contains(&state(&doc).as_str()), "{doc}");
        lab.wait("initialized", || count(&root_log(root), "initialized") == 1);
    }
    #[cfg(unix)]
    assert_eq!(processes_naming(&s(&scenario)), 8, "eight fake servers run");

    let started = Instant::now();
    lab.hub.shutdown_all();
    let took = started.elapsed();
    assert!(
        took < Duration::from_millis(3_500),
        "shutdown_all took {took:?}"
    );
    for (root, _file) in &all {
        assert_eq!(count(&root_log(root), "shutdown"), 1, "{root:?}");
    }
    #[cfg(unix)]
    wait_for(
        &lab.hub,
        "the processes to end",
        Duration::from_millis(500),
        || processes_naming(&s(&scenario)) == 0,
    );
}

/// Runs `call` on another thread and panics unless it answers within one second.
fn within_a_second<T: Send + 'static>(what: &str, call: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(call());
    });
    rx.recv_timeout(Duration::from_secs(1))
        .unwrap_or_else(|_| panic!("{what} did not answer within 1 s"))
}

#[test]
fn an_unanswering_server_does_not_freeze_the_hub() {
    let lab = Lab::new(|base| {
        let stuck = write_json(
            &base.join("scenarios").join("stuck.json"),
            &json!({ "noRead": true, "log": s(&base.join("stuck.log")) }),
        );
        let fine = write_json(
            &base.join("scenarios").join("fine.json"),
            &json!({ "log": s(&base.join("server.log")) }),
        );
        vec![
            row("stuck", "fakestuck", &["node"], &stuck, &[]),
            row("fake", EXT, &["node"], &fine, &[]),
        ]
    });
    let a = lab.folder("a");
    let b = lab.folder("b");
    let known = vec![a.clone(), b.clone()];
    let fine_one = write(&b.join("one.fakelang"), "fake\n");
    let fine_two = write(&b.join("two.fakelang"), "fake\n");
    let stuck_file = write(&a.join("x.fakestuck"), "fake\n");

    lab.start(&fine_one, &b, &known);
    lab.wait("b ready", || count(&lab.log(), "initialized") == 1);
    let stuck_doc = doc_id(&lab.start(&stuck_file, &a, &known));
    let stuck_log = lab.base.join("stuck.log");
    lab.wait("a stops reading", || count(&stuck_log, "initialized") == 1);

    let hub = Arc::clone(&lab.hub);
    thread::spawn(move || {
        let big = "x".repeat(4 * 1024 * 1024);
        hub.change(&stuck_doc, 2, &[change(None, &big)]);
        hub.hover(&stuck_doc, at(0, 0));
    });
    thread::sleep(Duration::from_millis(300));

    let id = lab.grant(&fine_two, &known);
    let (hub, viewer, k) = (Arc::clone(&lab.hub), Arc::clone(&lab.viewer), known.clone());
    let doc = within_a_second("open", move || {
        serde_json::to_value(hub.open(&viewer, &k, &id, 1, "fake\n").unwrap()).unwrap()
    });
    assert!(RUNNING.contains(&state(&doc).as_str()), "{doc}");
    let (hub, d) = (Arc::clone(&lab.hub), doc_id(&doc));
    within_a_second("hover", move || hub.hover(&d, at(0, 1)).is_none());
    let hub = Arc::clone(&lab.hub);
    let languages = within_a_second("languages", move || hub.languages().len());
    assert_eq!(languages, 2);
    lab.hub.shutdown_all();
}

fn progress(value: Value) -> Value {
    json!({ "method": "$/progress", "params": { "token": "fake", "value": value } })
}

fn saw_indexing_then_ready(statuses: &[Value]) -> bool {
    let Some(a) = statuses.iter().position(|st| st["state"] == "starting") else {
        return false;
    };
    let Some(b) = statuses[a..]
        .iter()
        .position(|st| st["state"] == "indexing" && st["progress"] == 40)
    else {
        return false;
    };
    statuses[a + b..].iter().any(|st| st["state"] == "ready")
}

#[test]
fn status_events_follow_the_server() {
    let lab = Lab::new(|base| {
        let scenario = json!({
            "log": s(&base.join("server.log")),
            "exitOn": "textDocument/hover",
            "onOpen": [
                progress(json!({ "kind": "begin", "title": "fake indexing", "percentage": 40 })),
                progress(json!({ "kind": "end" })),
            ],
        });
        node_row(base, scenario, &[])
    });
    let folder = lab.folder("alpha");
    let file = write(&folder.join("beta.fakelang"), "fake\n");
    let doc = doc_id(&lab.start(&file, &folder, std::slice::from_ref(&folder)));

    lab.wait("starting, indexing 40, ready", || {
        saw_indexing_then_ready(&lab.statuses())
    });
    let first = lab.statuses().remove(0);
    assert_eq!(first["group"], "fake", "{first}");
    assert!(
        same_path(first["root"].as_str().unwrap(), &folder),
        "{first}"
    );
    assert!(
        same_path(first["folder"].as_str().unwrap(), &folder),
        "{first}"
    );
    let program = first["program"].as_str().expect("the program's path");
    assert_eq!(
        Path::new(program).file_stem().and_then(|n| n.to_str()),
        Some("node")
    );

    lab.hub.hover(&doc, at(0, 1));
    lab.wait("stopped with a reason", || {
        lab.statuses().iter().any(|st| {
            st["state"] == "stopped" && st["message"].as_str().is_some_and(|m| !m.is_empty())
        })
    });
    let statuses = lab.statuses();
    for pair in statuses.windows(2) {
        let same =
            pair[0]["state"] == pair[1]["state"] && pair[0]["progress"] == pair[1]["progress"];
        assert!(!same, "an event without a change: {pair:?}");
    }
}

#[test]
fn turning_a_folder_off_stops_its_servers() {
    let lab = Lab::new(|base| node_row(base, json!({ "log": s(&base.join("server.log")) }), &[]));
    let folder = lab.folder("alpha");
    let file = write(&folder.join("beta.fakelang"), "fake\n");
    let known = [folder.clone()];
    lab.start(&file, &folder, &known);
    lab.wait("initialized", || count(&lab.log(), "initialized") == 1);

    lab.hub.set_folder(&s(&folder), false).unwrap();
    lab.wait("shutdown", || count(&lab.log(), "shutdown") == 1);
    assert!(!lab.hub.folders().iter().any(|f| same_path(f, &folder)));
    let saved: Value = serde_json::from_slice(&fs::read(&lab.settings).unwrap()).unwrap();
    assert_eq!(saved["lspFolders"], json!([]), "{saved}");
    let doc = lab.open(&file, &known);
    assert_eq!(state(&doc), "consent", "{doc}");
}

#[cfg(unix)]
#[test]
fn chosen_programs_replace_the_table() {
    use std::os::unix::fs::PermissionsExt;

    let lab = Lab::new(|base| {
        let scenario = json!({ "log": s(&base.join("server.log")) });
        let path = write_json(&base.join("scenarios").join("fake.json"), &scenario);
        vec![row("fake", EXT, &["peroun-fake-missing-one"], &path, &[])]
    });
    let node = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .map(|d| d.join("node"))
        .find(|p| p.is_file())
        .expect("node on the PATH");
    let marker = lab.base.join("chosen.marker");
    let body = format!(
        "#!/bin/sh\necho started >> '{}'\nexec '{}' \"$@\"\n",
        s(&marker),
        s(&node)
    );
    let script = write(&lab.base.join("bin").join("fake-server.sh"), &body);
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    let plain = write(&lab.base.join("bin").join("plain.sh"), &body);
    fs::set_permissions(&plain, fs::Permissions::from_mode(0o644)).unwrap();
    let folder = lab.folder("alpha");
    let file = write(&folder.join("beta.fakelang"), "fake\n");
    let known = [folder.clone()];

    lab.open(&file, &known);
    lab.turn_on(&folder);
    assert_eq!(state(&lab.open(&file, &known)), "notFound");

    assert!(lab.hub.set_program("fake", Some(plain.clone())).is_err());
    lab.hub.set_program("fake", Some(script.clone())).unwrap();
    let info = |lab: &Lab| {
        let all = serde_json::to_value(lab.hub.languages()).unwrap();
        all.as_array()
            .unwrap()
            .iter()
            .find(|l| l["group"] == "fake")
            .unwrap()
            .clone()
    };
    let shown = info(&lab);
    assert!(
        same_path(shown["chosen"].as_str().expect("chosen"), &script),
        "{shown}"
    );
    let saved: Value = serde_json::from_slice(&fs::read(&lab.settings).unwrap()).unwrap();
    assert!(
        same_path(saved["lspPrograms"]["fake"].as_str().unwrap(), &script),
        "{saved}"
    );

    let doc = lab.open(&file, &known);
    assert!(RUNNING.contains(&state(&doc).as_str()), "{doc}");
    assert!(
        same_path(doc["status"]["program"].as_str().unwrap(), &script),
        "{doc}"
    );
    lab.wait("the chosen program", || {
        marker.exists() && count(&lab.log(), "initialize") == 1
    });

    lab.hub.set_program("fake", None).unwrap();
    assert_eq!(info(&lab)["chosen"], Value::Null);
    let saved: Value = serde_json::from_slice(&fs::read(&lab.settings).unwrap()).unwrap();
    assert!(saved["lspPrograms"].get("fake").is_none(), "{saved}");
}

// A file the system would run: executable on Unix, an `.exe` on Windows. It is never started.
fn fake_program(dir: &Path, name: &str) -> PathBuf {
    let name = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    let path = write(&dir.join(name), "fake program\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    path
}

#[test]
fn a_chosen_program_is_checked_kept_and_cleared() {
    const NOT_A_PROGRAM: &str = "Choose a program file that can run";
    const NO_LANGUAGE: &str = "Peroun has no language by that name";

    let lab = Lab::new(|base| {
        let scenario = json!({ "log": s(&base.join("server.log")) });
        let path = write_json(&base.join("scenarios").join("fake.json"), &scenario);
        vec![row("fake", EXT, &["peroun-fake-missing-one"], &path, &[])]
    });
    let bin = lab.base.join("bin");
    let program = fake_program(&bin, "fake-server");
    let chosen = |lab: &Lab| {
        let all = serde_json::to_value(lab.hub.languages()).unwrap();
        all.as_array()
            .unwrap()
            .iter()
            .find(|l| l["group"] == "fake")
            .unwrap()["chosen"]
            .clone()
    };
    let saved = |lab: &Lab| -> Value {
        fs::read(&lab.settings)
            .map(|b| serde_json::from_slice(&b).unwrap())
            .unwrap_or(Value::Null)
    };

    assert_eq!(
        lab.hub.set_program("fake-nothing", Some(program.clone())),
        Err(NO_LANGUAGE.to_string())
    );
    let refused = [
        PathBuf::from("fake-server"),
        bin.join("fake-missing-server"),
        write(&bin.join("notes.txt"), "fake notes\n"),
        bin.clone(),
    ];
    for path in refused {
        assert_eq!(
            lab.hub.set_program("fake", Some(path.clone())),
            Err(NOT_A_PROGRAM.to_string()),
            "{}",
            path.display()
        );
    }
    assert_eq!(chosen(&lab), Value::Null);
    assert!(saved(&lab)["lspPrograms"].get("fake").is_none());

    lab.hub.set_program("fake", Some(program.clone())).unwrap();
    let shown = chosen(&lab);
    assert!(
        same_path(shown.as_str().expect("chosen"), &program),
        "{shown}"
    );
    let kept = saved(&lab);
    assert!(
        same_path(kept["lspPrograms"]["fake"].as_str().unwrap(), &program),
        "{kept}"
    );

    lab.hub.set_program("fake", None).unwrap();
    assert_eq!(chosen(&lab), Value::Null);
    assert!(saved(&lab)["lspPrograms"].get("fake").is_none());
}

const STATUS_KEYS: [&str; 7] = [
    "group", "folder", "root", "state", "message", "progress", "program",
];
const ITEM_KEYS: [&str; 10] = [
    "label",
    "kind",
    "detail",
    "documentation",
    "insert",
    "snippet",
    "range",
    "sortText",
    "filterText",
    "index",
];

fn assert_range(v: &Value) {
    assert_keys(v, &["start", "end"]);
    assert_keys(&v["start"], &["line", "character"]);
    assert_keys(&v["end"], &["line", "character"]);
}

fn assert_status(st: &Value) {
    assert_keys(st, &STATUS_KEYS);
    for key in ["group", "folder", "root", "state"] {
        assert!(st[key].is_string(), "{key}: {st}");
    }
    assert!(st["message"].is_null() || st["message"].is_string(), "{st}");
    assert!(st["progress"].is_null() || st["progress"].is_u64(), "{st}");
    assert!(st["program"].is_null() || st["program"].is_string(), "{st}");
}

#[test]
fn lsp_dto_shapes() {
    let lab = Lab::new(|base| {
        let known = dir(&base.join("known"));
        let target = write(&known.join("target.ts"), "export const fakeTarget = 1;\n");
        let diagnostic = json!({
            "method": "textDocument/publishDiagnostics",
            "params": { "uri": "$uri", "version": 1, "diagnostics": [{
                "range": range((0, 0), (0, 4)), "severity": 2, "message": "fake warning",
                "source": "fake-source", "code": "fake-code",
            }] },
        });
        let replies = json!({
            "textDocument/hover": { "contents": { "kind": "markdown", "value": "fake **hover**" } },
            "textDocument/definition": [{ "uri": file_uri(&target), "range": range((0, 0), (0, 4)) }],
            "textDocument/completion": { "isIncomplete": true, "items": [{ "label": "fakeOne",
                "kind": 3, "detail": "fake detail", "sortText": "a", "filterText": "fakeOne",
                "insertText": "fakeOne()" }] },
        });
        node_row(
            base,
            json!({ "onOpen": [diagnostic], "replies": replies }),
            &[],
        )
    });
    let folder = fs::canonicalize(lab.base.join("known")).unwrap();
    let known = [folder.clone()];
    let file = write(&folder.join("main.fakelang"), "fake\n");
    let doc = lab.start(&file, &folder, &known);
    assert_keys(&doc, &["docId", "status"]);
    assert_status(&doc["status"]);
    assert_eq!(doc["status"]["group"], "fake");
    let id = doc_id(&doc);

    lab.wait("diagnostics", || !lab.diagnostics().is_empty());
    let event = lab.diagnostics().remove(0);
    assert_keys(&event, &["docId", "version", "items"]);
    assert_eq!(event["docId"], id.as_str());
    assert_eq!(event["version"], 1);
    let item = &event["items"][0];
    assert_keys(item, &["range", "severity", "message", "source", "code"]);
    assert_range(&item["range"]);
    assert_eq!(item["severity"], "warning", "{item}");
    assert_eq!(item["source"], "fake-source", "{item}");
    assert_eq!(item["code"], "fake-code", "{item}");
    for st in lab.statuses() {
        assert_status(&st);
    }

    let hover = serde_json::to_value(lab.hub.hover(&id, at(0, 1)).expect("hover")).unwrap();
    assert_keys(&hover, &["markdown", "range"]);
    let targets =
        serde_json::to_value(lab.hub.definition(&lab.viewer, &known, &id, at(0, 1))).unwrap();
    assert_eq!(targets.as_array().map(Vec::len), Some(1), "{targets}");
    assert_keys(&targets[0], &["path", "range", "known"]);
    assert_range(&targets[0]["range"]);
    assert_eq!(targets[0]["known"], true);

    let list = serde_json::to_value(lab.hub.complete(&id, at(0, 1), None)).unwrap();
    assert_keys(&list, &["items", "incomplete"]);
    assert_eq!(list["incomplete"], true, "{list}");
    let item = &list["items"][0];
    assert_keys(item, &ITEM_KEYS);
    assert_eq!(item["kind"], "function", "{item}");
    assert_eq!(item["insert"], "fakeOne()", "{item}");
    assert_eq!(item["snippet"], false, "{item}");
    assert_eq!(item["sortText"], "a", "{item}");
    assert_eq!(item["index"], 0, "{item}");

    let languages = serde_json::to_value(lab.hub.languages()).unwrap();
    assert_keys(
        &languages[0],
        &["group", "name", "programs", "found", "chosen", "hint"],
    );
    let answer = serde_json::to_value(lab.hub.change(&id, 2, &[change(None, "fake\n")])).unwrap();
    assert_eq!(answer, json!({ "resync": false }));
}
