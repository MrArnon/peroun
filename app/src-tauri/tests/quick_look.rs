use std::ffi::OsString;
use std::path::{Path, PathBuf};

use peroun_lib::viewer::quicklook::{QuickLookState, preview_command};

#[cfg(target_os = "macos")]
#[test]
fn command_is_an_argument_list() {
    let (program, args) = preview_command(Path::new("/tmp/dir with space/-alpha.docx"))
        .expect("a preview command on macOS");
    assert_eq!(program, PathBuf::from("/usr/bin/qlmanage"));
    assert_eq!(
        args,
        vec![
            OsString::from("-p"),
            OsString::from("/tmp/dir with space/-alpha.docx"),
        ]
    );
}

#[cfg(not(target_os = "macos"))]
#[test]
fn other_systems_have_none() {
    assert!(preview_command(Path::new("/tmp/fake-dir/alpha.docx")).is_none());
}

#[cfg(not(target_os = "macos"))]
#[test]
fn unavailable_elsewhere_says_so() {
    use peroun_lib::viewer::access::Granted;
    use peroun_lib::viewer::quicklook::quick_look_with;

    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("alpha.docx");
    std::fs::write(&file, b"fake document bytes").unwrap();
    let granted = Granted {
        path: file,
        root: root.path().to_path_buf(),
    };
    let state = QuickLookState::default();

    assert_eq!(
        quick_look_with(&state, &granted),
        Err("Quick preview is only on macOS".to_string())
    );
    assert!(!state.running());
    assert_eq!(state.pid(), None);
}

#[cfg(unix)]
fn alive(pid: u32) -> bool {
    use std::process::{Command, Stdio};

    Command::new("kill")
        .arg("-0")
        .arg(pid.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap()
        .success()
}

#[cfg(windows)]
fn alive(pid: u32) -> bool {
    let out = std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).contains(&format!("\"{pid}\""))
}

// Unix ends the child before `start_with` returns; Windows is given a wide margin.
fn ended(pid: u32) -> bool {
    if cfg!(unix) {
        return !alive(pid);
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while alive(pid) {
        if std::time::Instant::now() > deadline {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    true
}

// A program that runs for 30 s and does nothing else.
fn long_program() -> (PathBuf, Vec<OsString>) {
    if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        let ping = PathBuf::from(root).join("System32").join("PING.EXE");
        (ping, ["-n", "31", "127.0.0.1"].map(OsString::from).to_vec())
    } else {
        (PathBuf::from("/bin/sleep"), vec![OsString::from("30")])
    }
}

#[test]
fn a_second_preview_replaces_the_first() {
    let dir = tempfile::tempdir().unwrap();
    let (program, args) = long_program();
    let sleep = program.as_path();
    let state = QuickLookState::default();

    state.start_with(sleep, &args, dir.path()).unwrap();
    let first = state.pid().expect("a running child");
    assert!(state.running());
    assert!(alive(first));

    state.start_with(sleep, &args, dir.path()).unwrap();
    let second = state.pid().expect("a running child");
    assert!(ended(first), "the first preview still runs");
    assert_ne!(first, second);
    assert!(state.running());
    assert!(alive(second));

    state.stop();
    assert!(!state.running());
    assert_eq!(state.pid(), None);
}

#[cfg(unix)]
#[test]
fn paths_stay_one_argument() {
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, Instant};

    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("args.out");
    let script = dir.path().join("fake-preview.sh");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\n{{ printf '%s\\n' \"$#\"; for a in \"$@\"; do printf '%s\\0' \"$a\"; done; }} > '{out}.tmp'\nmv '{out}.tmp' '{out}'\n",
            out = out.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();

    let path = dir
        .path()
        .join("fake dir")
        .join("it's \"quoted\" $HOME `id`\nsecond line.docx");
    let args = [OsString::from("-p"), path.clone().into_os_string()];
    let state = QuickLookState::default();

    let mut started = state.start_with(&script, &args, dir.path());
    for _ in 0..5 {
        if started.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
        started = state.start_with(&script, &args, dir.path());
    }
    started.unwrap();

    let deadline = Instant::now() + Duration::from_secs(10);
    while !out.exists() {
        assert!(
            Instant::now() < deadline,
            "the stand-in never wrote its arguments"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let written = std::fs::read(&out).unwrap();
    let newline = written.iter().position(|b| *b == b'\n').unwrap();
    assert_eq!(&written[..newline], b"2");
    let mut parts: Vec<&[u8]> = written[newline + 1..].split(|b| *b == 0).collect();
    assert_eq!(parts.pop(), Some(&b""[..]));
    assert_eq!(parts, vec![&b"-p"[..], path.as_os_str().as_bytes()]);

    state.stop();
}
