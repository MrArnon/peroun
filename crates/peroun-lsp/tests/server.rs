use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use peroun_lsp::sample;
use peroun_lsp::server::{STDERR_RING_BYTES, Server, ServerConfig, ServerEvent, ServerPhase};
use peroun_lsp::table::Row;
use peroun_lsp::types::{
    Completion, Diagnostic, Hover, Location, Position, Range, Severity, TextChange,
};
use serde_json::{Value, json};

/// Extra time allowed on Windows, where `node` starts slowly.
const MARGIN: Duration = if cfg!(windows) {
    Duration::from_secs(3)
} else {
    Duration::from_millis(1_500)
};
const WAIT: Duration = Duration::from_secs(15);

fn fake_lsp() -> PathBuf {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/editor/fake-lsp.mjs");
    assert!(path.is_file(), "{}", path.display());
    path
}

fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/editor/fake-lsp")
        .join(name);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

/// The `node` on the test's `PATH`.
fn node() -> PathBuf {
    let name = if cfg!(windows) { "node.exe" } else { "node" };
    let path = std::env::var_os("PATH").expect("a PATH");
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
        .expect("node on the PATH")
}

fn environment() -> Vec<(String, String)> {
    std::env::vars_os()
        .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
        .collect()
}

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> TempDir {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let name = format!(
            "peroun-lsp-server-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        );
        let path = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        TempDir(canonical(&path))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(unix)]
fn canonical(path: &Path) -> PathBuf {
    path.canonicalize().unwrap()
}

/// Long names, without the `\\?\` prefix that `file:` URIs do not want.
#[cfg(windows)]
fn canonical(path: &Path) -> PathBuf {
    let full = path.canonicalize().unwrap().to_string_lossy().into_owned();
    match full.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => PathBuf::from(full),
    }
}

fn uri(path: &Path) -> String {
    url::Url::from_file_path(path).unwrap().to_string()
}

/// A folder with a scenario for the fake server that logs to `log`.
struct Fake {
    dir: TempDir,
    scenario: PathBuf,
    log: PathBuf,
}

impl Fake {
    fn new(mut scenario: Value) -> Fake {
        let dir = TempDir::new();
        let log = dir.0.join("fake-log.jsonl");
        scenario["log"] = json!(log.to_string_lossy());
        let path = dir.0.join("scenario.json");
        std::fs::write(&path, serde_json::to_vec(&scenario).unwrap()).unwrap();
        Fake {
            dir,
            scenario: path,
            log,
        }
    }

    fn root(&self) -> &Path {
        &self.dir.0
    }

    fn doc(&self, name: &str) -> String {
        let path = self.root().join(name);
        std::fs::write(&path, b"fake text\n").unwrap();
        uri(&path)
    }

    fn config(&self, settings: Value) -> ServerConfig {
        ServerConfig {
            program: node(),
            args: vec![
                fake_lsp().to_string_lossy().into_owned(),
                self.scenario.to_string_lossy().into_owned(),
            ],
            root: self.root().to_path_buf(),
            env: environment(),
            settings,
            init_options: json!({}),
            init_timeout: Duration::from_secs(20),
        }
    }

    fn start(&self, settings: Value) -> (Server, Receiver<ServerEvent>) {
        let (tx, rx) = channel();
        let server = Server::start(self.config(settings), tx).expect("the fake server starts");
        ready(&server, &rx);
        (server, rx)
    }

    /// Every logged line, the answers to the fake's own requests and the child line included.
    fn entries(&self) -> Vec<Value> {
        let Ok(text) = std::fs::read_to_string(&self.log) else {
            return Vec::new();
        };
        text.lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect()
    }

    fn received(&self) -> Vec<Value> {
        self.entries()
            .into_iter()
            .filter_map(|e| e.get("received").cloned())
            .collect()
    }

    /// The received messages once `done` holds for them.
    fn wait(&self, within: Duration, done: impl Fn(&[Value]) -> bool) -> Vec<Value> {
        let deadline = Instant::now() + within;
        loop {
            let received = self.received();
            if done(&received) {
                return received;
            }
            assert!(
                Instant::now() < deadline,
                "the log never matched: {:?}",
                methods(&received)
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn wait_method(&self, method: &str) -> Vec<Value> {
        self.wait(WAIT, |r| r.iter().any(|m| m["method"] == method))
    }
}

fn methods(received: &[Value]) -> Vec<String> {
    received
        .iter()
        .map(|m| match m.get("method") {
            Some(Value::String(method)) => method.clone(),
            _ => format!("answer {}", m["id"]),
        })
        .collect()
}

fn with_method<'a>(received: &'a [Value], method: &str) -> Vec<&'a Value> {
    received.iter().filter(|m| m["method"] == method).collect()
}

fn index_of(received: &[Value], method: &str) -> usize {
    received
        .iter()
        .position(|m| m["method"] == method)
        .unwrap_or_else(|| panic!("no {method} in {:?}", methods(received)))
}

/// The first event `pick` takes within `within`; the events before it are dropped.
fn event(
    rx: &Receiver<ServerEvent>,
    within: Duration,
    mut pick: impl FnMut(&ServerEvent) -> bool,
) -> Option<ServerEvent> {
    let deadline = Instant::now() + within;
    loop {
        let left = deadline.checked_duration_since(Instant::now())?;
        match rx.recv_timeout(left) {
            Ok(e) if pick(&e) => return Some(e),
            Ok(_) => {}
            Err(_) => return None,
        }
    }
}

fn ready(server: &Server, rx: &Receiver<ServerEvent>) {
    let e = event(rx, WAIT, |e| {
        matches!(e, ServerEvent::Ready | ServerEvent::Exited { .. })
    });
    match e {
        Some(ServerEvent::Ready) => {}
        Some(ServerEvent::Exited { reason }) => panic!("exited before ready: {reason}"),
        _ => panic!("no Ready event; output: {}", server.output()),
    }
    wait_phase(server, ServerPhase::Ready);
}

fn exited(rx: &Receiver<ServerEvent>, within: Duration) -> String {
    match event(rx, within, |e| matches!(e, ServerEvent::Exited { .. })) {
        Some(ServerEvent::Exited { reason }) => reason,
        _ => panic!("no Exited event"),
    }
}

fn wait_phase(server: &Server, phase: ServerPhase) {
    let deadline = Instant::now() + Duration::from_secs(2);
    while server.state() != phase {
        assert!(
            Instant::now() < deadline,
            "state {:?}, not {phase:?}",
            server.state()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn at(line: u32, character: u32) -> Position {
    Position { line, character }
}

fn span(a: (u32, u32), b: (u32, u32)) -> Range {
    Range {
        start: at(a.0, a.1),
        end: at(b.0, b.1),
    }
}

fn span_json(a: (u32, u32), b: (u32, u32)) -> Value {
    json!({ "start": { "line": a.0, "character": a.1 }, "end": { "line": b.0, "character": b.1 } })
}

fn edit(a: (u32, u32), b: (u32, u32), text: &str) -> TextChange {
    TextChange {
        range: Some(span(a, b)),
        text: text.to_string(),
    }
}

fn whole(text: &str) -> TextChange {
    TextChange {
        range: None,
        text: text.to_string(),
    }
}

/// The URI with any final slash removed, so a folder's URI compares either way.
fn bare(uri: &str) -> &str {
    uri.trim_end_matches('/')
}

/// Whether the process `pid` still runs; a zombie counts as gone.
#[cfg(unix)]
fn alive(pid: u64) -> bool {
    let out = std::process::Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    let stat = String::from_utf8_lossy(&out.stdout);
    out.status.success() && !stat.trim().is_empty() && !stat.trim().starts_with('Z')
}

#[cfg(windows)]
fn alive(pid: u64) -> bool {
    let out = std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).contains(&format!("\"{pid}\""))
}

fn gone_within(pid: u64, within: Duration) -> bool {
    let deadline = Instant::now() + within;
    while alive(pid) {
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    true
}

fn child_pid(fake: &Fake) -> u64 {
    let deadline = Instant::now() + WAIT;
    loop {
        if let Some(pid) = fake.entries().iter().find_map(|e| e["child"].as_u64()) {
            return pid;
        }
        assert!(Instant::now() < deadline, "no child line in the log");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn kill_child(pid: u64) {
    #[cfg(unix)]
    let _ = std::process::Command::new("kill")
        .args(["-9", &pid.to_string()])
        .status();
    #[cfg(windows)]
    let _ = std::process::Command::new("taskkill")
        .args(["/F", "/PID", &pid.to_string()])
        .status();
}

fn client_capabilities() -> Value {
    json!({
        "general": { "positionEncodings": ["utf-16"] },
        "textDocument": {
            "synchronization": { "didSave": true, "willSave": false, "willSaveWaitUntil": false },
            "hover": { "contentFormat": ["markdown", "plaintext"] },
            "definition": { "linkSupport": true },
            "completion": { "completionItem": { "snippetSupport": true,
                "documentationFormat": ["markdown", "plaintext"],
                "resolveSupport": { "properties": ["documentation", "detail"] } } },
            "publishDiagnostics": {},
            "diagnostic": { "dynamicRegistration": false, "relatedDocumentSupport": false },
        },
        "window": { "workDoneProgress": true },
        "workspace": { "configuration": true, "workspaceFolders": true,
            "diagnostics": { "refreshSupport": true } },
    })
}

#[test]
fn initialize_declares_only_the_used_capabilities() {
    let fake = Fake::new(json!({}));
    let settings = json!({ "fake": { "alpha": 1, "beta": ["x"] } });
    let mut config = fake.config(settings.clone());
    config.init_options = json!({ "fakeOption": true, "fakeList": [1, 2] });
    let (tx, rx) = channel();
    let server = Server::start(config, tx).unwrap();
    ready(&server, &rx);
    let received = fake.wait_method("workspace/didChangeConfiguration");

    let initialize = with_method(&received, "initialize")[0];
    assert!(initialize.get("id").is_some_and(|id| !id.is_null()));
    let params = &initialize["params"];
    assert_eq!(params["capabilities"], client_capabilities());
    assert_eq!(
        bare(params["rootUri"].as_str().unwrap()),
        bare(&uri(fake.root()))
    );
    let folders = params["workspaceFolders"].as_array().unwrap();
    assert_eq!(folders.len(), 1);
    assert_eq!(
        bare(folders[0]["uri"].as_str().unwrap()),
        bare(&uri(fake.root()))
    );
    assert_eq!(
        params["initializationOptions"],
        json!({ "fakeOption": true, "fakeList": [1, 2] })
    );
    assert_eq!(params["processId"], json!(std::process::id()));
    assert_eq!(params["clientInfo"]["name"], "Peroun");

    let order = [
        index_of(&received, "initialize"),
        index_of(&received, "initialized"),
        index_of(&received, "workspace/didChangeConfiguration"),
    ];
    assert!(
        order[0] < order[1] && order[1] < order[2],
        "{:?}",
        methods(&received)
    );
    assert!(with_method(&received, "initialized")[0].get("id").is_none());
    let configuration = with_method(&received, "workspace/didChangeConfiguration")[0];
    assert_eq!(configuration["params"]["settings"], settings);
    server.shutdown();
}

#[test]
fn documents_reach_the_server() {
    let fake = Fake::new(json!({}));
    let (server, _rx) = fake.start(json!({}));
    let doc = fake.doc("alpha.py");
    server.open(&doc, "python", 1, "alpha\nbeta\n");
    assert_eq!(
        server.change(&doc, 2, &[edit((0, 0), (0, 5), "gamma")]),
        Ok(())
    );
    assert_eq!(
        server.change(&doc, 3, &[edit((1, 0), (1, 4), "delta")]),
        Ok(())
    );
    assert!(
        server
            .change(&doc, 4, &[edit((9, 0), (9, 0), "x")])
            .is_err()
    );
    server.save(&doc);
    server.close(&doc);
    let received = fake.wait_method("textDocument/didClose");

    let documents: Vec<&Value> = received
        .iter()
        .filter(|m| {
            m["method"]
                .as_str()
                .is_some_and(|s| s.starts_with("textDocument/did"))
        })
        .collect();
    let names: Vec<&str> = documents
        .iter()
        .map(|m| m["method"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "textDocument/didOpen",
            "textDocument/didChange",
            "textDocument/didChange",
            "textDocument/didSave",
            "textDocument/didClose"
        ]
    );
    let opened = &documents[0]["params"]["textDocument"];
    assert_eq!(opened["uri"], doc);
    assert_eq!(opened["languageId"], "python");
    assert_eq!(opened["version"], 1);
    assert_eq!(opened["text"], "alpha\nbeta\n");
    for (message, version, range, text) in [
        (documents[1], 2, span_json((0, 0), (0, 5)), "gamma"),
        (documents[2], 3, span_json((1, 0), (1, 4)), "delta"),
    ] {
        let params = &message["params"];
        assert_eq!(params["textDocument"]["uri"], doc);
        assert_eq!(params["textDocument"]["version"], version);
        let changes = params["contentChanges"].as_array().unwrap();
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0]["range"], range);
        assert_eq!(changes[0]["text"], text);
    }
    assert_eq!(documents[3]["params"]["textDocument"]["uri"], doc);
    assert!(documents[3]["params"].get("text").is_none());
    assert_eq!(documents[4]["params"]["textDocument"]["uri"], doc);
    server.shutdown();
}

#[test]
fn full_sync_servers_get_whole_text() {
    for sync in [json!({ "openClose": true, "change": 1 }), json!(1)] {
        let fake = Fake::new(json!({ "capabilities": { "textDocumentSync": sync } }));
        let (server, _rx) = fake.start(json!({}));
        let doc = fake.doc("alpha.py");
        server.open(&doc, "python", 1, "alpha\nbeta\n");
        assert_eq!(
            server.change(&doc, 2, &[edit((1, 0), (1, 4), "delta")]),
            Ok(())
        );
        server.close(&doc);
        let received = fake.wait_method("textDocument/didClose");
        let change = with_method(&received, "textDocument/didChange");
        assert_eq!(change.len(), 1, "{sync}");
        assert_eq!(change[0]["params"]["textDocument"]["version"], 2);
        let changes = change[0]["params"]["contentChanges"].as_array().unwrap();
        assert_eq!(changes.len(), 1);
        assert!(changes[0].get("range").is_none(), "{}", changes[0]);
        assert_eq!(changes[0]["text"], "alpha\ndelta\n");
        server.shutdown();
    }

    let fake = Fake::new(
        json!({ "capabilities": { "textDocumentSync": { "openClose": true, "change": 0 } } }),
    );
    let (server, _rx) = fake.start(json!({}));
    let doc = fake.doc("alpha.py");
    server.open(&doc, "python", 1, "alpha\n");
    assert_eq!(server.change(&doc, 2, &[edit((0, 0), (0, 0), "x")]), Ok(()));
    server.close(&doc);
    let received = fake.wait_method("textDocument/didClose");
    assert!(with_method(&received, "textDocument/didChange").is_empty());
    server.shutdown();
}

/// The fake's requests are numbered `fake-1`, `fake-2`, … in the order they are sent.
fn answer<'a>(received: &'a [Value], id: &str) -> &'a Value {
    received
        .iter()
        .find(|m| m["id"] == id && m.get("method").is_none())
        .unwrap_or_else(|| panic!("no answer to {id} in {:?}", methods(received)))
}

fn answered(ids: usize) -> impl Fn(&[Value]) -> bool {
    move |received| {
        (1..=ids).all(|n| {
            let id = format!("fake-{n}");
            received
                .iter()
                .any(|m| m["id"] == id.as_str() && m.get("method").is_none())
        })
    }
}

fn result_null(message: &Value) {
    assert_eq!(message.get("result"), Some(&Value::Null), "{message}");
    assert!(message.get("error").is_none(), "{message}");
}

#[test]
fn server_requests_get_fixed_answers() {
    let fake = Fake::new(json!({ "requests": [
        { "method": "workspace/configuration", "params": { "items": [
            { "section": "fake.alpha" }, { "section": "fake.unknown" }, {}, { "section": "" } ] } },
        { "method": "client/registerCapability", "params": { "registrations": [] } },
        { "method": "window/workDoneProgress/create", "params": { "token": "fake" } },
        { "method": "window/showMessageRequest",
          "params": { "type": 3, "message": "fake question", "actions": [{ "title": "Fake" }] } },
        { "method": "workspace/applyEdit", "params": { "edit": { "changes": {} } } },
        { "method": "custom/unknown", "params": {} },
        { "method": "client/unregisterCapability", "params": { "unregisterations": [] } },
        { "method": "workspace/workspaceFolders" },
    ] }));
    let settings = json!({ "fake": { "alpha": { "beta": 1 } }, "other": true });
    let (server, _rx) = fake.start(settings.clone());
    let received = fake.wait(WAIT, answered(8));

    let configuration = answer(&received, "fake-1");
    assert_eq!(
        configuration["result"],
        json!([{ "beta": 1 }, null, settings.clone(), settings.clone()])
    );
    for id in ["fake-2", "fake-3", "fake-4", "fake-7"] {
        result_null(answer(&received, id));
    }
    assert_eq!(answer(&received, "fake-5")["result"]["applied"], false);
    let unknown = answer(&received, "fake-6");
    assert!(unknown.get("result").is_none(), "{unknown}");
    assert_eq!(unknown["error"]["code"], -32601);
    assert_eq!(
        unknown["error"]["message"]
            .as_str()
            .map(str::to_lowercase)
            .as_deref(),
        Some("method not found")
    );
    let folders = answer(&received, "fake-8")["result"]
        .as_array()
        .cloned()
        .unwrap();
    assert_eq!(folders.len(), 1);
    assert_eq!(
        bare(folders[0]["uri"].as_str().unwrap()),
        bare(&uri(fake.root()))
    );

    let deadline = Instant::now() + Duration::from_secs(2);
    while !server.output().contains("fake question") {
        assert!(
            Instant::now() < deadline,
            "the question never reached the log"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    server.shutdown();
}

#[test]
fn events_arrive() {
    let fake = Fake::new(json!({ "onOpen": [
        { "method": "textDocument/publishDiagnostics", "params": { "uri": "$uri", "version": 1,
            "diagnostics": [{ "range": span_json((0, 0), (0, 4)), "severity": 1,
                "message": "fake error", "source": "fake-source" }] } },
        { "method": "$/progress", "params": { "token": "fake",
            "value": { "kind": "begin", "title": "fake indexing", "percentage": 40 } } },
        { "method": "$/progress", "params": { "token": "fake",
            "value": { "kind": "report", "percentage": 70 } } },
        { "method": "$/progress", "params": { "token": "fake", "value": { "kind": "end" } } },
        { "method": "window/logMessage", "params": { "type": 3, "message": "x".repeat(600) } },
        { "method": "window/showMessage", "params": { "type": 2, "message": "fake shown" } },
        { "method": "fake/ignored", "params": {} },
    ] }));
    let (server, rx) = fake.start(json!({}));
    let doc = fake.doc("alpha.py");
    server.open(&doc, "python", 1, "fake text\n");

    let (mut diagnostics, mut begin, mut report, mut end, mut long_log, mut shown) =
        (None, false, false, false, None, false);
    let deadline = Instant::now() + WAIT;
    while !(diagnostics.is_some() && begin && report && end && long_log.is_some() && shown) {
        let left = deadline
            .checked_duration_since(Instant::now())
            .expect("every event arrives");
        match rx.recv_timeout(left).expect("every event arrives") {
            ServerEvent::Diagnostics {
                uri,
                version,
                items,
            } => diagnostics = Some((uri, version, items)),
            ServerEvent::Progress {
                title,
                percent,
                done,
            } => match (percent, done) {
                (Some(40), false) => {
                    assert_eq!(title.as_deref(), Some("fake indexing"));
                    begin = true;
                }
                (Some(70), false) => report = true,
                (_, true) => end = true,
                other => panic!("unexpected progress {other:?}"),
            },
            ServerEvent::Log(text) if text.contains("xxxxxxxxxx") => long_log = Some(text),
            ServerEvent::Log(text) if text.contains("fake shown") => shown = true,
            ServerEvent::Exited { reason } => panic!("exited: {reason}"),
            _ => {}
        }
    }
    let (uri, version, items) = diagnostics.unwrap();
    assert_eq!(uri, doc);
    assert_eq!(version, Some(1));
    assert_eq!(
        items,
        [Diagnostic {
            range: span((0, 0), (0, 4)),
            severity: Severity::Error,
            message: "fake error".to_string(),
            source: Some("fake-source".to_string()),
            code: None,
        }]
    );
    let long_log = long_log.unwrap();
    let xs = long_log.chars().filter(|c| *c == 'x').count();
    assert!((400..=500).contains(&xs), "{xs} x");
    server.shutdown();
}

#[test]
fn answers_are_decoded() {
    let fake = Fake::new(json!({ "replies": {
        "textDocument/hover": { "contents": { "kind": "markdown", "value": "**fake** hover\u{1b}" },
            "range": span_json((0, 1), (0, 4)) },
        "textDocument/definition": [{
            "targetUri": "file:///fake/alpha/beta.ts",
            "targetRange": span_json((1, 0), (3, 1)),
            "targetSelectionRange": span_json((1, 2), (1, 6)),
        }],
        "textDocument/completion": { "isIncomplete": true, "items": [
            { "label": "fakeOne", "kind": 3, "detail": "fake detail", "documentation": "fake doc" },
            { "label": "l".repeat(300), "kind": 6 },
        ] },
    } }));
    let (server, _rx) = fake.start(json!({}));
    let doc = fake.doc("alpha.ts");
    server.open(&doc, "typescript", 1, "fake text\n");

    assert_eq!(
        server.hover(&doc, at(0, 2)),
        Some(Hover {
            markdown: "**fake** hover".to_string(),
            range: Some(span((0, 1), (0, 4)))
        })
    );
    assert_eq!(
        server.definition(&doc, at(0, 2)),
        vec![Location {
            uri: "file:///fake/alpha/beta.ts".to_string(),
            range: span((1, 0), (3, 1))
        }]
    );
    let list = server
        .completion(&doc, at(0, 3), Some("."))
        .expect("a completion list");
    assert!(list.incomplete);
    assert_eq!(list.items.len(), 2);
    assert_eq!(
        list.items[0],
        Completion {
            label: "fakeOne".to_string(),
            kind: Some("function".to_string()),
            detail: Some("fake detail".to_string()),
            documentation: None,
            insert: "fakeOne".to_string(),
            snippet: false,
            range: None,
            sort_text: None,
            filter_text: None,
        }
    );
    assert_eq!(list.items[1].label, "l".repeat(200));
    assert_eq!(list.items[1].kind.as_deref(), Some("variable"));

    let received = fake.wait_method("textDocument/completion");
    let hover = with_method(&received, "textDocument/hover")[0];
    assert_eq!(hover["params"]["textDocument"]["uri"], doc);
    assert_eq!(
        hover["params"]["position"],
        json!({ "line": 0, "character": 2 })
    );
    let completion = with_method(&received, "textDocument/completion")[0];
    assert_eq!(
        completion["params"]["position"],
        json!({ "line": 0, "character": 3 })
    );
    server.shutdown();
}

#[test]
fn requests_time_out() {
    let fake = Fake::new(json!({ "delayMs": { "textDocument/hover": 6_000 } }));
    let (server, _rx) = fake.start(json!({}));
    let doc = fake.doc("alpha.py");
    server.open(&doc, "python", 1, "fake text\n");
    let started = Instant::now();
    assert_eq!(server.hover(&doc, at(0, 0)), None);
    let took = started.elapsed();
    assert!(took >= Duration::from_millis(4_500), "{took:?}");
    assert!(took < Duration::from_secs(5) + MARGIN, "{took:?}");
    server.shutdown();
}

#[test]
fn a_newer_request_cancels_the_older() {
    let fake = Fake::new(json!({ "delayMs": { "textDocument/completion": 3_000 } }));
    let (server, _rx) = fake.start(json!({}));
    let doc = fake.doc("alpha.py");
    server.open(&doc, "python", 1, "fake text\n");
    let server = &server;
    std::thread::scope(|scope| {
        let first = scope.spawn(|| {
            let answer = server.completion(&doc, at(0, 1), None);
            (answer, Instant::now())
        });
        let received = fake.wait_method("textDocument/completion");
        let first_id = with_method(&received, "textDocument/completion")[0]["id"].clone();
        let second_started = Instant::now();
        let second = server.completion(&doc, at(0, 2), None);
        let (first_answer, first_done) = first.join().unwrap();
        assert!(first_answer.is_none());
        assert!(
            first_done < second_started + Duration::from_secs(1),
            "the first waited on"
        );
        assert!(second.is_some_and(|list| list.items.is_empty()));

        let received = fake.wait_method("$/cancelRequest");
        let cancel = with_method(&received, "$/cancelRequest");
        assert_eq!(cancel.len(), 1, "{:?}", methods(&received));
        assert_eq!(cancel[0]["params"]["id"], first_id);
        let ids: Vec<&Value> = with_method(&received, "textDocument/completion")
            .iter()
            .map(|m| &m["id"])
            .collect();
        assert_eq!(ids.len(), 2);
        assert_ne!(ids[0], ids[1]);
    });
}

#[test]
fn oversized_or_malformed_messages_stop_the_server() {
    let too_large = "The language server sent a message too large";
    let malformed = "The language server sent a malformed message";
    for (name, expected) in [
        ("raw-oversized.json", too_large),
        ("raw-missing-length.json", malformed),
        ("raw-repeated-length.json", malformed),
        ("raw-non-ascii-header.json", malformed),
        ("raw-long-headers.json", malformed),
    ] {
        let mut scenario = fixture(name);
        scenario["child"] = json!(true);
        let fake = Fake::new(scenario);
        let (tx, rx) = channel();
        let server = Server::start(fake.config(json!({})), tx).unwrap();
        let child = child_pid(&fake);
        assert_eq!(exited(&rx, WAIT), expected, "{name}");
        wait_phase(&server, ServerPhase::Stopped);
        let gone = gone_within(child, Duration::from_secs(5));
        if !gone {
            kill_child(child);
        }
        assert!(gone, "{name}: the server's group outlived the stop");
    }
}

#[test]
fn shutdown_then_exit_then_kill() {
    let fake = Fake::new(json!({}));
    let (server, _rx) = fake.start(json!({}));
    let started = Instant::now();
    server.shutdown();
    assert!(
        started.elapsed() < Duration::from_secs(2) + MARGIN,
        "{:?}",
        started.elapsed()
    );
    let received = fake.wait_method("exit");
    assert!(index_of(&received, "shutdown") < index_of(&received, "exit"));
    assert!(with_method(&received, "shutdown")[0].get("id").is_some());
    assert!(with_method(&received, "exit")[0].get("id").is_none());

    let fake = Fake::new(json!({ "ignoreShutdown": true, "child": true }));
    let (server, _rx) = fake.start(json!({}));
    let child = child_pid(&fake);
    let started = Instant::now();
    server.shutdown();
    assert!(
        started.elapsed() < Duration::from_secs(2) + MARGIN,
        "{:?}",
        started.elapsed()
    );
    let received = fake.wait_method("exit");
    assert!(index_of(&received, "shutdown") < index_of(&received, "exit"));
    let gone = gone_within(
        child,
        Duration::from_secs(5).saturating_sub(started.elapsed()),
    );
    if !gone {
        kill_child(child);
    }
    assert!(gone, "the stubborn server was not killed within 5 s");

    let fakes = [
        Fake::new(json!({ "ignoreShutdown": true })),
        Fake::new(json!({ "ignoreShutdown": true })),
    ];
    let servers: Vec<(Server, Receiver<ServerEvent>)> =
        fakes.iter().map(|fake| fake.start(json!({}))).collect();
    let started = Instant::now();
    for (server, _) in &servers {
        server.begin_shutdown();
    }
    assert!(
        started.elapsed() < Duration::from_millis(500),
        "begin_shutdown waited"
    );
    for (server, _) in servers {
        server.finish_shutdown();
    }
    let limit = if cfg!(windows) {
        Duration::from_secs(6)
    } else {
        Duration::from_secs(3)
    };
    assert!(
        started.elapsed() < limit,
        "stopping two servers took {:?}",
        started.elapsed()
    );
    assert!(
        started.elapsed() >= Duration::from_millis(1_900),
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn exit_by_itself_is_reported() {
    let fake = Fake::new(json!({ "exitOn": "textDocument/didOpen" }));
    let (server, rx) = fake.start(json!({}));
    let doc = fake.doc("alpha.py");
    server.open(&doc, "python", 1, "fake text\n");
    let reason = exited(&rx, WAIT);
    assert!(reason.contains('3'), "{reason}");
    wait_phase(&server, ServerPhase::Stopped);
}

#[test]
fn a_server_that_stops_reading_is_stopped_not_waited_on() {
    let fake = Fake::new(json!({ "noRead": true }));
    let (server, rx) = fake.start(json!({}));
    let doc = fake.doc("alpha.py");
    server.open(&doc, "python", 1, "fake text\n");
    let text = "y".repeat(1 << 20);
    let mut slowest = Duration::ZERO;
    for version in 2..42 {
        let started = Instant::now();
        let _ = server.change(&doc, version, &[whole(&text)]);
        slowest = slowest.max(started.elapsed());
    }
    assert!(
        slowest < Duration::from_secs(1),
        "a change blocked for {slowest:?}"
    );
    assert_eq!(exited(&rx, WAIT), "The language server stopped reading");
    wait_phase(&server, ServerPhase::Stopped);
    let started = Instant::now();
    drop(server);
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "dropping waited"
    );
}

#[test]
fn start_answers_starting_before_initialize() {
    let fake = Fake::new(json!({ "delayMs": { "initialize": 3_000 } }));
    let mut config = fake.config(json!({}));
    config.init_timeout = Duration::from_secs(10);
    let (tx, rx) = channel();
    let started = Instant::now();
    let server = Server::start(config, tx).unwrap();
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "start waited {:?}",
        started.elapsed()
    );
    assert_eq!(server.state(), ServerPhase::Starting);
    let doc = fake.doc("alpha.py");
    server.open(&doc, "python", 1, "fake early text\n");
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "open waited {:?}",
        started.elapsed()
    );
    ready(&server, &rx);
    assert!(
        started.elapsed() >= Duration::from_millis(2_900),
        "{:?}",
        started.elapsed()
    );
    let received = fake.wait_method("textDocument/didOpen");
    assert!(index_of(&received, "initialized") < index_of(&received, "textDocument/didOpen"));
    let opened = with_method(&received, "textDocument/didOpen")[0];
    assert_eq!(
        opened["params"]["textDocument"]["text"],
        "fake early text\n"
    );
    server.shutdown();

    let fake = Fake::new(json!({ "delayMs": { "initialize": 3_000 } }));
    let mut config = fake.config(json!({}));
    config.init_timeout = Duration::from_secs(1);
    let (tx, rx) = channel();
    let started = Instant::now();
    let server = Server::start(config, tx).unwrap();
    assert_eq!(server.state(), ServerPhase::Starting);
    let e = event(&rx, WAIT, |e| {
        matches!(e, ServerEvent::Ready | ServerEvent::Exited { .. })
    });
    match e {
        Some(ServerEvent::Exited { reason }) => {
            assert_eq!(reason, "The language server did not start")
        }
        Some(ServerEvent::Ready) => panic!("ready despite the time-out"),
        _ => panic!("no Exited event"),
    }
    assert!(
        started.elapsed() < Duration::from_secs(1) + MARGIN,
        "{:?}",
        started.elapsed()
    );
    wait_phase(&server, ServerPhase::Stopped);
}

#[test]
fn configuration_sections_are_dotted() {
    let fake = Fake::new(
        json!({ "requests": [{ "method": "workspace/configuration", "params": {
        "items": [
            { "section": "python.analysis" },
            { "section": "missing.key" },
            { "section": "python" },
            { "section": "python.analysis.typeCheckingMode" },
            { "section": "python.analysis.typeCheckingMode.deeper" },
        ] } }] }),
    );
    let settings = json!({ "python": { "analysis": { "typeCheckingMode": "fake-strict" },
        "fakeOther": 1 } });
    let (server, _rx) = fake.start(settings.clone());
    let received = fake.wait(WAIT, answered(1));
    assert_eq!(
        answer(&received, "fake-1")["result"],
        json!([
            { "typeCheckingMode": "fake-strict" },
            null,
            settings["python"].clone(),
            "fake-strict",
            null,
        ])
    );
    server.shutdown();
}

#[test]
fn resolve_works_per_document() {
    let first_item = json!({ "label": "fakeOne", "kind": 3, "data": { "fakeKey": [1, 2, 3] },
        "fakeExtra": "kept as it came", "documentation": "fake list doc" });
    let second_item = json!({ "label": "fakeTwo", "data": { "n": 2 }, "sortText": "z" });
    let fake = Fake::new(json!({ "replies": {
        "textDocument/completion": { "isIncomplete": false, "items": [first_item, second_item] },
        "completionItem/resolve": { "label": "fakeTwo", "detail": "fake resolved detail",
            "documentation": { "kind": "markdown", "value": "fake docs" } },
    } }));
    let (server, _rx) = fake.start(json!({}));
    let (alpha, beta, gamma) = (
        fake.doc("alpha.py"),
        fake.doc("beta.py"),
        fake.doc("gamma.py"),
    );
    for doc in [&alpha, &beta, &gamma] {
        server.open(doc, "python", 1, "fake text\n");
    }
    assert_eq!(server.resolve(&alpha, 0), None);
    assert!(server.completion(&alpha, at(0, 1), None).is_some());
    assert!(server.completion(&beta, at(0, 1), None).is_some());

    let resolved = server.resolve(&beta, 1).expect("a resolved item");
    assert_eq!(resolved.label, "fakeTwo");
    assert_eq!(resolved.detail.as_deref(), Some("fake resolved detail"));
    assert_eq!(resolved.documentation.as_deref(), Some("fake docs"));
    let received = fake.wait(WAIT, |r| {
        with_method(r, "completionItem/resolve").len() == 1
    });
    assert_eq!(
        with_method(&received, "completionItem/resolve")[0]["params"],
        second_item
    );

    assert!(server.resolve(&alpha, 0).is_some());
    let received = fake.wait(WAIT, |r| {
        with_method(r, "completionItem/resolve").len() == 2
    });
    assert_eq!(
        with_method(&received, "completionItem/resolve")[1]["params"],
        first_item
    );

    assert_eq!(server.resolve(&gamma, 0), None);
    assert_eq!(server.resolve(&alpha, 5), None);
    server.close(&beta);
    assert_eq!(server.resolve(&beta, 0), None);
    let _ = server.hover(&alpha, at(0, 0));
    let received = fake.wait_method("textDocument/hover");
    assert_eq!(with_method(&received, "completionItem/resolve").len(), 2);
    server.shutdown();
}

fn no_settings() -> Value {
    json!({})
}

fn leak(items: Vec<String>) -> &'static [&'static str] {
    let leaked: Vec<&'static str> = items
        .into_iter()
        .map(|s| &*Box::leak(s.into_boxed_str()))
        .collect();
    Box::leak(leaked.into_boxed_slice())
}

#[test]
fn sample_check_drives_the_fake_server() {
    let fake = Fake::new(json!({
        "onOpen": [{ "method": "textDocument/publishDiagnostics", "params": { "uri": "$uri",
            "diagnostics": [{ "range": span_json((1, 0), (1, 5)), "severity": 1,
                "message": "fake sample error" }] } }],
        "replies": { "textDocument/definition": [{ "uri": "file:///fake/sample/alpha.py",
            "range": span_json((0, 4), (0, 9)) }] },
    }));
    let file = fake.root().join("beta.py");
    std::fs::write(&file, "import alpha\nalpha.fake()\n").unwrap();
    let row = Row {
        group: "fake-python",
        name: "Fake Python",
        files: &[("py", "python")],
        programs: &["node"],
        args: leak(vec![
            fake_lsp().to_string_lossy().into_owned(),
            fake.scenario.to_string_lossy().into_owned(),
        ]),
        root_markers: &[],
        topmost_root: false,
        hint: "fake-install fake-python",
        settings: no_settings,
        init_options: no_settings,
    };
    let outcome =
        sample::check(&row, &node(), fake.root(), &file, Some(at(1, 2))).expect("an outcome");
    assert_eq!(
        outcome.diagnostics,
        [Diagnostic {
            range: span((1, 0), (1, 5)),
            severity: Severity::Error,
            message: "fake sample error".to_string(),
            source: None,
            code: None,
        }]
    );
    assert_eq!(
        outcome.definition,
        [Location {
            uri: "file:///fake/sample/alpha.py".to_string(),
            range: span((0, 4), (0, 9))
        }]
    );
    let received = fake.wait_method("exit");
    let opened = with_method(&received, "textDocument/didOpen")[0];
    assert_eq!(opened["params"]["textDocument"]["languageId"], "python");
    let definition = with_method(&received, "textDocument/definition")[0];
    assert_eq!(
        definition["params"]["position"],
        json!({ "line": 1, "character": 2 })
    );
    assert!(index_of(&received, "shutdown") < index_of(&received, "exit"));
}

fn longest_run(text: &str, of: char) -> usize {
    let (mut best, mut run) = (0, 0);
    for c in text.chars() {
        run = if c == of { run + 1 } else { 0 };
        best = best.max(run);
    }
    best
}

#[test]
fn stderr_is_kept_to_the_ring() {
    let fake = Fake::new(json!({ "stderr": 1_000_000 }));
    let (server, _rx) = fake.start(json!({}));
    let deadline = Instant::now() + WAIT;
    let mut run = longest_run(&server.output(), 'e');
    while run < STDERR_RING_BYTES - 16 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
        run = longest_run(&server.output(), 'e');
    }
    assert!(
        run >= STDERR_RING_BYTES - 16,
        "the ring holds {run} B of the error output"
    );
    std::thread::sleep(Duration::from_millis(300));
    let output = server.output();
    let run = longest_run(&output, 'e');
    assert!(
        run <= STDERR_RING_BYTES + 16,
        "the ring holds {run} B of the error output"
    );
    assert!(
        output.len() < 2 * STDERR_RING_BYTES,
        "{} B of output",
        output.len()
    );
    server.shutdown();
}

#[test]
fn children_follow_the_ruling() {
    let fake = Fake::new(json!({ "child": true }));
    let (server, _rx) = fake.start(json!({}));
    let child = child_pid(&fake);
    assert!(alive(child), "the child never ran");
    server.shutdown();
    let gone = gone_within(child, Duration::from_secs(5));
    if !gone {
        kill_child(child);
    }
    assert!(gone, "the child outlived the shutdown");

    let fake = Fake::new(json!({ "child": true }));
    let (server, _rx) = fake.start(json!({}));
    let child = child_pid(&fake);
    assert!(alive(child), "the child never ran");
    drop(server);
    let gone = gone_within(child, Duration::from_secs(5));
    if !gone {
        kill_child(child);
    }
    assert!(gone, "the child outlived the kill");
}

fn pulls_for<'a>(received: &'a [Value], doc: &str) -> Vec<&'a Value> {
    with_method(received, "textDocument/diagnostic")
        .into_iter()
        .filter(|m| m["params"]["textDocument"]["uri"] == doc)
        .collect()
}

fn pull_scenario(provider: bool) -> Value {
    let mut capabilities = json!({
        "textDocumentSync": { "openClose": true, "change": 2, "save": { "includeText": false } },
        "hoverProvider": true,
    });
    if provider {
        capabilities["diagnosticProvider"] =
            json!({ "interFileDependencies": false, "workspaceDiagnostics": false });
    }
    json!({
        "capabilities": capabilities,
        "replies": { "textDocument/diagnostic": { "kind": "full", "items": [{
            "range": span_json((0, 0), (0, 4)), "severity": 2, "message": "fake pulled" }] } },
        "onOpen": [
            { "method": "$/progress", "params": { "token": "fake-load",
                "value": { "kind": "begin", "title": "fake loading" } } },
            { "method": "$/progress", "params": { "token": "fake-load",
                "value": { "kind": "end" } } },
            { "request": true, "method": "workspace/diagnostic/refresh" },
        ],
    })
}

#[test]
fn pulled_diagnostics_become_events() {
    let fake = Fake::new(pull_scenario(true));
    let (server, rx) = fake.start(json!({}));
    let doc = fake.doc("Alpha.cs");
    server.open(&doc, "csharp", 1, "fake text\n");
    let e = event(&rx, WAIT, |e| matches!(e, ServerEvent::Diagnostics { .. }));
    let Some(ServerEvent::Diagnostics {
        uri,
        version,
        items,
    }) = e
    else {
        panic!("no Diagnostics event");
    };
    assert_eq!(uri, doc);
    assert_eq!(version, Some(1));
    assert_eq!(
        items,
        [Diagnostic {
            range: span((0, 0), (0, 4)),
            severity: Severity::Warning,
            message: "fake pulled".to_string(),
            source: None,
            code: None,
        }]
    );
    let received = fake.wait(WAIT, |r| pulls_for(r, &doc).len() >= 2 && answered(1)(r));
    let opened = index_of(&received, "textDocument/didOpen");
    let first_pull = received
        .iter()
        .position(|m| m["method"] == "textDocument/diagnostic")
        .unwrap();
    assert!(opened < first_pull, "{:?}", methods(&received));
    result_null(answer(&received, "fake-1"));

    let mut before = pulls_for(&fake.received(), &doc).len();
    loop {
        std::thread::sleep(Duration::from_millis(1_000));
        let now = pulls_for(&fake.received(), &doc).len();
        if now == before {
            break;
        }
        before = now;
    }
    assert_eq!(server.change(&doc, 2, &[edit((0, 0), (0, 0), "a")]), Ok(()));
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(server.change(&doc, 3, &[edit((0, 0), (0, 0), "b")]), Ok(()));
    let received = fake.wait(WAIT, |r| pulls_for(r, &doc).len() > before);
    let last_change = received
        .iter()
        .rposition(|m| m["method"] == "textDocument/didChange")
        .unwrap();
    let pulls_after: Vec<usize> = received
        .iter()
        .enumerate()
        .filter(|(_, m)| m["method"] == "textDocument/diagnostic")
        .map(|(i, _)| i)
        .filter(|i| *i > last_change)
        .collect();
    assert!(!pulls_after.is_empty(), "{:?}", methods(&received));
    std::thread::sleep(Duration::from_millis(1_000));
    assert_eq!(
        pulls_for(&fake.received(), &doc).len(),
        before + 1,
        "one pull for both changes"
    );
    server.shutdown();

    let fake = Fake::new(pull_scenario(false));
    let (server, _rx) = fake.start(json!({}));
    let doc = fake.doc("Alpha.cs");
    server.open(&doc, "csharp", 1, "fake text\n");
    assert_eq!(server.change(&doc, 2, &[edit((0, 0), (0, 0), "a")]), Ok(()));
    fake.wait(WAIT, answered(1));
    std::thread::sleep(Duration::from_millis(1_000));
    let _ = server.hover(&doc, at(0, 0));
    let received = fake.wait_method("textDocument/hover");
    assert!(
        with_method(&received, "textDocument/diagnostic").is_empty(),
        "{:?}",
        methods(&received)
    );
    server.shutdown();
}
