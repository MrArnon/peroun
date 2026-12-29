use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use peroun_lib::{Emit, PtyEvent, PtyHub, PtySpec, Runs};

// ConPTY asks for the cursor position and holds its output until a terminal answers.
const CURSOR_QUERY: &str = "\x1b[6n";
const CURSOR_ANSWER: &str = "\x1b[1;1R";
const ENTER: &str = "\r";

fn node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join(if cfg!(windows) { "node.exe" } else { "node" }))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

fn spec(args: &[&str]) -> PtySpec {
    let script = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fake-terminal.mjs");
    let mut all = vec![script.to_string_lossy().into_owned()];
    all.extend(args.iter().map(|a| a.to_string()));
    PtySpec {
        program: node(),
        args: all,
        cwd: std::env::temp_dir(),
        env: vec![],
        cols: 80,
        rows: 24,
    }
}

struct Sink {
    output: Arc<Mutex<Vec<u8>>>,
    exits: Receiver<Option<i32>>,
}

fn sink() -> (Emit, Sink) {
    let output = Arc::new(Mutex::new(Vec::new()));
    let bytes = Arc::clone(&output);
    let (tx, exits) = channel();
    let emit: Emit = Arc::new(move |event| match event {
        PtyEvent::Data { data_base64, .. } => {
            let data = STANDARD.decode(data_base64).unwrap();
            bytes.lock().unwrap().extend_from_slice(&data);
        }
        PtyEvent::Exit { code, .. } => {
            let _ = tx.send(code);
        }
    });
    (emit, Sink { output, exits })
}

impl Sink {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.output.lock().unwrap()).into_owned()
    }

    fn wait_for(&self, hub: &PtyHub, id: &str, needle: &str) -> String {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut answered = 0;
        loop {
            let text = self.text();
            while answered < text.matches(CURSOR_QUERY).count() {
                let _ = hub.write(id, &STANDARD.encode(CURSOR_ANSWER));
                answered += 1;
            }
            if text.contains(needle) {
                return text;
            }
            assert!(
                Instant::now() < deadline,
                "{needle:?} never arrived: {text:?}"
            );
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn exit(&self) -> Option<i32> {
        self.exits
            .recv_timeout(Duration::from_secs(10))
            .expect("no exit event")
    }
}

fn send(hub: &PtyHub, id: &str, line: &str) {
    hub.write(id, &STANDARD.encode(format!("{line}{ENTER}")))
        .unwrap();
}

fn listed_exit(hub: &PtyHub, id: &str) -> Option<i32> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let info = hub.list().into_iter().find(|i| i.id == id).unwrap();
        if info.exited.is_some() {
            return info.exited;
        }
        assert!(Instant::now() < deadline, "exit never listed");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
#[cfg_attr(
    windows,
    ignore = "the line program does not exit under the hosted runner's pseudo-console; peroun-pty covers exit codes there"
)]
fn a_session_terminal_answers_input_and_reports_its_exit_code() {
    let hub = PtyHub::default();
    let (emit, out) = sink();
    let id = hub
        .open_session("s-portable", spec(&[]), emit, Runs::Agent)
        .unwrap();
    hub.resize(&id, 100, 30).unwrap();
    out.wait_for(&hub, &id, "ready");

    send(&hub, &id, "hello-there");
    out.wait_for(&hub, &id, "HELLO-THERE");
    send(&hub, &id, "quit 3");
    assert_eq!(out.exit(), Some(3));

    assert_eq!(listed_exit(&hub, &id), Some(3));
    let info = hub.list().into_iter().find(|i| i.id == id).unwrap();
    assert_eq!(info.session_id, "s-portable");
    assert_eq!(info.title, None);
    let err = hub.write(&id, &STANDARD.encode("x")).unwrap_err();
    assert_eq!(err, format!("terminal {id} has exited"));

    hub.close(&id);
    assert!(hub.list().iter().all(|i| i.id != id));
}

#[test]
#[cfg_attr(
    windows,
    ignore = "the line program does not exit under the hosted runner's pseudo-console; peroun-pty covers exit codes there"
)]
fn output_and_exit_before_the_first_resize_are_held_for_it() {
    let hub = PtyHub::default();
    let (emit, out) = sink();
    let id = hub
        .open_session("s-early", spec(&["early", "4"]), emit, Runs::Agent)
        .unwrap();

    assert_eq!(listed_exit(&hub, &id), Some(4));
    thread::sleep(Duration::from_millis(200));
    assert!(
        out.text().is_empty(),
        "emitted before attach: {:?}",
        out.text()
    );
    assert!(out.exits.try_recv().is_err(), "exit emitted before attach");

    hub.resize(&id, 80, 24).unwrap();
    assert_eq!(out.exit(), Some(4));
    if cfg!(unix) {
        assert!(out.text().contains("early-output"), "{:?}", out.text());
    }
    hub.resize(&id, 90, 24).unwrap();
    assert!(out.exits.try_recv().is_err(), "exit emitted twice");
    hub.close(&id);
}

#[test]
fn command_terminals_report_to_the_command_sink_with_their_title() {
    let hub = PtyHub::default();
    let (emit, out) = sink();
    hub.set_command_emit(emit);
    let command = hub
        .open_command(spec(&[]), "Install: demo".into(), Runs::Shell)
        .unwrap();
    let (session_emit, session_out) = sink();
    let session = hub
        .open_session("s-plain", spec(&[]), session_emit, Runs::Agent)
        .unwrap();
    hub.resize(&command, 80, 24).unwrap();
    out.wait_for(&hub, &command, "ready");
    assert!(session_out.text().is_empty(), "{:?}", session_out.text());

    let listed = hub.list();
    let titled = listed.iter().find(|i| i.id == command).unwrap();
    assert_eq!(titled.title.as_deref(), Some("Install: demo"));
    assert_eq!(titled.session_id, "");
    let wire = serde_json::to_value(titled).unwrap();
    assert_eq!(wire["title"], "Install: demo");
    assert_eq!(wire["sessionId"], "");
    let plain = listed.iter().find(|i| i.id == session).unwrap();
    let wire = serde_json::to_value(plain).unwrap();
    assert!(!wire.as_object().unwrap().contains_key("title"), "{wire}");

    send(&hub, &command, "quit 0");
    assert_eq!(out.exit(), Some(0));
    hub.close_all();
    assert!(hub.list().is_empty());
}

#[test]
fn a_command_that_cannot_start_names_its_program() {
    let hub = PtyHub::default();
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("no-such-program");
    let mut bad = spec(&[]);
    bad.program = missing.clone();
    let err = hub
        .open_command(bad, "Install: demo".into(), Runs::Shell)
        .unwrap_err();
    assert!(
        err.starts_with(&format!("could not start {}: ", missing.display())),
        "{err}"
    );
    assert!(hub.list().is_empty());
}

#[test]
fn unknown_terminals_and_bad_input_are_refused() {
    let hub = PtyHub::default();
    assert_eq!(
        hub.write("pty-404", &STANDARD.encode("x")).unwrap_err(),
        "unknown terminal pty-404"
    );
    assert_eq!(
        hub.resize("pty-404", 80, 24).unwrap_err(),
        "unknown terminal pty-404"
    );
    hub.close("pty-404");

    let (emit, out) = sink();
    let id = hub
        .open_session("s-bad", spec(&[]), emit, Runs::Agent)
        .unwrap();
    hub.resize(&id, 80, 24).unwrap();
    out.wait_for(&hub, &id, "ready");
    assert!(hub.write(&id, "not base64!").is_err());
    send(&hub, &id, "still-here");
    out.wait_for(&hub, &id, "STILL-HERE");
    hub.close(&id);
    assert_eq!(
        hub.write(&id, &STANDARD.encode("x")).unwrap_err(),
        format!("unknown terminal {id}")
    );
}

#[test]
fn close_all_stops_every_terminal() {
    let hub = PtyHub::default();
    let mut sinks = Vec::new();
    for n in 0..3 {
        let (emit, out) = sink();
        let id = hub
            .open_session(&format!("s-{n}"), spec(&[]), emit, Runs::Agent)
            .unwrap();
        hub.resize(&id, 80, 24).unwrap();
        out.wait_for(&hub, &id, "ready");
        sinks.push(out);
    }
    let ids: Vec<String> = hub.list().into_iter().map(|i| i.id).collect();
    assert_eq!(ids.len(), 3);
    let mut sorted = ids.clone();
    sorted.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
    assert_eq!(ids, sorted);

    hub.close_all();
    assert!(hub.list().is_empty());
    for out in &sinks {
        out.exits
            .recv_timeout(Duration::from_secs(10))
            .expect("a terminal kept running after close_all");
    }
}
