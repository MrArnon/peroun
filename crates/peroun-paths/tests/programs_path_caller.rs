// The login shell is only read on Unix.
#![cfg(unix)]

use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use peroun_paths::shell::{programs_path_now, start_programs_path, use_programs_path};
use peroun_paths::{Env, Os};

const WAIT: Duration = Duration::from_secs(10);

fn script(path: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::write(path, format!("#!/bin/sh\n{body}")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

// The launch's read is process-wide: the first test to get here starts it with a fake login shell.
fn read_started() {
    static DIR: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let dir = tempfile::tempdir().unwrap();
        let shell = dir.path().join("fake-login-shell");
        script(
            &shell,
            "cmd=\"\"\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = \"-c\" ]; then cmd=\"$2\"; break; fi\n  shift\ndone\n\
             PATH='/fake/login-only/bin:/usr/bin:/bin'\nexport PATH\nexec /bin/sh -c \"$cmd\"\n",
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
        start_programs_path(env, WAIT);
        dir
    });
    assert!(
        programs_path_now(WAIT).is_some(),
        "the login PATH was not read"
    );
}

fn path_of(command: &Command) -> Option<Option<&OsStr>> {
    command
        .get_envs()
        .find(|(name, _)| *name == OsStr::new("PATH"))
        .map(|(_, value)| value)
}

#[test]
fn a_command_without_its_own_path_gets_the_login_path() {
    read_started();
    let mut command = Command::new("/bin/true");
    use_programs_path(&mut command, WAIT);
    assert_eq!(
        path_of(&command).flatten(),
        programs_path_now(WAIT).as_deref()
    );
}

#[test]
fn a_path_its_caller_set_is_kept() {
    read_started();
    let mut command = Command::new("/bin/true");
    command.env("PATH", "/fake/caller/bin");
    use_programs_path(&mut command, WAIT);
    assert_eq!(
        path_of(&command),
        Some(Some(OsStr::new("/fake/caller/bin")))
    );
}

#[test]
fn a_path_its_caller_removed_stays_removed() {
    read_started();
    let mut command = Command::new("/bin/true");
    command.env_remove("PATH");
    use_programs_path(&mut command, WAIT);
    assert_eq!(path_of(&command), Some(None));
}
