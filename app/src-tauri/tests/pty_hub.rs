#![cfg(unix)]
#![allow(clippy::type_complexity)]

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use peroun_lib::{Emit, PtyEvent, PtyHub, PtySpec, Runs};

fn spec(program: &str, args: &[&str]) -> PtySpec {
    PtySpec {
        program: PathBuf::from(program),
        args: args.iter().map(|a| a.to_string()).collect(),
        cwd: std::env::temp_dir(),
        env: vec![],
        cols: 80,
        rows: 24,
    }
}

fn collector() -> (Emit, Arc<Mutex<Vec<u8>>>, Receiver<Option<i32>>) {
    let output = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&output);
    let (tx, rx) = channel();
    let emit: Emit = Arc::new(move |event| match event {
        PtyEvent::Data { data_base64, .. } => {
            let bytes = STANDARD.decode(data_base64).unwrap();
            sink.lock().unwrap().extend_from_slice(&bytes);
        }
        PtyEvent::Exit { code, .. } => {
            let _ = tx.send(code);
        }
    });
    (emit, output, rx)
}

fn text(output: &Arc<Mutex<Vec<u8>>>) -> String {
    String::from_utf8_lossy(&output.lock().unwrap()).into_owned()
}

#[test]
fn writes_keep_order_under_concurrency() {
    const THREADS: usize = 4;
    const PER_THREAD: usize = 25;

    let hub = Arc::new(PtyHub::default());
    let (emit, output, _exit) = collector();
    let id = hub
        .open_session("s-order", spec("/bin/cat", &[]), emit, Runs::Agent)
        .unwrap();
    hub.resize(&id, 80, 24).unwrap();

    let workers: Vec<_> = (0..THREADS)
        .map(|t| {
            let hub = Arc::clone(&hub);
            let id = id.clone();
            thread::spawn(move || {
                for n in 0..PER_THREAD {
                    let line = format!("T{t}-L{n:03}\n");
                    hub.write(&id, &STANDARD.encode(line)).unwrap();
                }
            })
        })
        .collect();
    for w in workers {
        w.join().unwrap();
    }

    let last = format!("T{}-L{:03}", THREADS - 1, PER_THREAD - 1);
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut seen = text(&output);
    while Instant::now() < deadline {
        seen = text(&output);
        let complete = (0..THREADS).all(|t| seen.contains(&format!("T{t}-L{:03}", PER_THREAD - 1)));
        if complete {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    assert!(seen.contains(&last), "output incomplete: {seen:?}");

    for t in 0..THREADS {
        let mut cursor = 0;
        for n in 0..PER_THREAD {
            let needle = format!("T{t}-L{n:03}");
            let pos = seen[cursor..]
                .find(&needle)
                .unwrap_or_else(|| panic!("{needle} missing or out of order in {seen:?}"));
            cursor += pos + needle.len();
        }
    }
    hub.close(&id);
}

#[test]
fn list_shows_exited_code() {
    let hub = PtyHub::default();
    let (emit, _output, exit) = collector();
    let id = hub
        .open_session(
            "s-exit",
            spec("/bin/sh", &["-c", "exit 3"]),
            emit,
            Runs::Agent,
        )
        .unwrap();
    hub.resize(&id, 80, 24).unwrap();

    assert_eq!(exit.recv_timeout(Duration::from_secs(5)).unwrap(), Some(3));

    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let listed = hub.list();
        if let Some(info) = listed.iter().find(|i| i.id == id) {
            assert_eq!(info.session_id, "s-exit");
            if info.exited == Some(3) {
                break;
            }
        }
        assert!(
            Instant::now() < deadline,
            "exit code never listed: {listed:?}"
        );
        thread::sleep(Duration::from_millis(20));
    }

    hub.close(&id);
    assert!(hub.list().iter().all(|i| i.id != id));
}
