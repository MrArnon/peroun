use simargl_pty::{Pty, PtySpec};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

struct Harness {
    pty: Pty,
    output: Arc<Mutex<Vec<u8>>>,
    exit: Receiver<Option<i32>>,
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
    Harness { pty, output, exit }
}

fn wait_for(output: &Arc<Mutex<Vec<u8>>>, needle: &str) -> String {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let text = String::from_utf8_lossy(&output.lock().unwrap()).into_owned();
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

#[test]
fn echoes_uppercased() {
    let h = start(80, 24);
    wait_for(&h.output, "ready");
    h.pty.write(b"hello\n").unwrap();
    wait_for(&h.output, "HELLO");
    h.pty.write(b"exit\n").unwrap();
    let _ = h.exit.recv_timeout(Duration::from_secs(5));
}

#[test]
fn resize_reported() {
    let h = start(80, 24);
    wait_for(&h.output, "ready");
    h.pty.resize(100, 40).unwrap();
    h.pty.write(b"size\n").unwrap();
    wait_for(&h.output, "size 100x40");
    h.pty.write(b"exit\n").unwrap();
    let _ = h.exit.recv_timeout(Duration::from_secs(5));
}

#[test]
fn exit_code_reported() {
    let h = start(80, 24);
    wait_for(&h.output, "ready");
    h.pty.write(b"exit\n").unwrap();
    let code = h
        .exit
        .recv_timeout(Duration::from_secs(5))
        .expect("on_exit called after exit");
    assert_eq!(code, Some(0));
}

#[test]
fn kill_stops_process() {
    let h = start(80, 24);
    wait_for(&h.output, "ready");
    h.pty.kill().unwrap();
    h.exit
        .recv_timeout(Duration::from_secs(5))
        .expect("on_exit called after kill");
}
