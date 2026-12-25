//! Test helper: stands in for the agent's command-line tool, as `CLI_FAKE` says.
use std::io::{self, Read, Write};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;

const REPORTED: [&str; 5] = [
    "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC",
    "NO_COLOR",
    "TERM",
    "CLI_FAKE_MARK",
    "PATH",
];

fn main() -> ExitCode {
    let mode = std::env::var("CLI_FAKE").unwrap_or_default();
    match mode.as_str() {
        "echo" => echo(),
        "sleep" => std::thread::sleep(Duration::from_secs(60)),
        "tree" => tree(),
        "flood" => flood(&mut io::stdout().lock(), 40),
        "stderr-flood" => flood(&mut io::stderr().lock(), 1),
        "ansi" => {
            let _ = io::stderr().write_all(b"\x1b[31mred\x1b[0m");
            return ExitCode::from(1);
        }
        "cat" => {
            let _ = io::copy(&mut io::stdin().lock(), &mut io::stdout().lock());
        }
        other => {
            if let Some(code) = other
                .strip_prefix("exit:")
                .and_then(|n| n.parse::<u8>().ok())
            {
                let _ = io::stderr().write_all(b"boom\n");
                return ExitCode::from(code);
            }
            let _ = writeln!(io::stderr(), "unknown CLI_FAKE mode");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}

fn echo() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cwd = std::env::current_dir()
        .map(|d| d.to_string_lossy().into_owned())
        .unwrap_or_default();
    let env: serde_json::Map<String, serde_json::Value> = REPORTED
        .iter()
        .filter_map(|k| std::env::var(k).ok().map(|v| (k.to_string(), v.into())))
        .collect();
    let stdin_closed = matches!(io::stdin().read(&mut [0u8; 1]), Ok(0));
    let report = serde_json::json!({
        "args": args,
        "cwd": cwd,
        "env": env,
        "stdinClosed": stdin_closed,
    });
    println!("{report}");
}

/// Starts a sleeping grandchild, writes its pid to `CLI_FAKE_PID_FILE`, then sleeps.
fn tree() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Ok(grandchild) = Command::new(exe)
        .env("CLI_FAKE", "sleep")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return;
    };
    // Renamed into place, so a kill mid-write never leaves a partial pid.
    if let Some(file) = std::env::var_os("CLI_FAKE_PID_FILE") {
        let file = std::path::PathBuf::from(file);
        let tmp = file.with_extension("tmp");
        if std::fs::write(&tmp, grandchild.id().to_string()).is_ok() {
            let _ = std::fs::rename(&tmp, &file);
        }
    }
    std::thread::sleep(Duration::from_secs(60));
}

fn flood(out: &mut impl Write, mebibytes: usize) {
    let chunk = vec![b'x'; 1024 * 1024];
    for _ in 0..mebibytes {
        if out.write_all(&chunk).is_err() {
            return;
        }
    }
    let _ = out.flush();
}
