//! A stand-in for the owner's query tool, driven by `FAKE_TOOL_*` variables.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const SENTINEL: &str = "[{\"l\":\"peroun-locked\"}]";
// Bounds a fake the host failed to stop, so no test leaves a process behind for long.
const LIFETIME: Duration = Duration::from_secs(300);

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args == ["--version"] {
        println!("{}", version());
        return;
    }
    let mode = var("FAKE_TOOL_MODE").unwrap_or_else(|| "result".to_string());
    if mode == "hang-child" {
        idle();
        return;
    }
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    log(&args, &input);
    let code = run(&mode, &input);
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    std::process::exit(code);
}

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

// `tool_with` passes no test variables, so a copy may carry its version in `<name>.version`.
fn version() -> String {
    if let Some(v) = var("FAKE_TOOL_VERSION") {
        return v;
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| std::fs::read_to_string(exe.with_extension("version")).ok())
        .map(|v| v.trim().to_string())
        .unwrap_or_else(|| "v1.4.4 fake000000".to_string())
}

fn log(args: &[String], input: &str) {
    let Some(path) = var("FAKE_TOOL_LOG") else {
        return;
    };
    let env: serde_json::Map<String, serde_json::Value> = std::env::vars_os()
        .map(|(k, v)| {
            let value = v.to_string_lossy().into_owned();
            (k.to_string_lossy().into_owned(), value.into())
        })
        .collect();
    let init = args
        .iter()
        .position(|a| a == "-init")
        .and_then(|i| args.get(i + 1))
        .and_then(|p| std::fs::read_to_string(p).ok());
    let cwd = std::env::current_dir()
        .map(|d| d.to_string_lossy().into_owned())
        .unwrap_or_default();
    let line = serde_json::json!({
        "args": args, "env": env, "cwd": cwd, "stdin": input,
        "pid": std::process::id(), "init": init,
    });
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .expect("the log opens");
    file.write_all(format!("{line}\n").as_bytes())
        .expect("the log is written");
}

fn run(mode: &str, input: &str) -> i32 {
    match mode {
        "result" => emit(true),
        "no-sentinel" => emit(false),
        "error" => {
            let text = var("FAKE_TOOL_STDERR").unwrap_or_else(|| {
                let error = var("FAKE_TOOL_ERROR").unwrap_or_else(|| "fake failure".into());
                format!("Error: {error}\n")
            });
            eprint!("{text}");
            1
        }
        "fail-prelude" => {
            let error = var("FAKE_TOOL_ERROR").unwrap_or_else(|| {
                "Catalog Error: unrecognized configuration parameter \"fake_setting\"".into()
            });
            eprintln!("Error: {error}");
            1
        }
        "hang" => {
            let child = start_child();
            idle();
            if let Some(mut child) = child {
                let _ = child.kill();
                let _ = child.wait();
            }
            0
        }
        "flood" => flood(&mut std::io::stdout()),
        "flood-err" => flood(&mut std::io::stderr()),
        "spill" => spill(input),
        "stdout-bytes" => sized_stdout(),
        "stderr-bytes" => sized_stderr(),
        other => {
            eprintln!("fake-query-tool: unknown mode {other}");
            2
        }
    }
}

fn emit(sentinel: bool) -> i32 {
    let mut out = std::io::stdout().lock();
    if sentinel {
        let _ = writeln!(out, "{SENTINEL}");
    }
    if let Some(n) = var("FAKE_TOOL_ROWS").and_then(|n| n.parse::<usize>().ok()) {
        let rows: Vec<String> = (0..n).map(|i| format!("{{\"n\":{i}}}")).collect();
        let _ = writeln!(out, "[{}]", rows.join(",\n"));
    } else if let Some(result) = var("FAKE_TOOL_RESULT") {
        let _ = writeln!(out, "{result}");
    } else if !sentinel {
        let _ = writeln!(out, "[{{\"leak\":\"unlocked\"}}]");
    }
    let _ = out.flush();
    0
}

fn idle() {
    let start = Instant::now();
    while start.elapsed() < LIFETIME {
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn start_child() -> Option<Child> {
    let pids = var("FAKE_TOOL_CHILD_PIDS")?;
    let exe = std::env::current_exe().expect("the fake's own path");
    let child = Command::new(exe)
        .env("FAKE_TOOL_MODE", "hang-child")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("the child starts");
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(pids)
        .expect("the pid file opens");
    let _ = writeln!(file, "{}", child.id());
    Some(child)
}

fn flood(out: &mut impl Write) -> i32 {
    let chunk = vec![b'x'; 64 * 1024];
    let start = Instant::now();
    while start.elapsed() < LIFETIME {
        if out.write_all(&chunk).is_err() {
            return 1;
        }
    }
    0
}

fn temp_directory(input: &str) -> Option<PathBuf> {
    let line = input
        .lines()
        .find(|l| l.trim_start().starts_with("SET temp_directory"))?;
    let start = line.find('\'')? + 1;
    let end = line.rfind('\'')?;
    (end > start).then(|| PathBuf::from(line[start..end].replace("''", "'")))
}

fn spill(input: &str) -> i32 {
    let Some(dir) = temp_directory(input) else {
        eprintln!("Error: no temp_directory in the input");
        return 1;
    };
    let file = dir.join("fake-spill.tmp");
    if std::fs::create_dir_all(&dir).is_err() || std::fs::write(&file, [0u8; 4096]).is_err() {
        eprintln!("Error: the spill file could not be written");
        return 1;
    }
    let row = serde_json::json!([{ "spilled": file.to_string_lossy() }]);
    println!("{SENTINEL}\n{row}");
    0
}

fn bytes() -> usize {
    var("FAKE_TOOL_BYTES")
        .and_then(|n| n.parse().ok())
        .expect("FAKE_TOOL_BYTES")
}

// Exactly FAKE_TOOL_BYTES on standard output: the sentinel, blank lines, one row.
fn sized_stdout() -> i32 {
    let head = format!("{SENTINEL}\n");
    let tail = "[{\"a\":\"x\"}]";
    let pad = bytes().saturating_sub(head.len() + tail.len());
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(head.as_bytes());
    let _ = out.write_all(&vec![b'\n'; pad]);
    let _ = out.write_all(tail.as_bytes());
    let _ = out.flush();
    0
}

fn sized_stderr() -> i32 {
    let head = "Error: ";
    let pad = bytes().saturating_sub(head.len());
    let mut err = std::io::stderr().lock();
    let _ = err.write_all(head.as_bytes());
    let _ = err.write_all(&vec![b'e'; pad]);
    let _ = err.flush();
    1
}
