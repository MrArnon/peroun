// The login shell is only probed on Unix; on Windows the app's environment is already the owner's.
#![cfg(unix)]

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use peroun_paths::shell::{MAX_LOGIN_ENV_BYTES, MAX_LOGIN_VARS, parse_shell_env, read_login_shell};
use peroun_paths::{Env, NESTED_SESSION_VARS, Os};

const SENTINEL: &str = "PEROUN_FAKE_SENTINEL";
const PROBE: Duration = Duration::from_secs(10);

type Vars = Vec<(String, String)>;

fn os() -> Os {
    if cfg!(target_os = "macos") {
        Os::Macos
    } else {
        Os::Linux
    }
}

fn write_script(path: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::write(path, body).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn env_for(shell: &Path, home: &Path) -> Env {
    let shell = shell.to_string_lossy().into_owned();
    Env {
        os: os(),
        home: home.to_path_buf(),
        vars: HashMap::from([("SHELL".to_string(), shell)]),
        path: vec![],
    }
}

fn pairs(list: &[(&str, &str)]) -> Vars {
    list.iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn names(vars: &[(String, String)]) -> Vec<&str> {
    vars.iter().map(|(k, _)| k.as_str()).collect()
}

fn bytes(vars: &[(String, String)]) -> usize {
    vars.iter().map(|(k, v)| k.len() + 1 + v.len()).sum()
}

// A fake login shell runs whatever `-c` command it is given; these scripts find it.
const FIND_COMMAND: &str = r#"cmd=""
while [ $# -gt 0 ]; do
  if [ "$1" = "-c" ]; then cmd="$2"; break; fi
  shift
done
[ -n "$cmd" ] || exit 1
"#;

// The command the probe gives the login shell, captured by a fake shell.
fn probe_command() -> String {
    let dir = tempfile::tempdir().unwrap();
    let capture = dir.path().join("command.txt");
    let shell = dir.path().join("fake-login-shell");
    let run = format!(
        "printf '%s' \"$cmd\" > '{}'\nexec /usr/bin/env -i PATH=/usr/bin:/bin {SENTINEL}=1 /bin/sh -c \"$cmd\"\n",
        capture.display()
    );
    write_script(&shell, &format!("#!/bin/sh\n{FIND_COMMAND}{run}"));
    let found = read_login_shell(&env_for(&shell, dir.path()), PROBE);
    assert!(found.is_some(), "the probe did not run the fake shell");
    fs::read_to_string(&capture).unwrap()
}

// Real probe output, with the sentinel variable's entry replaced by `vars`.
fn probe_output(vars: &[(String, String)]) -> Vec<u8> {
    let command = probe_command();
    let sentinel = format!("{SENTINEL}=1");
    let out = Command::new("/usr/bin/env")
        .args([
            "-i",
            "PATH=/usr/bin:/bin",
            &sentinel,
            "/bin/sh",
            "-c",
            &command,
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "the probe command failed");
    let needle = format!("{sentinel}\0").into_bytes();
    let at = out
        .stdout
        .windows(needle.len())
        .position(|w| w == needle.as_slice())
        .expect("the probe printed no NUL-separated variables");
    let mut spliced = out.stdout[..at].to_vec();
    for (name, value) in vars {
        spliced.extend_from_slice(name.as_bytes());
        spliced.push(b'=');
        spliced.extend_from_slice(value.as_bytes());
        spliced.push(0);
    }
    spliced.extend_from_slice(&out.stdout[at + needle.len()..]);
    spliced
}

// What the probe's own shell exports besides the sentinel, as the parser keeps it.
fn baseline() -> Vars {
    let kept = parse_shell_env(&probe_output(&pairs(&[(SENTINEL, "1")])));
    let sentinel = (SENTINEL.to_string(), "1".to_string());
    assert!(kept.contains(&sentinel), "{:?}", names(&kept));
    kept.into_iter().filter(|v| *v != sentinel).collect()
}

#[test]
fn login_env_keeps_every_variable_but_peroun_s() {
    let extras = baseline();
    let multi = "line one\nFAKE_INJECT=1\nline three";
    let vars = pairs(&[
        ("FAKE_ALPHA", "one"),
        (NESTED_SESSION_VARS[0], "1"),
        ("FAKE_MULTI", multi),
        ("BAD-NAME", "x"),
    ]);
    let kept = parse_shell_env(&probe_output(&vars));
    let ours: Vars = kept.into_iter().filter(|v| !extras.contains(v)).collect();
    assert_eq!(ours, pairs(&[("FAKE_ALPHA", "one"), ("FAKE_MULTI", multi)]));
}

#[test]
fn login_env_reads_past_the_old_output_limit() {
    let dir = tempfile::tempdir().unwrap();
    let value = |i: usize| format!("{i:04}{}", "v".repeat(380));
    let mut inner = String::new();
    for i in 0..1_500 {
        inner.push_str(&format!("export FAKE_LOGIN_{i:04}={}\n", value(i)));
    }
    inner.push_str("exec /bin/sh -c \"$1\"\n");
    let inner_path = dir.path().join("exports.sh");
    fs::write(&inner_path, inner).unwrap();
    let run = format!(
        "exec /usr/bin/env -i PATH=/opt/fake-login/bin:/usr/bin:/bin /bin/sh '{}' \"$cmd\"\n",
        inner_path.display()
    );
    let shell = dir.path().join("fake-login-shell");
    write_script(&shell, &format!("#!/bin/sh\n{FIND_COMMAND}{run}"));

    let login = read_login_shell(&env_for(&shell, dir.path()), PROBE).expect("no login shell");
    let found: HashMap<&str, &str> = login
        .env
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let ours = found
        .keys()
        .filter(|k| k.starts_with("FAKE_LOGIN_"))
        .count();
    assert_eq!(ours, 1_500);
    for i in 0..1_500 {
        let name = format!("FAKE_LOGIN_{i:04}");
        assert_eq!(name.len() + 1 + value(i).len(), 400);
        assert_eq!(
            found.get(name.as_str()).copied(),
            Some(value(i).as_str()),
            "{name}"
        );
    }
    assert!(
        login.path.contains(&PathBuf::from("/opt/fake-login/bin")),
        "{:?}",
        login.path
    );
}

#[test]
fn login_env_is_all_or_nothing() {
    let extras = baseline();
    let many = |n: usize| -> Vars {
        (0..n)
            .map(|i| (format!("FAKE_MANY_{i:04}"), "v".to_string()))
            .collect()
    };
    let room = MAX_LOGIN_VARS - extras.len();
    let kept = parse_shell_env(&probe_output(&many(room)));
    assert_eq!(kept.len(), MAX_LOGIN_VARS);
    assert!(parse_shell_env(&probe_output(&many(room + 1))).is_empty());

    let left = MAX_LOGIN_ENV_BYTES - bytes(&extras);
    let big = |more: usize| -> Vars {
        let share = left / 16;
        (0..16)
            .map(|i| {
                let name = format!("FAKE_BIG_{i:02}");
                let mut len = share - name.len() - 1;
                if i == 15 {
                    len += left % 16 + more;
                }
                (name, "v".repeat(len))
            })
            .collect()
    };
    assert_eq!(bytes(&big(0)) + bytes(&extras), MAX_LOGIN_ENV_BYTES);
    let kept = parse_shell_env(&probe_output(&big(0)));
    assert_eq!(kept.len(), extras.len() + 16, "{:?}", names(&kept));
    assert_eq!(bytes(&kept), MAX_LOGIN_ENV_BYTES);
    assert!(parse_shell_env(&probe_output(&big(1))).is_empty());
}
