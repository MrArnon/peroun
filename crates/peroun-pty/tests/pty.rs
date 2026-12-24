use peroun_pty::{Pty, PtySpec};
use std::cell::Cell;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

// What a terminal sends for the Enter key. ConPTY ignores a bare line feed; a Unix pty maps the
// carriage return to a line feed.
const ENTER: &str = "\r";
// ConPTY asks for the cursor position before it shows any output, and waits for the answer.
const CURSOR_QUERY: &str = "\x1b[6n";

struct Harness {
    pty: Pty,
    output: Arc<Mutex<Vec<u8>>>,
    exit: Receiver<Option<i32>>,
    answered: Cell<usize>,
}

impl Harness {
    fn send(&self, line: &str) {
        self.pty.write(format!("{line}{ENTER}").as_bytes()).unwrap();
    }

    fn wait_for(&self, needle: &str) -> String {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let text = String::from_utf8_lossy(&self.output.lock().unwrap()).into_owned();
            let asked = text.matches(CURSOR_QUERY).count();
            while self.answered.get() < asked {
                self.pty.write(b"\x1b[1;1R").unwrap();
                self.answered.set(self.answered.get() + 1);
            }
            if text.contains(needle) {
                return text;
            }
            assert!(
                Instant::now() < deadline,
                "timed out waiting for {needle:?}, got {text:?}"
            );
            sleep(Duration::from_millis(20));
        }
    }
}

fn start(cols: u16, rows: u16) -> Harness {
    let cwd = std::env::temp_dir();
    let spec = PtySpec {
        program: PathBuf::from(env!("CARGO_BIN_EXE_pty_echo")),
        args: vec![],
        cwd,
        env: vec![],
        cols,
        rows,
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
    .expect("spawn pty_echo");
    Harness {
        pty,
        output,
        exit,
        answered: Cell::new(0),
    }
}

#[test]
fn echoes_uppercased() {
    let h = start(80, 24);
    h.wait_for("ready");
    h.send("hello");
    h.wait_for("HELLO");
    h.send("exit");
    let _ = h.exit.recv_timeout(Duration::from_secs(5));
}

#[test]
fn resize_reported() {
    let h = start(80, 24);
    h.wait_for("ready");
    h.pty.resize(100, 40).unwrap();
    h.send("size");
    h.wait_for("size 100x40");
    h.send("exit");
    let _ = h.exit.recv_timeout(Duration::from_secs(5));
}

#[test]
fn exit_code_reported() {
    let h = start(80, 24);
    h.wait_for("ready");
    h.send("exit");
    let code = h
        .exit
        .recv_timeout(Duration::from_secs(5))
        .expect("on_exit called after exit");
    assert_eq!(code, Some(0));
}

#[test]
fn kill_stops_process() {
    let h = start(80, 24);
    h.wait_for("ready");
    h.pty.kill().unwrap();
    h.exit
        .recv_timeout(Duration::from_secs(5))
        .expect("on_exit called after kill");
}
