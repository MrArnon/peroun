use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use peroun_paths::shell::programs_path;
use peroun_paths::{Env, Os};

const PROBE: Duration = Duration::from_secs(10);

fn minimal() -> Vec<PathBuf> {
    ["/usr/bin", "/bin", "/usr/sbin", "/sbin"]
        .iter()
        .map(PathBuf::from)
        .collect()
}

fn env_with(os: Os, shell: &Path, home: &Path, extra: &[(&str, &str)]) -> Env {
    let mut vars = HashMap::from([("SHELL".to_string(), shell.to_string_lossy().into_owned())]);
    for (k, v) in extra {
        vars.insert((*k).to_string(), (*v).to_string());
    }
    Env {
        os,
        home: home.to_path_buf(),
        vars,
        path: minimal(),
    }
}

#[test]
fn windows_keeps_the_inherited_path() {
    let dir = tempfile::tempdir().unwrap();
    let env = env_with(Os::Windows, &dir.path().join("no-shell"), dir.path(), &[]);
    assert_eq!(programs_path(&env, PROBE), None);
}

#[cfg(unix)]
mod unix {
    use super::*;
    use std::fs;
    use std::time::Instant;

    const FIND_COMMAND: &str = r#"cmd=""
while [ $# -gt 0 ]; do
  if [ "$1" = "-c" ]; then cmd="$2"; break; fi
  shift
done
[ -n "$cmd" ] || exit 1
"#;

    fn os() -> Os {
        if cfg!(target_os = "macos") {
            Os::Macos
        } else {
            Os::Linux
        }
    }

    fn script(path: &Path, body: &str) {
        use std::os::unix::fs::PermissionsExt;
        fs::write(path, format!("#!/bin/sh\n{body}")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    // A login shell whose PATH starts with a folder only it adds.
    fn login_shell(dir: &Path) -> (PathBuf, PathBuf) {
        let tools = dir.join("login-only-tools");
        fs::create_dir_all(&tools).unwrap();
        let shell = dir.join("fake-login-shell");
        script(
            &shell,
            &format!(
                "{FIND_COMMAND}PATH='{}:/usr/bin:/bin:/opt/fake-extra/bin'\nexport PATH\nexec /bin/sh -c \"$cmd\"\n",
                tools.display()
            ),
        );
        (shell, tools)
    }

    fn split(path: &std::ffi::OsStr) -> Vec<PathBuf> {
        std::env::split_paths(path).collect()
    }

    #[test]
    fn a_launch_from_the_dock_gets_the_login_path_first() {
        let dir = tempfile::tempdir().unwrap();
        let (shell, tools) = login_shell(dir.path());
        let env = env_with(os(), &shell, dir.path(), &[]);
        let path = programs_path(&env, PROBE).expect("the login PATH");
        let want: Vec<PathBuf> = [
            tools.as_path(),
            Path::new("/usr/bin"),
            Path::new("/bin"),
            Path::new("/opt/fake-extra/bin"),
            Path::new("/usr/sbin"),
            Path::new("/sbin"),
        ]
        .iter()
        .map(|p| p.to_path_buf())
        .collect();
        assert_eq!(split(&path), want);
    }

    #[test]
    fn a_launch_from_a_terminal_keeps_its_path() {
        let dir = tempfile::tempdir().unwrap();
        let (shell, _) = login_shell(dir.path());
        let env = env_with(os(), &shell, dir.path(), &[("TERM", "xterm-256color")]);
        assert_eq!(programs_path(&env, PROBE), None);
    }

    #[test]
    fn a_dumb_terminal_is_not_a_terminal_launch() {
        let dir = tempfile::tempdir().unwrap();
        let (shell, _) = login_shell(dir.path());
        let env = env_with(os(), &shell, dir.path(), &[("TERM", "dumb")]);
        assert!(programs_path(&env, PROBE).is_some());
    }

    #[test]
    fn a_failing_login_shell_keeps_the_inherited_path() {
        let dir = tempfile::tempdir().unwrap();
        let shell = dir.path().join("failing-shell");
        script(&shell, "exit 1\n");
        let env = env_with(os(), &shell, dir.path(), &[]);
        assert_eq!(programs_path(&env, PROBE), None);
    }

    #[test]
    fn a_missing_login_shell_keeps_the_inherited_path() {
        let dir = tempfile::tempdir().unwrap();
        let env = env_with(os(), &dir.path().join("no-such-shell"), dir.path(), &[]);
        assert_eq!(programs_path(&env, PROBE), None);
    }

    #[test]
    fn a_login_shell_that_hangs_is_given_up_within_the_timeout() {
        let dir = tempfile::tempdir().unwrap();
        let shell = dir.path().join("hanging-shell");
        script(&shell, "exec sleep 30\n");
        let env = env_with(os(), &shell, dir.path(), &[]);
        let started = Instant::now();
        assert_eq!(programs_path(&env, Duration::from_secs(1)), None);
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{:?}",
            started.elapsed()
        );
    }
}
