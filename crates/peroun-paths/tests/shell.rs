use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use peroun_paths::{Env, Os, find_node, login_shell_path, merge_paths, parse_shell_path};

fn env_with(os: Os, home: &Path, path: Vec<PathBuf>) -> Env {
    Env {
        os,
        home: home.to_path_buf(),
        vars: HashMap::new(),
        path,
    }
}

fn touch(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, b"#!/bin/sh\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

fn paths(items: &[&str]) -> Vec<PathBuf> {
    items.iter().map(PathBuf::from).collect()
}

#[test]
fn parse_marked_segment_ignores_noise() {
    let output =
        "Welcome back\nmotd line\n__PEROUN__/usr/bin:/opt/homebrew/bin::/usr/local/bin__\nbye\n";
    assert_eq!(
        parse_shell_path(output, Os::Linux),
        paths(&["/usr/bin", "/opt/homebrew/bin", "/usr/local/bin"])
    );
}

#[test]
fn parse_windows_separator() {
    let output = "__PEROUN__C:\\Windows;C:\\Tools;;C:\\Node__";
    assert_eq!(
        parse_shell_path(output, Os::Windows),
        paths(&["C:\\Windows", "C:\\Tools", "C:\\Node"])
    );
}

#[test]
fn parse_missing_marker_is_empty() {
    assert!(parse_shell_path("/usr/bin:/bin\n", Os::Linux).is_empty());
    assert!(parse_shell_path("", Os::Macos).is_empty());
}

#[test]
fn merge_keeps_order_and_dedupes() {
    let primary = paths(&["/a", "/b"]);
    let extra = paths(&["/b", "/c", "/a", "/d", "/c"]);
    assert_eq!(
        merge_paths(&primary, &extra),
        paths(&["/a", "/b", "/c", "/d"])
    );
}

#[test]
fn find_node_on_path() {
    let tmp = tempfile::tempdir().unwrap();
    let empty = tmp.path().join("empty");
    fs::create_dir_all(&empty).unwrap();
    let bin = tmp.path().join("bin");
    let node = bin.join("node");
    touch(&node);
    let env = env_with(Os::Linux, tmp.path(), vec![empty, bin]);
    assert_eq!(find_node(&env), Some(node));
}

#[test]
fn find_node_windows_exe() {
    let tmp = tempfile::tempdir().unwrap();
    let bin = tmp.path().join("bin");
    let node = bin.join("node.exe");
    touch(&node);
    let env = env_with(Os::Windows, tmp.path(), vec![bin]);
    assert_eq!(find_node(&env), Some(node));
}

#[test]
fn login_shell_path_none_on_windows() {
    let tmp = tempfile::tempdir().unwrap();
    let env = env_with(Os::Windows, tmp.path(), vec![]);
    assert_eq!(
        login_shell_path(&env, std::time::Duration::from_millis(200)),
        None
    );
}

#[cfg(unix)]
#[test]
fn login_shell_path_times_out() {
    use std::time::{Duration, Instant};

    let tmp = tempfile::tempdir().unwrap();
    let script = tmp.path().join("slow-shell");
    touch(&script);
    fs::write(&script, "#!/bin/sh\nsleep 5\n").unwrap();

    let os = if cfg!(target_os = "macos") {
        Os::Macos
    } else {
        Os::Linux
    };
    let mut env = env_with(os, tmp.path(), vec![]);
    env.vars
        .insert("SHELL".to_string(), script.to_string_lossy().into_owned());

    let start = Instant::now();
    let result = login_shell_path(&env, Duration::from_millis(200));
    assert_eq!(result, None);
    assert!(start.elapsed() < Duration::from_secs(1));
}
