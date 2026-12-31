// The login shell is only read on Unix.
#![cfg(unix)]

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant};

use peroun_paths::{Env, Os};
use peroun_pty::{Pty, PtySpec};

const TOOL: &str = "fake-login-only-tool";
const SAID: &str = "the-login-only-tool-ran";

fn script(path: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::write(path, format!("#!/bin/sh\n{body}")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

// The launch's read is process-wide, so its fake login shell and tool live as long as the process.
fn read_started() -> &'static Path {
    static DIR: OnceLock<tempfile::TempDir> = OnceLock::new();
    let dir = DIR.get_or_init(|| {
        let dir = tempfile::tempdir().unwrap();
        let tools = dir.path().join("login-only-tools");
        fs::create_dir_all(&tools).unwrap();
        script(&tools.join(TOOL), &format!("echo {SAID}\n"));
        let shell = dir.path().join("fake-login-shell");
        script(
            &shell,
            &format!(
                "cmd=\"\"\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = \"-c\" ]; then cmd=\"$2\"; break; fi\n  shift\ndone\n\
                 PATH='{}:/usr/bin:/bin'\nexport PATH\nexec /bin/sh -c \"$cmd\"\n",
                tools.display()
            ),
        );
        script(&dir.path().join("fake-terminal-shell"), "shift\nexec /bin/sh \"$@\"\n");
        let env = Env {
            os: if cfg!(target_os = "macos") {
                Os::Macos
            } else {
                Os::Linux
            },
            home: dir.path().to_path_buf(),
            vars: HashMap::from([("SHELL".to_string(), shell.to_string_lossy().into_owned())]),
            path: vec![PathBuf::from("/usr/bin"), PathBuf::from("/bin")],
        };
        peroun_paths::shell::start_programs_path(env, Duration::from_secs(10));
        dir
    });
    assert!(
        peroun_paths::shell::programs_path_now(Duration::from_secs(10)).is_some(),
        "the login PATH was not read"
    );
    dir.path()
}

const ENDED: &str = "the-program-ended";

// What the program printed up to its end marker.
fn run(program: PathBuf, args: Vec<String>, env: Vec<(String, String)>, cwd: &Path) -> String {
    let spec = PtySpec {
        program,
        args,
        cwd: cwd.to_path_buf(),
        env,
        cols: 80,
        rows: 24,
    };
    let output = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&output);
    let (tx, _exit) = mpsc::channel();
    let _pty = Pty::spawn(
        spec,
        move |bytes| sink.lock().unwrap().extend(bytes),
        move |code| {
            let _ = tx.send(code);
        },
    )
    .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let text = String::from_utf8_lossy(&output.lock().unwrap()).into_owned();
        if text.contains(ENDED) {
            return text;
        }
        assert!(
            Instant::now() < deadline,
            "the program did not end: {text:?}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn line() -> String {
    format!("{TOOL}; echo {ENDED}")
}

#[test]
fn a_terminal_program_that_is_not_a_login_shell_gets_the_login_path() {
    let dir = read_started();
    let args = vec!["-c".into(), line()];
    let text = run(PathBuf::from("/bin/sh"), args, vec![], dir);
    assert!(text.contains(SAID), "{text:?}");
}

#[test]
fn a_login_flag_after_the_first_argument_is_not_a_login_shell() {
    let dir = read_started();
    let args = vec!["-c".into(), line(), "-l".into()];
    let text = run(PathBuf::from("/bin/sh"), args, vec![], dir);
    assert!(text.contains(SAID), "{text:?}");
}

#[test]
fn a_login_shell_keeps_the_path_it_was_given() {
    let dir = read_started();
    // A stand-in login shell: it drops its `-l` and runs the line, never reading profile files.
    let shell = dir.join("fake-terminal-shell");
    for flag in ["-l", "--login"] {
        let args = vec![flag.into(), "-c".into(), line()];
        let text = run(shell.clone(), args, vec![], dir);
        assert!(!text.contains(SAID), "{flag}: {text:?}");
    }
}

#[test]
fn a_spec_that_names_its_path_keeps_it() {
    let dir = read_started();
    let env = vec![("PATH".to_string(), "/usr/bin:/bin".to_string())];
    let args = vec!["-c".into(), line()];
    let text = run(PathBuf::from("/bin/sh"), args, env, dir);
    assert!(!text.contains(SAID), "{text:?}");
}
