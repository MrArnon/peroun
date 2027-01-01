// The login shell is only read on Unix.
#![cfg(unix)]

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use peroun_paths::shell::start_programs_path;
use peroun_paths::{Env, Os, with_login_shell};

const WAIT: Duration = Duration::from_secs(10);

fn script(path: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::write(path, format!("#!/bin/sh\n{body}")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

// A fake login shell that adds a line to `count` on every run, then runs the probe's command.
fn counting_shell(dir: &Path, name: &str) -> PathBuf {
    let shell = dir.join(name);
    let count = dir.join(format!("{name}.count"));
    script(
        &shell,
        &format!(
            "echo run >> '{}'\ncmd=\"\"\nwhile [ $# -gt 0 ]; do\n  \
             if [ \"$1\" = \"-c\" ]; then cmd=\"$2\"; break; fi\n  shift\ndone\n\
             [ -n \"$cmd\" ] || exit 1\n\
             PATH='/fake/login-only/bin:/usr/bin:/bin'\nexport PATH\nexec /bin/sh -c \"$cmd\"\n",
            count.display()
        ),
    );
    shell
}

fn runs(dir: &Path, name: &str) -> usize {
    fs::read_to_string(dir.join(format!("{name}.count")))
        .map(|text| text.lines().count())
        .unwrap_or(0)
}

fn env_for(shell: &Path, home: &Path) -> Env {
    Env {
        os: if cfg!(target_os = "macos") {
            Os::Macos
        } else {
            Os::Linux
        },
        home: home.to_path_buf(),
        vars: HashMap::from([("SHELL".to_string(), shell.to_string_lossy().into_owned())]),
        path: vec![PathBuf::from("/usr/bin"), PathBuf::from("/bin")],
    }
}

// The launch's read is process-wide: the first test to get here starts it with shell `launch`.
fn launched() -> &'static Path {
    static DIR: OnceLock<tempfile::TempDir> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("home")).unwrap();
        let launch = counting_shell(dir.path(), "launch");
        counting_shell(dir.path(), "other");
        start_programs_path(env_for(&launch, &dir.path().join("home")), WAIT);
        dir
    })
    .path()
}

fn launch_env(dir: &Path) -> Env {
    env_for(&dir.join("launch"), &dir.join("home"))
}

#[test]
fn the_launch_read_is_reused() {
    let dir = launched();
    let _ = with_login_shell(launch_env(dir), WAIT);
    let _ = with_login_shell(launch_env(dir), WAIT);
    assert_eq!(runs(dir, "launch"), 1, "the login shell ran again");
}

#[test]
fn another_env_reads_afresh() {
    let dir = launched();
    let _ = with_login_shell(env_for(&dir.join("other"), &dir.join("home")), WAIT);
    assert_eq!(runs(dir, "other"), 1, "another shell was not read");
}
