#![cfg(unix)]

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use peroun_lib::{Emit, PtyEvent, PtyHub, PtySpec, Runs};
use tempfile::TempDir;

const CODE: &str = "FAKE-CODE-1234";
const OTHER: &str = "FAKE-OTHER-0000";
const WAIT: Duration = Duration::from_secs(20);
const SETTLE: Duration = Duration::from_millis(1_500);

// Reads one line with the terminal's echo off, then prints `Code: <shown>` and 6,000 dots on a
// line it leaves open, past the 4 KiB look; a second later it ends that line and prints `after`.
const FAKE: &str = r#"
import { writeFileSync } from "node:fs";

const [shown, ready] = process.argv.slice(2);
process.stdin.setRawMode(true);
let read = "";
process.stdin.on("data", (chunk) => {
  if (read === null) return;
  read += chunk.toString();
  if (!/[\r\n]/.test(read)) return;
  read = null;
  process.stdout.write(`Code: ${shown}${".".repeat(6000)}`, () => {
    setTimeout(() => {
      process.stdout.write("\r\nafter\r\n", () => writeFileSync(`${ready}.printed`, "1"));
    }, 1_000);
  });
});
writeFileSync(ready, "1");
setInterval(() => {}, 1_000);
"#;

fn node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join("node"))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

struct Fake {
    dir: TempDir,
}

impl Fake {
    fn new() -> Fake {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("fake-open-line-terminal.mjs"), FAKE).unwrap();
        Fake { dir }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn spec(&self, shown: &str) -> PtySpec {
        let arg = |p: PathBuf| p.to_string_lossy().into_owned();
        PtySpec {
            program: node(),
            args: vec![
                arg(self.path("fake-open-line-terminal.mjs")),
                shown.to_string(),
                arg(self.path("ready")),
            ],
            cwd: self.dir.path().to_path_buf(),
            env: vec![],
            cols: 80,
            rows: 24,
        }
    }

    fn wait_file(&self, name: &str) {
        let file = self.path(name);
        let deadline = Instant::now() + WAIT;
        loop {
            if let Ok(text) = fs::read_to_string(&file)
                && !text.is_empty()
            {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "{} never written",
                file.display()
            );
            thread::sleep(Duration::from_millis(20));
        }
    }
}

fn sink() -> (Emit, Arc<Mutex<Vec<u8>>>) {
    let output = Arc::new(Mutex::new(Vec::new()));
    let bytes = Arc::clone(&output);
    let emit: Emit = Arc::new(move |event| {
        if let PtyEvent::Data { data_base64, .. } = event {
            let data = STANDARD.decode(data_base64).unwrap();
            bytes.lock().unwrap().extend_from_slice(&data);
        }
    });
    (emit, output)
}

fn text(output: &Mutex<Vec<u8>>) -> String {
    String::from_utf8_lossy(&output.lock().unwrap()).into_owned()
}

// Writes the code as a secret to the unattached fake, which prints `shown` on an open line, then
// attaches: the output the hub emits on the attach is its backlog.
fn backlog_with_open_line(shown: &str) -> String {
    let fake = Fake::new();
    let hub = PtyHub::default();
    let (emit, output) = sink();
    let id = hub
        .open_session("s-open-line", fake.spec(shown), emit, Runs::Agent)
        .unwrap();
    fake.wait_file("ready");
    hub.write_secret(&id, format!("{CODE}\r").as_bytes())
        .unwrap();
    fake.wait_file("ready.printed");
    thread::sleep(SETTLE);
    assert!(
        text(&output).is_empty(),
        "emitted before attach: {:?}",
        text(&output)
    );

    hub.resize(&id, 80, 24).unwrap();
    let deadline = Instant::now() + WAIT;
    while !text(&output).contains("after") {
        assert!(
            Instant::now() < deadline,
            "the backlog never arrived: {:?}",
            text(&output)
        );
        thread::sleep(Duration::from_millis(20));
    }
    thread::sleep(SETTLE);
    let backlog = text(&output);
    hub.close(&id);
    backlog
}

#[test]
fn an_echo_on_an_open_line_past_the_look_is_cut() {
    let backlog = backlog_with_open_line(CODE);
    assert!(backlog.contains("after"), "{backlog:?}");
    assert!(
        !backlog.contains(CODE),
        "the echo on an open line stayed in the backlog: {backlog:?}"
    );
}

#[test]
fn an_open_line_without_the_code_stays() {
    let backlog = backlog_with_open_line(OTHER);
    assert!(
        backlog.contains(&format!("Code: {OTHER}")),
        "an open line without the code was cut: {backlog:?}"
    );
    assert!(backlog.contains("after"), "{backlog:?}");
    assert!(!backlog.contains(CODE), "{backlog:?}");
}
