#![cfg(windows)]

use peroun_pty::{Pty, PtySpec};
use peroun_winproc::{Started, started};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// ConPTY asks for the cursor position before it shows any output, and waits for the answer.
const CURSOR_QUERY: &str = "\x1b[6n";
const POLL: Duration = Duration::from_millis(100);
// A loaded hosted runner can take long to start two node processes.
const WITHIN: Duration = Duration::from_secs(90);
const EXIT_WITHIN: Duration = Duration::from_secs(60);

const SPAWN_JS: &str = r#"const { spawn } = require("node:child_process");
const path = require("node:path");
const child = spawn(process.execPath, [path.join(__dirname, "sleeper.js"), process.argv[2]], {
  detached: true,
  windowsHide: true,
  stdio: "ignore",
});
child.unref();
"#;

const SLEEPER_JS: &str = r#"const fs = require("node:fs");
fs.writeFileSync(process.argv[2], String(process.pid));
setTimeout(() => {}, 600000);
"#;

// Ends a grandchild a failed test left running, then removes the folder.
struct Scratch {
    dir: PathBuf,
    pid_file: PathBuf,
    seen: Cell<Option<(u32, u64)>>,
}

impl Scratch {
    fn new(name: &str) -> Scratch {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "peroun-pty-tree-{name}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("spawn.js"), SPAWN_JS).unwrap();
        std::fs::write(dir.join("sleeper.js"), SLEEPER_JS).unwrap();
        let pid_file = dir.join("grandchild.pid");
        Scratch {
            dir,
            pid_file,
            seen: Cell::new(None),
        }
    }

    fn detached_line(&self) -> String {
        format!(
            r#"node "{}" "{}""#,
            self.dir.join("spawn.js").display(),
            self.pid_file.display()
        )
    }

    fn attached_line(&self) -> String {
        format!(
            r#"start "" /b %SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe -NoProfile -NonInteractive -Command "Set-Content -Path '{}' -Value $PID; Start-Sleep -Seconds 600""#,
            self.pid_file.display()
        )
    }

    fn script(&self, lines: &[String]) -> PathBuf {
        let path = self.dir.join("tab.cmd");
        let mut text = lines.join("\r\n");
        text.push_str("\r\n");
        std::fs::write(&path, text).unwrap();
        path
    }

    fn read_pid(&self) -> Option<u32> {
        let text = std::fs::read_to_string(&self.pid_file).ok()?;
        text.trim().trim_start_matches('\u{feff}').parse().ok()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let alive = match self.seen.get() {
            Some((pid, at)) => (started(pid) == Started::At(at)).then_some(pid),
            None => self
                .read_pid()
                .filter(|&pid| matches!(started(pid), Started::At(_))),
        };
        if let Some(pid) = alive {
            let _ = Command::new("taskkill.exe")
                .args(["/PID", &pid.to_string(), "/F"])
                .output();
            sleep(Duration::from_millis(500));
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

struct Tab {
    pty: Pty,
    output: Arc<Mutex<Vec<u8>>>,
    exit: Receiver<Option<i32>>,
    answered: Cell<usize>,
}

impl Tab {
    fn open(script: &Path) -> Tab {
        let system_root = std::env::var_os("SystemRoot").expect("SystemRoot is not set");
        let spec = PtySpec {
            program: PathBuf::from(system_root).join("System32").join("cmd.exe"),
            args: vec![
                "/d".to_string(),
                "/c".to_string(),
                script.display().to_string(),
            ],
            cwd: std::env::temp_dir(),
            env: vec![],
            cols: 80,
            rows: 24,
        };
        let output = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&output);
        let (tx, exit) = channel();
        let pty = Pty::spawn(
            spec,
            move |data| sink.lock().unwrap().extend_from_slice(&data),
            move |code| {
                let _ = tx.send(code);
            },
        )
        .expect("spawn cmd.exe in a pseudo console");
        Tab {
            pty,
            output,
            exit,
            answered: Cell::new(0),
        }
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.output.lock().unwrap()).into_owned()
    }

    fn answer_cursor_queries(&self) {
        let asked = self.text().matches(CURSOR_QUERY).count();
        while self.answered.get() < asked {
            let _ = self.pty.write(b"\x1b[1;1R");
            self.answered.set(self.answered.get() + 1);
        }
    }

    fn wait_for_grandchild(&self, scratch: &Scratch) -> (u32, u64) {
        let deadline = Instant::now() + WITHIN;
        loop {
            self.answer_cursor_queries();
            if let Some(pid) = scratch.read_pid()
                && let Started::At(at) = started(pid)
            {
                scratch.seen.set(Some((pid, at)));
                return (pid, at);
            }
            assert!(
                Instant::now() < deadline,
                "no live grandchild pid in {} within {WITHIN:?}; output {:?}",
                scratch.pid_file.display(),
                self.text()
            );
            sleep(POLL);
        }
    }

    fn wait_for_exit(&self) -> Instant {
        let deadline = Instant::now() + EXIT_WITHIN;
        loop {
            self.answer_cursor_queries();
            if self.exit.recv_timeout(POLL).is_ok() {
                return Instant::now();
            }
            assert!(
                Instant::now() < deadline,
                "on_exit did not run within {EXIT_WITHIN:?}; output {:?}",
                self.text()
            );
        }
    }
}

fn assert_gone_within_30s(pid: u32, at: u64, what: &str) {
    let deadline = Instant::now() + WITHIN;
    loop {
        match started(pid) {
            Started::Gone => return,
            Started::At(other) if other != at => return,
            _ => {}
        }
        assert!(
            Instant::now() < deadline,
            "{what} (pid {pid}) still runs {WITHIN:?} later"
        );
        sleep(POLL);
    }
}

fn wait_a_little() -> String {
    "PING.EXE -n 3 127.0.0.1 >nul".to_string()
}

#[test]
fn killing_a_terminal_ends_its_tree() {
    let scratch = Scratch::new("kill");
    let script = scratch.script(&[
        wait_a_little(),
        scratch.detached_line(),
        "PING.EXE -n 600 127.0.0.1 >nul".to_string(),
    ]);
    let tab = Tab::open(&script);
    let (pid, at) = tab.wait_for_grandchild(&scratch);
    tab.pty.kill().expect("kill the terminal");
    assert_gone_within_30s(pid, at, "the detached grandchild after kill()");
}

#[test]
fn a_terminal_that_exits_keeps_its_children_until_dropped() {
    let scratch = Scratch::new("exit-keep");
    let script = scratch.script(&[
        wait_a_little(),
        scratch.detached_line(),
        "exit 0".to_string(),
    ]);
    let tab = Tab::open(&script);
    let exited = tab.wait_for_exit();
    let (pid, at) = tab.wait_for_grandchild(&scratch);
    sleep((exited + Duration::from_secs(2)).saturating_duration_since(Instant::now()));
    assert_eq!(
        started(pid),
        Started::At(at),
        "the detached grandchild ended 2 s after its shell exited, while the tab was open"
    );
    drop(tab);
}

#[test]
fn a_dropped_terminal_ends_what_its_shell_left() {
    let scratch = Scratch::new("exit-drop");
    let script = scratch.script(&[
        wait_a_little(),
        scratch.detached_line(),
        "exit 0".to_string(),
    ]);
    let tab = Tab::open(&script);
    let exited = tab.wait_for_exit();
    let (pid, at) = tab.wait_for_grandchild(&scratch);
    sleep((exited + Duration::from_secs(2)).saturating_duration_since(Instant::now()));
    assert_eq!(
        started(pid),
        Started::At(at),
        "the detached grandchild ended 2 s after its shell exited, while the tab was open"
    );
    drop(tab);
    assert_gone_within_30s(pid, at, "the detached grandchild after the Pty was dropped");
}

#[test]
fn an_attached_grandchild_ends_with_the_tab() {
    let scratch = Scratch::new("attached");
    let script = scratch.script(&[
        wait_a_little(),
        scratch.attached_line(),
        "exit 0".to_string(),
    ]);
    let tab = Tab::open(&script);
    let (pid, at) = tab.wait_for_grandchild(&scratch);
    drop(tab);
    assert_gone_within_30s(pid, at, "the attached grandchild after the Pty was dropped");
}
