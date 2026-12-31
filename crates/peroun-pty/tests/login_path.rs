// The login shell is only read on Unix.
#![cfg(unix)]

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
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

#[test]
fn a_terminal_program_that_is_not_a_login_shell_gets_the_login_path() {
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
    assert!(
        peroun_paths::shell::programs_path_now(Duration::from_secs(10)).is_some(),
        "the login PATH was not read"
    );
    let spec = PtySpec {
        program: PathBuf::from("/bin/sh"),
        args: vec!["-c".into(), TOOL.into()],
        cwd: dir.path().to_path_buf(),
        env: vec![],
        cols: 80,
        rows: 24,
    };
    let output = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&output);
    let (tx, exit) = mpsc::channel();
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
        if text.contains(SAID) {
            break;
        }
        assert!(Instant::now() < deadline, "the tool did not run: {text:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = exit.recv_timeout(Duration::from_secs(10));
}
