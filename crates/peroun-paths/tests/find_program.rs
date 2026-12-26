use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use peroun_paths::shell::LoginShell;
use peroun_paths::{find_program, sidecar_env};

fn path_of(dirs: &[&Path]) -> OsString {
    std::env::join_paths(dirs).unwrap()
}

fn touch(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, b"fake").unwrap();
}

#[cfg(unix)]
fn executable(path: &Path, on: bool) {
    use std::os::unix::fs::PermissionsExt;
    touch(path);
    let mode = if on { 0o755 } else { 0o644 };
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

#[cfg(windows)]
fn executable(path: &Path, _on: bool) {
    touch(path);
}

fn folders() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let root = dunce_like(tmp.path());
    let (one, two) = (root.join("one"), root.join("two"));
    fs::create_dir_all(&one).unwrap();
    fs::create_dir_all(&two).unwrap();
    (tmp, one, two)
}

fn dunce_like(path: &Path) -> PathBuf {
    let canonical = path.canonicalize().unwrap();
    let text = canonical.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) => PathBuf::from(rest),
        None => canonical,
    }
}

/// Windows compares names without case, and a found name may carry `PATHEXT`'s spelling.
fn norm(path: Option<PathBuf>) -> Option<String> {
    let text = path?.to_string_lossy().into_owned();
    Some(if cfg!(windows) {
        text.to_lowercase()
    } else {
        text
    })
}

#[cfg(unix)]
fn relative_to_cwd(target: &Path) -> PathBuf {
    let cwd = dunce_like(&std::env::current_dir().unwrap());
    let mut relative = PathBuf::new();
    for _ in cwd.components().skip(1) {
        relative.push("..");
    }
    relative.push(target.strip_prefix("/").unwrap());
    relative
}

#[test]
fn find_program_looks_in_order() {
    let (_tmp, one, two) = folders();
    let ext = if cfg!(windows) { ".exe" } else { "" };
    let pathext = cfg!(windows).then(|| OsString::from(".COM;.EXE;.BAT;.CMD"));
    let pathext = pathext.as_deref();
    executable(&one.join(format!("fake-second{ext}")), true);
    executable(&two.join(format!("fake-first{ext}")), true);
    let both = path_of(&[&one, &two]);

    let found = find_program(&["fake-first", "fake-second"], &both, pathext);
    assert_eq!(
        norm(found),
        norm(Some(two.join(format!("fake-first{ext}"))))
    );
    let found = find_program(&["fake-second", "fake-first"], &both, pathext);
    assert_eq!(
        norm(found),
        norm(Some(one.join(format!("fake-second{ext}"))))
    );
    let found = find_program(&["fake-absent", "fake-first"], &both, pathext);
    assert_eq!(
        norm(found),
        norm(Some(two.join(format!("fake-first{ext}"))))
    );

    executable(&one.join(format!("fake-first{ext}")), true);
    let found = find_program(&["fake-first"], &both, pathext);
    assert_eq!(
        norm(found),
        norm(Some(one.join(format!("fake-first{ext}"))))
    );
    let found = find_program(&["fake-first"], &path_of(&[&two, &one]), pathext);
    assert_eq!(
        norm(found),
        norm(Some(two.join(format!("fake-first{ext}"))))
    );

    assert_eq!(find_program(&["fake-absent"], &both, pathext), None);
    assert_eq!(find_program(&[], &both, pathext), None);
    assert_eq!(
        find_program(&["fake-first"], &OsString::new(), pathext),
        None
    );
    let missing = one.parent().unwrap().join("missing");
    let found = find_program(&["fake-first"], &path_of(&[&missing, &two]), pathext);
    assert_eq!(
        norm(found),
        norm(Some(two.join(format!("fake-first{ext}"))))
    );

    #[cfg(unix)]
    unix_rules(&one, &two);
    #[cfg(windows)]
    windows_rules(&one, &two);
}

#[cfg(unix)]
fn unix_rules(one: &Path, two: &Path) {
    let root = one.parent().unwrap();
    let rel = root.join("rel");
    executable(&rel.join("fake-unix"), true);
    let relative = relative_to_cwd(&rel);
    assert!(relative.is_relative() && relative.join("fake-unix").is_file());
    executable(&two.join("fake-unix"), true);
    let found = find_program(&["fake-unix"], &path_of(&[&relative, two]), None);
    assert_eq!(found, Some(two.join("fake-unix")));

    executable(&one.join("fake-plain"), false);
    executable(&two.join("fake-plain"), true);
    let found = find_program(&["fake-plain"], &path_of(&[one, two]), None);
    assert_eq!(found, Some(two.join("fake-plain")));

    fs::create_dir_all(one.join("fake-folder")).unwrap();
    executable(&two.join("fake-folder"), true);
    let found = find_program(&["fake-folder"], &path_of(&[one, two]), None);
    assert_eq!(found, Some(two.join("fake-folder")));

    executable(&one.join("fake-only-plain"), false);
    assert_eq!(
        find_program(&["fake-only-plain"], &path_of(&[one]), None),
        None
    );
}

#[cfg(windows)]
fn windows_rules(one: &Path, two: &Path) {
    use std::ffi::OsStr;
    let all = Some(OsStr::new(".COM;.EXE;.BAT;.CMD"));
    touch(&one.join("fake-shim.cmd"));
    let found = find_program(&["fake-shim"], &path_of(&[one]), all);
    assert_eq!(norm(found), norm(Some(one.join("fake-shim.cmd"))));
    assert_eq!(
        find_program(&["fake-shim"], &path_of(&[one]), Some(OsStr::new(".EXE"))),
        None
    );
    let found = find_program(
        &["fake-shim.cmd"],
        &path_of(&[one]),
        Some(OsStr::new(".EXE")),
    );
    assert_eq!(norm(found), norm(Some(one.join("fake-shim.cmd"))));

    touch(&two.join("fake-both.exe"));
    touch(&two.join("fake-both.cmd"));
    touch(&two.join("fake-both"));
    let found = find_program(
        &["fake-both"],
        &path_of(&[two]),
        Some(OsStr::new(".EXE;.CMD")),
    );
    assert_eq!(norm(found), norm(Some(two.join("fake-both.exe"))));
    let found = find_program(
        &["fake-both"],
        &path_of(&[two]),
        Some(OsStr::new(".CMD;.EXE")),
    );
    assert_eq!(norm(found), norm(Some(two.join("fake-both.cmd"))));

    touch(&two.join("fake-bare"));
    let found = find_program(&["fake-bare"], &path_of(&[two]), all);
    assert_eq!(norm(found), norm(Some(two.join("fake-bare"))));
}

fn vars(items: &[(&str, &str)]) -> Vec<(String, String)> {
    items
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect()
}

#[test]
fn loader_variables_are_moved() {
    let moved = sidecar_env(vars(&[
        ("NODE_OPTIONS", "--x"),
        ("LD_PRELOAD", "/l"),
        ("PEROUN_AGENT_ENV_HOME", "/h"),
        ("HOME", "/home/a"),
    ]));
    assert_eq!(
        moved,
        vars(&[
            ("PEROUN_AGENT_ENV_NODE_OPTIONS", "--x"),
            ("PEROUN_AGENT_ENV_LD_PRELOAD", "/l"),
            ("HOME", "/home/a"),
        ])
    );
    assert!(sidecar_env(Vec::new()).is_empty());

    let lower = sidecar_env(vars(&[("node_options", "--y"), ("PATH", "/fake/bin")]));
    let has_plain = lower
        .iter()
        .any(|(k, _)| k.eq_ignore_ascii_case("NODE_OPTIONS"));
    let has_moved = lower
        .iter()
        .any(|(k, v)| k.eq_ignore_ascii_case("PEROUN_AGENT_ENV_NODE_OPTIONS") && v == "--y");
    if cfg!(windows) {
        assert!(!has_plain && has_moved, "{lower:?}");
    } else {
        assert_eq!(
            lower,
            vars(&[("node_options", "--y"), ("PATH", "/fake/bin")])
        );
    }
    assert!(lower.contains(&("PATH".to_string(), "/fake/bin".to_string())));
}

#[test]
fn login_shell_debug_shows_names_only() {
    let shell = LoginShell {
        path: vec![PathBuf::from("/fake/bin")],
        agent_vars: vars(&[("ALPHA_TOKEN", "secret-token-x")]),
        env: vars(&[
            ("ALPHA_TOKEN", "secret-token-x"),
            ("GAMMA_KEY", "secret-token-z"),
        ]),
    };
    for text in [format!("{shell:?}"), format!("{shell:#?}")] {
        assert!(text.contains("ALPHA_TOKEN"), "{text}");
        assert!(text.contains("GAMMA_KEY"), "{text}");
        assert!(!text.contains("secret-token-x"), "{text}");
        assert!(!text.contains("secret-token-z"), "{text}");
    }
}
