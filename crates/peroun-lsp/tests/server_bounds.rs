use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, sync_channel};
use std::time::{Duration, Instant};

use peroun_lsp::server::{Server, ServerConfig, ServerEvent};
use peroun_lsp::types::Position;
use serde_json::{Value, json};

const WAIT: Duration = Duration::from_secs(15);

fn node() -> PathBuf {
    let name = if cfg!(windows) { "node.exe" } else { "node" };
    let path = std::env::var_os("PATH").expect("a PATH");
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
        .expect("node on the PATH")
}

/// Long names, without the `\\?\` prefix that `file:` URIs do not want.
fn canonical(path: &Path) -> PathBuf {
    let full = path.canonicalize().unwrap().to_string_lossy().into_owned();
    match full.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => PathBuf::from(full),
    }
}

struct Fake {
    _dir: tempfile::TempDir,
    root: PathBuf,
    log: PathBuf,
}

impl Fake {
    fn start(mut scenario: Value, bound: usize) -> (Fake, Server, Receiver<ServerEvent>) {
        let dir = tempfile::tempdir().unwrap();
        let root = canonical(dir.path());
        let log = root.join("fake-log.jsonl");
        scenario["log"] = json!(log.to_string_lossy());
        let file = root.join("scenario.json");
        std::fs::write(&file, scenario.to_string()).unwrap();
        let fake_lsp =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/editor/fake-lsp.mjs");
        let config = ServerConfig {
            program: node(),
            args: vec![
                fake_lsp.to_string_lossy().into_owned(),
                file.to_string_lossy().into_owned(),
            ],
            root: root.clone(),
            env: std::env::vars().collect(),
            settings: json!({}),
            init_options: json!({}),
            init_timeout: Duration::from_secs(20),
        };
        let (tx, rx) = sync_channel(bound);
        let server = Server::start(config, tx).expect("the fake server starts");
        let ready = Instant::now() + WAIT;
        loop {
            let left = ready.saturating_duration_since(Instant::now());
            match rx.recv_timeout(left).expect("a Ready event") {
                ServerEvent::Ready => break,
                ServerEvent::Exited { reason } => panic!("exited: {reason}"),
                _ => {}
            }
        }
        let fake = Fake {
            _dir: dir,
            root,
            log,
        };
        (fake, server, rx)
    }

    fn doc(&self, name: &str) -> String {
        let path = self.root.join(name);
        std::fs::write(&path, b"fake text\n").unwrap();
        url::Url::from_file_path(&path).unwrap().to_string()
    }

    fn received(&self, method: &str) -> Vec<Value> {
        std::fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter_map(|e| e.get("received").cloned())
            .filter(|m| m["method"] == method)
            .collect()
    }
}

fn published(n: usize) -> Value {
    json!({ "method": "textDocument/publishDiagnostics", "params": { "uri": "$uri",
        "diagnostics": [{ "range": { "start": { "line": 0, "character": 0 },
            "end": { "line": 0, "character": 1 } }, "severity": 1, "message": format!("fake {n}") }] } })
}

#[test]
fn a_full_bounded_channel_holds_the_reader_back_and_loses_nothing() {
    let (fake, server, rx) = Fake::start(
        json!({ "onOpen": (0..40).map(published).collect::<Vec<_>>() }),
        2,
    );
    server.open(&fake.doc("alpha.ts"), "typescript", 1, "fake text\n");
    std::thread::sleep(Duration::from_millis(500));
    let mut messages = Vec::new();
    let deadline = Instant::now() + WAIT;
    while messages.len() < 40 {
        let left = deadline.saturating_duration_since(Instant::now());
        if let ServerEvent::Diagnostics { items, .. } = rx.recv_timeout(left).expect("every event")
        {
            messages.push(items[0].message.clone());
        }
    }
    let want: Vec<String> = (0..40).map(|n| format!("fake {n}")).collect();
    assert_eq!(messages, want);
}

#[test]
fn progress_that_ends_many_times_costs_one_pull() {
    let mut on_open = Vec::new();
    for _ in 0..30 {
        for kind in ["begin", "end"] {
            on_open.push(json!({ "method": "$/progress",
                "params": { "token": "fake-load", "value": { "kind": kind, "title": "fake" } } }));
        }
    }
    let scenario = json!({
        "capabilities": {
            "textDocumentSync": { "openClose": true, "change": 2 },
            "diagnosticProvider": { "interFileDependencies": false, "workspaceDiagnostics": false },
        },
        "replies": { "textDocument/diagnostic": { "kind": "full", "items": [] } },
        "onOpen": on_open,
    });
    let (fake, server, rx) = Fake::start(scenario, 64);
    let drain = std::thread::spawn(move || while rx.recv().is_ok() {});
    server.open(&fake.doc("alpha.ts"), "typescript", 1, "fake text\n");
    let deadline = Instant::now() + WAIT;
    while fake.received("textDocument/diagnostic").len() < 2 {
        assert!(
            Instant::now() < deadline,
            "no pull after the progress ended"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::sleep(Duration::from_millis(800));
    let pulls = fake.received("textDocument/diagnostic").len();
    assert!(pulls <= 3, "{pulls} pulls");
    drop(server);
    drain.join().unwrap();
}

#[test]
fn a_completion_range_off_the_request_line_inserts_at_the_cursor() {
    let range = |line: u32, a: u32, b: u32| json!({ "start": { "line": line, "character": a }, "end": { "line": line, "character": b } });
    let scenario = json!({ "replies": { "textDocument/completion": { "isIncomplete": false, "items": [
        { "label": "fakeFar", "textEdit": { "range": range(0, 0, 4), "newText": "fakeFar" } },
        { "label": "fakeNear", "textEdit": { "range": range(2, 1, 3), "newText": "fakeNear" } },
        { "label": "fakeAhead", "textEdit": { "range": range(2, 5, 6), "newText": "fakeAhead" } },
    ] } } });
    let (fake, server, rx) = Fake::start(scenario, 64);
    let drain = std::thread::spawn(move || while rx.recv().is_ok() {});
    let doc = fake.doc("alpha.ts");
    server.open(&doc, "typescript", 1, "one\ntwo\nthree\n");
    let at = Position {
        line: 2,
        character: 3,
    };
    let list = server
        .completion(&doc, at, None)
        .expect("a completion list");
    let ranges: Vec<bool> = list.items.iter().map(|i| i.range.is_some()).collect();
    assert_eq!(ranges, [false, true, false]);
    assert_eq!(list.items[0].insert, "fakeFar");
    drop(server);
    drain.join().unwrap();
}
