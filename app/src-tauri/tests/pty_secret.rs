use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use peroun_lib::{Emit, PtyEvent, PtyHub, PtySpec, Runs, echo_matches};
use tempfile::TempDir;

const CODE: &str = "FAKE-CODE-1234";
const ENTER: &str = "\r";
const WAIT: Duration = Duration::from_secs(20);
const SETTLE: Duration = Duration::from_millis(1_500);

// Modes: "file <out>" writes the line it read to <out>; "quiet" prints `after` once it has read
// a line; "noecho" turns the terminal's echo off first. Each writes <ready> before its read.
const FAKE: &str = r#"
import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { createInterface } from "node:readline";

const [mode, ready, out] = process.argv.slice(2);
if (mode === "noecho") execFileSync("stty", ["-echo"], { stdio: ["inherit", "ignore", "inherit"] });
const lines = createInterface({ input: process.stdin });
lines.once("line", (line) => {
  if (mode === "file") {
    writeFileSync(out, line);
    return;
  }
  process.stdout.write("after\r\n", () => writeFileSync(`${ready}.printed`, "1"));
});
writeFileSync(ready, "1");
setInterval(() => {}, 1_000);
"#;

fn node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join(if cfg!(windows) { "node.exe" } else { "node" }))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

struct Fake {
    dir: TempDir,
}

impl Fake {
    fn new() -> Fake {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("fake-secret-terminal.mjs"), FAKE).unwrap();
        Fake { dir }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn spec(&self, mode: &str) -> PtySpec {
        let arg = |p: PathBuf| p.to_string_lossy().into_owned();
        PtySpec {
            program: node(),
            args: vec![
                arg(self.path("fake-secret-terminal.mjs")),
                mode.to_string(),
                arg(self.path("ready")),
                arg(self.path("read.txt")),
            ],
            cwd: self.dir.path().to_path_buf(),
            env: vec![],
            cols: 80,
            rows: 24,
        }
    }

    fn wait_file(&self, name: &str) -> String {
        let file = self.path(name);
        let deadline = Instant::now() + WAIT;
        loop {
            if let Ok(text) = fs::read_to_string(&file)
                && !text.is_empty()
            {
                return text;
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

struct Sink {
    output: Arc<Mutex<Vec<u8>>>,
}

impl Sink {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.output.lock().unwrap()).into_owned()
    }

    fn wait_for(&self, needle: &str) -> String {
        let deadline = Instant::now() + WAIT;
        loop {
            let text = self.text();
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
}

fn sink() -> (Emit, Sink) {
    let output = Arc::new(Mutex::new(Vec::new()));
    let bytes = Arc::clone(&output);
    let emit: Emit = Arc::new(move |event| {
        if let PtyEvent::Data { data_base64, .. } = event {
            let data = STANDARD.decode(data_base64).unwrap();
            bytes.lock().unwrap().extend_from_slice(&data);
        }
    });
    (emit, Sink { output })
}

fn entered(text: &str) -> String {
    STANDARD.encode(format!("{text}{ENTER}"))
}

// Opens the fake unattached, lets `write` send the code once it reads, and attaches after it
// printed `after`: the output the hub emits on the attach is its backlog.
fn backlog_after(mode: &str, write: impl FnOnce(&PtyHub, &str)) -> String {
    let fake = Fake::new();
    let hub = PtyHub::default();
    let (emit, out) = sink();
    let id = hub
        .open_session("s-secret", fake.spec(mode), emit, Runs::Agent)
        .unwrap();
    fake.wait_file("ready");
    write(&hub, &id);
    fake.wait_file("ready.printed");
    thread::sleep(SETTLE);
    assert!(
        out.text().is_empty(),
        "emitted before attach: {:?}",
        out.text()
    );

    hub.resize(&id, 80, 24).unwrap();
    out.wait_for("after");
    thread::sleep(SETTLE);
    let text = out.text();
    hub.close(&id);
    text
}

#[test]
fn a_secret_write_reaches_the_program() {
    let fake = Fake::new();
    let hub = PtyHub::default();
    let (emit, _out) = sink();
    let id = hub
        .open_session("s-secret-file", fake.spec("file"), emit, Runs::Agent)
        .unwrap();
    hub.resize(&id, 80, 24).unwrap();
    fake.wait_file("ready");
    hub.write_secret(&id, format!("{CODE}{ENTER}").as_bytes())
        .unwrap();
    let read = fake.wait_file("read.txt");
    assert_eq!(read.trim_end(), CODE, "{read:?}");
    hub.close(&id);
}

#[test]
fn a_secret_write_is_never_in_the_backlog() {
    let text = backlog_after("quiet", |hub, id| {
        hub.write_secret(id, format!("{CODE}{ENTER}").as_bytes())
            .unwrap();
    });
    assert!(text.contains("after"), "{text:?}");
    assert!(
        !text.contains(CODE),
        "the echo reached the backlog: {text:?}"
    );
}

#[cfg(unix)]
#[test]
fn an_unechoed_write_drops_nothing() {
    let text = backlog_after("noecho", |hub, id| {
        hub.write_secret(id, format!("{CODE}{ENTER}").as_bytes())
            .unwrap();
    });
    assert!(
        text.contains("after"),
        "the line after an unechoed code was dropped: {text:?}"
    );
    assert!(!text.contains(CODE), "{text:?}");
}

#[test]
fn a_plain_write_is_unchanged() {
    let text = backlog_after("quiet", |hub, id| {
        hub.write(id, &entered(CODE)).unwrap();
    });
    assert!(text.contains(CODE), "a plain write's echo stays: {text:?}");
    assert!(text.contains("after"), "{text:?}");
}

#[test]
fn echo_matches_unix_and_conpty() {
    let written = format!("{CODE}\r");
    let written = written.as_bytes();
    assert!(echo_matches(format!("{CODE}\r\n").as_bytes(), written));
    assert!(echo_matches(
        format!("\x1b[?25l{CODE}\x1b[?25h\r\n").as_bytes(),
        written
    ));
    assert!(!echo_matches(b"other\r\n", written));
}

const OTHER: &str = "FAKE-OTHER-9999";

// Reads one line with the terminal's echo off and writes <ready>.read; once <ready>.go exists it
// prints `first`, then a second and a half later `second`, a line end and `after`.
const SPLIT_FAKE: &str = r#"
import { existsSync, writeFileSync } from "node:fs";

const [first, second, ready] = process.argv.slice(2);
process.stdin.setRawMode(true);
let read = "";
process.stdin.on("data", (chunk) => {
  if (read === null) return;
  read += chunk.toString();
  if (!/[\r\n]/.test(read)) return;
  read = null;
  writeFileSync(`${ready}.read`, "1");
  const go = setInterval(() => {
    if (!existsSync(`${ready}.go`)) return;
    clearInterval(go);
    process.stdout.write(first, () => {
      setTimeout(() => {
        process.stdout.write(`${second}\r\nafter\r\n`, () =>
          writeFileSync(`${ready}.printed`, "1"),
        );
      }, 1_500);
    });
  }, 100);
});
writeFileSync(ready, "1");
setInterval(() => {}, 1_000);
"#;

// The text without its escape sequences, as a screen would show it.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\x1b' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('[') => {
                for c in chars.by_ref() {
                    if ('\x40'..='\x7e').contains(&c) {
                        break;
                    }
                }
            }
            Some(']') => {
                while let Some(c) = chars.next() {
                    if c == '\x07' || (c == '\x1b' && chars.next_if_eq(&'\\').is_some()) {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

// Writes the code as a secret to the unattached fake, attaches, then lets the fake print a line
// in two reads: `first`, then `second` with its line end. Answers the emitted text, plain.
fn split_after_attach(first: &str, second: &str) -> String {
    let fake = Fake::new();
    fs::write(fake.path("fake-split-terminal.mjs"), SPLIT_FAKE).unwrap();
    let arg = |p: PathBuf| p.to_string_lossy().into_owned();
    let spec = PtySpec {
        args: vec![
            arg(fake.path("fake-split-terminal.mjs")),
            first.to_string(),
            second.to_string(),
            arg(fake.path("ready")),
        ],
        ..fake.spec("quiet")
    };
    let hub = PtyHub::default();
    let (emit, out) = sink();
    let id = hub
        .open_session("s-secret-split", spec, emit, Runs::Agent)
        .unwrap();
    fake.wait_file("ready");
    hub.write_secret(&id, format!("{CODE}{ENTER}").as_bytes())
        .unwrap();
    fake.wait_file("ready.read");
    thread::sleep(SETTLE);

    hub.resize(&id, 80, 24).unwrap();
    thread::sleep(SETTLE);
    fs::write(fake.path("ready.go"), "1").unwrap();
    fake.wait_file("ready.printed");
    out.wait_for("after");
    thread::sleep(SETTLE);
    let text = plain(&out.text());
    hub.close(&id);
    text
}

#[cfg(windows)]
#[test]
fn a_repaint_split_across_two_reads_is_cut() {
    let text = split_after_attach("FAKE-CO", "DE-1234");
    assert!(text.contains("after"), "{text:?}");
    assert!(!text.contains(CODE), "the split echo was kept: {text:?}");
    assert!(
        !text.contains("FAKE-CO") && !text.contains("DE-1234"),
        "a part of the split echo was kept: {text:?}"
    );
}

#[test]
fn a_split_line_without_the_code_is_kept() {
    let text = split_after_attach("FAKE-OT", "HER-9999");
    assert!(
        text.contains(OTHER),
        "a split line without the code was not kept whole: {text:?}"
    );
    assert!(text.contains("after"), "{text:?}");
    assert!(!text.contains(CODE), "{text:?}");
}
