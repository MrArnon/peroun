#![cfg(windows)]
// Temporary diagnostics for the hosted Windows runner; removed before the final commit.
use peroun_pty::{Pty, PtySpec};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

fn snap(out: &Arc<Mutex<Vec<u8>>>, seen: &mut usize, log: &mut String, label: &str) {
    sleep(Duration::from_millis(1500));
    let all = out.lock().unwrap().clone();
    let delta = String::from_utf8_lossy(&all[*seen..]).into_owned();
    *seen = all.len();
    let _ = writeln!(log, "[{label}] {delta:?}");
}

#[test]
fn diag_conpty() {
    let output = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&output);
    let (tx, exit) = channel();
    let spec = PtySpec {
        program: PathBuf::from(env!("CARGO_BIN_EXE_pty_echo")),
        args: vec![],
        cwd: std::env::temp_dir(),
        env: vec![],
        cols: 80,
        rows: 24,
    };
    let pty = Pty::spawn(
        spec,
        move |d| sink.lock().unwrap().extend_from_slice(&d),
        move |c| {
            let _ = tx.send(c);
        },
    )
    .unwrap();
    let mut log = String::new();
    let mut seen = 0;
    snap(&output, &mut seen, &mut log, "start");
    pty.write(b"\x1b[1;1R").unwrap();
    snap(&output, &mut seen, &mut log, "after DSR reply");
    pty.write(b"hello\n").unwrap();
    snap(&output, &mut seen, &mut log, "after hello LF");
    pty.write(b"\r").unwrap();
    snap(&output, &mut seen, &mut log, "after CR");
    pty.write(b"abc\r").unwrap();
    snap(&output, &mut seen, &mut log, "after abc CR");
    pty.write(b"def\r\n").unwrap();
    snap(&output, &mut seen, &mut log, "after def CRLF");
    pty.resize(100, 40).unwrap();
    pty.write(b"size\r").unwrap();
    snap(&output, &mut seen, &mut log, "after resize + size CR");
    let t = Instant::now();
    let r = pty.kill();
    let _ = writeln!(log, "[kill] {r:?}");
    let code = exit.recv_timeout(Duration::from_secs(8));
    let _ = writeln!(log, "[exit] {code:?} after {:?}", t.elapsed());
    panic!("DIAG\n{log}");
}

#[test]
fn diag_env_names() {
    let mut log = String::new();
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().eq_ignore_ascii_case("path") {
            let _ = writeln!(log, "vars_os key: {k:?}");
        }
    }
    let _ = writeln!(
        log,
        "var_os(PATH) set: {}",
        std::env::var_os("PATH").is_some()
    );
    let _ = writeln!(
        log,
        "USERPROFILE={:?} HOME={:?}",
        std::env::var_os("USERPROFILE"),
        std::env::var_os("HOME")
    );
    let out = std::process::Command::new("cmd")
        .args(["/c", "set"])
        .env("PATH", r"C:\Windows\System32")
        .output()
        .unwrap();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        if line.to_ascii_lowercase().starts_with("path=") {
            let _ = writeln!(log, "child sees: {line}");
        }
    }
    panic!("DIAG\n{log}");
}
