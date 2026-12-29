#![cfg(unix)]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use peroun_lib::{Emit, PtyHub, PtySpec, Runs};

fn sh(script: &str) -> PtySpec {
    PtySpec {
        program: PathBuf::from("/bin/sh"),
        args: vec!["-c".into(), script.into()],
        cwd: std::env::temp_dir(),
        env: vec![],
        cols: 80,
        rows: 24,
    }
}

fn alive(pid: &str) -> bool {
    std::process::Command::new("kill")
        .args(["-0", pid])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn flood(hub: &PtyHub, id: &str, limit: usize) -> Option<String> {
    let chunk = STANDARD.encode(vec![b'x'; 64 * 1024]);
    (0..limit).find_map(|_| hub.write(id, &chunk).err())
}

#[test]
fn close_kills_child_while_writer_is_blocked() {
    let dir = tempfile::tempdir().unwrap();
    let pid_file = dir.path().join("pid");
    let script = format!("echo $$ > '{}'; exec sleep 60", pid_file.display());
    let hub = PtyHub::default();
    let emit: Emit = Arc::new(|_| {});
    let id = hub
        .open_session("s", sh(&script), emit, Runs::Agent)
        .unwrap();
    hub.resize(&id, 80, 24).unwrap();

    let deadline = Instant::now() + Duration::from_secs(5);
    let pid = loop {
        if let Ok(p) = std::fs::read_to_string(&pid_file)
            && !p.trim().is_empty()
        {
            break p.trim().to_string();
        }
        assert!(Instant::now() < deadline, "child never started");
        std::thread::sleep(Duration::from_millis(20));
    };

    flood(&hub, &id, 200);
    std::thread::sleep(Duration::from_millis(200));
    hub.close(&id);

    let deadline = Instant::now() + Duration::from_secs(8);
    while alive(&pid) {
        assert!(Instant::now() < deadline, "child {pid} still running");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn write_queue_is_bounded() {
    let hub = PtyHub::default();
    let emit: Emit = Arc::new(|_| {});
    let id = hub
        .open_session("s", sh("exec sleep 60"), emit, Runs::Agent)
        .unwrap();
    hub.resize(&id, 80, 24).unwrap();

    let err = flood(&hub, &id, 20_000).expect("queue never filled");
    assert!(err.contains("not reading input"), "{err}");
    hub.close(&id);
}

#[test]
fn write_to_exited_terminal_fails() {
    let hub = PtyHub::default();
    let emit: Emit = Arc::new(|_| {});
    let id = hub
        .open_session("s", sh("exit 0"), emit, Runs::Agent)
        .unwrap();
    hub.resize(&id, 80, 24).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while hub.list().iter().all(|i| i.exited.is_none()) {
        assert!(Instant::now() < deadline, "never exited");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(hub.write(&id, &STANDARD.encode("x")).is_err());
    hub.close(&id);
}
