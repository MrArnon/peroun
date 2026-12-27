// The login shell is only probed on Unix.
#![cfg(unix)]

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use peroun_paths::shell::read_login_shell;
use peroun_paths::{Env, Os};

const PROBE: Duration = Duration::from_secs(10);
const FIND_COMMAND: &str = r#"cmd=""
while [ $# -gt 0 ]; do
  if [ "$1" = "-c" ]; then cmd="$2"; break; fi
  shift
done
[ -n "$cmd" ] || exit 1
"#;

fn write_script(path: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::write(path, body).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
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
        path: vec![],
    }
}

// A fake login shell that runs the probe with `exports` set, then runs `after`.
fn shell(dir: &Path, exports: &[(String, String)], after: &str) -> PathBuf {
    let mut inner = String::new();
    for (name, value) in exports {
        inner.push_str(&format!("export {name}={value}\n"));
    }
    inner.push_str("/bin/sh -c \"$1\" || exit 1\n");
    inner.push_str(after);
    let inner_path = dir.join("exports.sh");
    fs::write(&inner_path, inner).unwrap();
    let run = format!(
        "exec /usr/bin/env -i PATH=/opt/fake-login/bin:/usr/bin:/bin /bin/sh '{}' \"$cmd\"\n",
        inner_path.display()
    );
    let shell = dir.join("fake-login-shell");
    write_script(&shell, &format!("#!/bin/sh\n{FIND_COMMAND}{run}"));
    shell
}

#[test]
fn output_past_the_cap_still_gives_the_path() {
    let dir = tempfile::tempdir().unwrap();
    let exports = vec![("ANTHROPIC_FAKE_KEPT".to_string(), "fake".to_string())];
    let shell = shell(dir.path(), &exports, "head -c 4194304 /dev/zero\n");
    let login = read_login_shell(&env_for(&shell, dir.path()), PROBE).expect("no login shell");
    assert!(
        login.path.contains(&PathBuf::from("/opt/fake-login/bin")),
        "{:?}",
        login.path
    );
    assert!(
        login
            .agent_vars
            .contains(&("ANTHROPIC_FAKE_KEPT".to_string(), "fake".to_string()))
    );
}

#[test]
fn large_agent_variables_leave_the_environment_whole() {
    let dir = tempfile::tempdir().unwrap();
    // Each value stays below the 128 KiB a Linux program accepts for one variable.
    let value = |c: char| c.to_string().repeat(100 * 1024);
    let mut exports: Vec<(String, String)> = (0..3)
        .map(|i| (format!("ANTHROPIC_FAKE_BIG_{i}"), value('a')))
        .collect();
    exports.extend((0..5).map(|i| (format!("FAKE_FILL_{i}"), value('f'))));
    let shell = shell(dir.path(), &exports, "");
    let login = read_login_shell(&env_for(&shell, dir.path()), PROBE).expect("no login shell");
    assert!(
        login.path.contains(&PathBuf::from("/opt/fake-login/bin")),
        "{:?}",
        login.path
    );
    let found: HashMap<&str, &str> = login
        .env
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    for (name, value) in &exports {
        assert_eq!(
            found.get(name.as_str()).map(|v| v.len()),
            Some(value.len()),
            "{name}"
        );
    }
    assert_eq!(
        login
            .agent_vars
            .iter()
            .filter(|(k, _)| k.starts_with("ANTHROPIC_FAKE_BIG_"))
            .count(),
        3
    );
}
