use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use peroun_cli::command::CliCommand;
use peroun_cli::run::{RunError, run, spec_for};

#[cfg(unix)]
fn alive(pid: u32) -> bool {
    let pid = nix::unistd::Pid::from_raw(i32::try_from(pid).unwrap());
    nix::sys::signal::kill(pid, None).is_ok()
}

#[cfg(windows)]
fn alive(pid: u32) -> bool {
    let root = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let out = std::process::Command::new(root.join("System32").join("tasklist.exe"))
        .args(["/FI", &format!("PID eq {pid}")])
        .output()
        .unwrap();
    let pid = pid.to_string();
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .any(|word| word == pid)
}

#[test]
fn timeout_kills_grandchildren() {
    let pid_file = std::env::temp_dir().join(format!("peroun-cli-tree-{}.pid", std::process::id()));
    let _ = fs::remove_file(&pid_file);
    let mut spec = spec_for(
        &CliCommand::McpList,
        &PathBuf::from(env!("CARGO_BIN_EXE_cli_fake")),
        &std::env::temp_dir(),
    );
    spec.env_set
        .push(("CLI_FAKE".to_string(), "tree".to_string()));
    spec.env_set.push((
        "CLI_FAKE_PID_FILE".to_string(),
        pid_file.to_string_lossy().into_owned(),
    ));

    // On a loaded machine the fake may not reach its grandchild before a short limit.
    let pid = [3, 10, 30]
        .into_iter()
        .find_map(|secs| {
            spec.timeout = Duration::from_secs(secs);
            assert_eq!(run(&spec), Err(RunError::Timeout(spec.timeout)));
            let pid = fs::read_to_string(&pid_file)
                .ok()?
                .trim()
                .parse::<u32>()
                .ok();
            let _ = fs::remove_file(&pid_file);
            pid
        })
        .expect("the fake started its grandchild");

    let started = Instant::now();
    while alive(pid) && started.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(!alive(pid), "grandchild {pid} survived the kill");
}
