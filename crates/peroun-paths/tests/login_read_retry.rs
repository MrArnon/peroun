// The login shell is only read on Unix.
#![cfg(unix)]

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use peroun_paths::shell::start_programs_path;
use peroun_paths::{Env, Os, with_login_shell};

const WAIT: Duration = Duration::from_secs(10);

// A fake login shell that fails on its first run and gives a login-only PATH after that.
fn fail_once_shell(dir: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let shell = dir.join("shell");
    let count = dir.join("count");
    let body = format!(
        "#!/bin/sh\necho run >> '{c}'\n[ \"$(wc -l < '{c}')\" -gt 1 ] || exit 1\n\
         cmd=\"\"\nwhile [ $# -gt 0 ]; do\n  \
         if [ \"$1\" = \"-c\" ]; then cmd=\"$2\"; break; fi\n  shift\ndone\n\
         [ -n \"$cmd\" ] || exit 1\n\
         PATH='/fake/login-only/bin:/usr/bin:/bin'\nexport PATH\nexec /bin/sh -c \"$cmd\"\n",
        c = count.display()
    );
    fs::write(&shell, body).unwrap();
    fs::set_permissions(&shell, fs::Permissions::from_mode(0o755)).unwrap();
    shell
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

#[test]
fn a_failed_launch_read_is_read_again() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let shell = fail_once_shell(dir.path());
    start_programs_path(env_for(&shell, &home), WAIT);
    let (merged, _) = with_login_shell(env_for(&shell, &home), WAIT);
    let runs = fs::read_to_string(dir.path().join("count")).unwrap();
    assert_eq!(runs.lines().count(), 2, "the failed launch read was reused");
    assert!(
        merged.path.contains(&PathBuf::from("/fake/login-only/bin")),
        "no login PATH after the second read: {:?}",
        merged.path
    );
}
