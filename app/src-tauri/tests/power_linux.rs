#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use nix::sys::signal::kill;
use nix::unistd::Pid;
use peroun_lib::power::{PowerState, PowerView, linux_backend_in};

const HELPER_DIR: &str = "PEROUN_FAKE_INHIBIT_DIR";
const NOT_FOUND: &str = "Keeping awake needs systemd-inhibit, which was not found.";
const BUS: &str = "Failed to connect to bus";
const REASON: &str = "AI sessions are working";

fn help_text(with_flag: bool) -> String {
    let mut lines = vec![
        "systemd-inhibit [OPTIONS...] COMMAND ...",
        "",
        "Execute a process while inhibiting shutdown/sleep/idle.",
        "",
        "  -h --help               Show this help",
        "     --version            Show package version",
    ];
    if with_flag {
        lines.push("     --no-ask-password    Do not attempt interactive authorization");
    }
    lines.extend([
        "     --what=WHAT          Operations to inhibit",
        "     --who=STRING         A descriptive string who is inhibiting",
        "     --why=STRING         A descriptive string why is being inhibited",
        "     --mode=MODE          One of block, block-weak, or delay",
        "     --list               List active inhibitors",
    ]);
    lines
        .iter()
        .map(|l| format!("  echo '{l}'\n"))
        .collect::<String>()
}

// The `cat` the backend looks for beside the inhibitor; the fakes never run it.
fn fake_cat(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join("cat");
    fs::write(&path, "#!/bin/sh\nwhile read -r _; do :; done\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
}

// A fake `systemd-inhibit` in `dir`: it records its pid and arguments, then reads stdin to end.
fn fake_inhibit(dir: &Path, with_flag: bool) {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(dir).unwrap();
    let d = dir.display();
    let body = format!(
        "#!/bin/sh\nif [ \"$1\" = \"--help\" ]; then\n{help}  exit 0\nfi\n\
         for a in \"$@\"; do printf '%s\\n' \"$a\"; done > '{d}/args.tmp'\n\
         mv '{d}/args.tmp' '{d}/args'\n\
         echo $$ > '{d}/pid.tmp'\nmv '{d}/pid.tmp' '{d}/pid'\n\
         exec cat > /dev/null\n",
        help = help_text(with_flag),
    );
    let path = dir.join("systemd-inhibit");
    fs::write(&path, body).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    fake_cat(dir);
}

fn failing_inhibit(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(dir).unwrap();
    let body = format!(
        "#!/bin/sh\nif [ \"$1\" = \"--help\" ]; then\n{help}  exit 0\nfi\n\
         echo '{BUS}' >&2\necho 'fake second line' >&2\nexit 1\n",
        help = help_text(false),
    );
    let path = dir.join("systemd-inhibit");
    fs::write(&path, body).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    fake_cat(dir);
}

fn wait_for(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < limit {
        if done() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    done()
}

fn read_pid(dir: &Path) -> i32 {
    let file = dir.join("pid");
    assert!(
        wait_for(Duration::from_secs(10), || file.exists()),
        "the fake never started"
    );
    fs::read_to_string(&file).unwrap().trim().parse().unwrap()
}

fn alive(pid: i32) -> bool {
    kill(Pid::from_raw(pid), None).is_ok()
}

fn helper_dir() -> Option<PathBuf> {
    std::env::var_os(HELPER_DIR).map(PathBuf::from)
}

// Re-runs this test binary for one test, in helper mode, with the fake's folder.
fn helper(test: &str, dir: &Path) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args(["--exact", test, "--nocapture", "--test-threads=1"])
        .env(HELPER_DIR, dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

fn expected(with_flag: bool) -> Vec<String> {
    let mut args = Vec::new();
    if with_flag {
        args.push("--no-ask-password".to_string());
    }
    args.extend([
        "--what=idle".to_string(),
        "--who=Peroun".to_string(),
        format!("--why={REASON}"),
        "--mode=block".to_string(),
    ]);
    args
}

#[test]
fn hold_passes_the_arguments() {
    if let Some(dir) = helper_dir() {
        let backend = linux_backend_in(vec![dir.clone()]);
        backend.hold(false).expect("the fake holds");
        read_pid(&dir);
        backend.release();
        return;
    }
    // Each fake runs in its own process, so a read-once `--help` never carries over.
    for with_flag in [true, false] {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("bin");
        fake_inhibit(&dir, with_flag);
        let status = helper("hold_passes_the_arguments", &dir).status().unwrap();
        assert!(status.success(), "the helper failed (flag {with_flag})");
        let recorded = fs::read_to_string(dir.join("args")).unwrap();
        let mut args: Vec<String> = recorded.lines().map(str::to_string).collect();
        let program = args.pop().expect("no arguments");
        assert!(
            program == "cat" || program.ends_with("/cat"),
            "the held program: {program}"
        );
        assert_eq!(args, expected(with_flag), "flag {with_flag}");
    }
}

#[test]
fn an_early_exit_is_no_hold() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("bin");
    failing_inhibit(&dir);
    let power = PowerState::new(
        linux_backend_in(vec![dir]),
        Box::new(Instant::now),
        Box::new(|_: &PowerView| {}),
    );
    power.chat_running(1);
    let settled = wait_for(Duration::from_secs(8), || {
        power.tick();
        let view = power.view();
        !view.held && view.note.as_deref() == Some(BUS)
    });
    let view = power.view();
    assert!(settled, "held {} note {:?}", view.held, view.note);
    power.release_all();
}

#[test]
fn release_ends_it() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("bin");
    fake_inhibit(&dir, false);
    let backend = linux_backend_in(vec![dir.clone()]);
    backend.hold(false).expect("the fake holds");
    let pid = read_pid(&dir);
    assert!(alive(pid));
    backend.release();
    assert!(
        wait_for(Duration::from_secs(5), || !alive(pid)),
        "the inhibitor {pid} outlived the release"
    );
}

#[test]
fn the_hold_ends_when_peroun_dies() {
    if let Some(dir) = helper_dir() {
        let backend = linux_backend_in(vec![dir.clone()]);
        backend.hold(false).expect("the fake holds");
        read_pid(&dir);
        fs::write(dir.join("helper-held"), b"held").unwrap();
        std::thread::sleep(Duration::from_secs(60));
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("bin");
    fake_inhibit(&dir, false);
    let mut holder = helper("the_hold_ends_when_peroun_dies", &dir)
        .spawn()
        .unwrap();
    let held = dir.join("helper-held");
    let started = wait_for(Duration::from_secs(10), || held.exists());
    if !started {
        let _ = holder.kill();
        let _ = holder.wait();
        panic!("the helper never held");
    }
    let pid = read_pid(&dir);
    assert!(alive(pid));
    holder.kill().unwrap();
    holder.wait().unwrap();
    assert!(
        wait_for(Duration::from_secs(5), || !alive(pid)),
        "the inhibitor {pid} outlived its holder"
    );
}

#[test]
fn missing_inhibit_gives_the_note() {
    let tmp = tempfile::tempdir().unwrap();
    let empty = tmp.path().join("empty");
    fs::create_dir_all(&empty).unwrap();
    let backend = linux_backend_in(vec![empty.clone()]);
    assert_eq!(backend.note().as_deref(), Some(NOT_FOUND));

    let power = PowerState::new(
        linux_backend_in(vec![empty]),
        Box::new(Instant::now),
        Box::new(|_: &PowerView| {}),
    );
    let view = power.view();
    assert!(!view.held);
    assert_eq!(view.note.as_deref(), Some(NOT_FOUND));
}
