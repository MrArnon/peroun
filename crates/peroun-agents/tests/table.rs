use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};

use peroun_agents::rows::rows;
use peroun_agents::table::{AGENT_PATHEXT, command, find, row};
use tempfile::TempDir;

fn program(dir: &Path, name: &str) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    let file = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    let path = dir.join(file);
    fs::write(&path, b"#!/bin/sh\nexit 0\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    path
}

fn pathext() -> Option<&'static OsStr> {
    cfg!(windows).then(|| OsStr::new(AGENT_PATHEXT))
}

fn path_of(dirs: &[&Path]) -> OsString {
    std::env::join_paths(dirs).unwrap()
}

fn same(a: &Path, b: &Path) -> bool {
    fs::canonicalize(a).unwrap() == fs::canonicalize(b).unwrap()
}

type Row = (
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
    &'static str,
    &'static str,
);

const TABLE: [Row; 7] = [
    ("codex-acp", &["codex-acp"], &[], "npm", "Apache-2.0"),
    ("gemini", &["gemini"], &["--acp"], "npm", "Apache-2.0"),
    (
        "copilot",
        &["copilot"],
        &["--acp", "--stdio"],
        "npm",
        "Proprietary (its makers' licence and terms)",
    ),
    ("opencode", &["opencode"], &["acp"], "npm", "MIT"),
    ("qwen", &["qwen"], &["--acp"], "npm", "Apache-2.0"),
    ("vibe-acp", &["vibe-acp"], &[], "uv", "Apache-2.0"),
    ("kimi", &["kimi"], &["acp"], "npm", "MIT"),
];

#[test]
fn rows_are_in_order_with_their_licences() {
    let all = rows();
    assert_eq!(all.len(), TABLE.len());
    for (got, (id, programs, args, hint, licence)) in all.iter().zip(TABLE) {
        assert_eq!(got.id, id);
        assert_eq!(got.programs, programs, "{id}");
        assert_eq!(got.args, args, "{id}");
        assert_eq!(got.hint, hint, "{id}");
        assert_eq!(got.licence, licence, "{id}");
        assert!(!got.licence.trim().is_empty(), "{id}");
        assert!(!got.hint.is_empty(), "{id}");
        assert!(!got.hint.chars().any(char::is_whitespace), "{id}");
        assert!(["npm", "uv"].contains(&got.hint), "{id}");
    }
    assert!(all.iter().all(|r| r.id != "goose"));
}

#[test]
fn row_ids_are_their_first_word() {
    for r in rows() {
        assert_eq!(r.id, r.programs[0]);
        assert_eq!(row(r.id).map(|found| found.id), Some(r.id));
        let mut words = vec![r.programs[0]];
        words.extend_from_slice(r.args);
        assert_eq!(command(r), words.join(" "));
    }
    assert_eq!(command(row("gemini").unwrap()), "gemini --acp");
    assert_eq!(command(row("copilot").unwrap()), "copilot --acp --stdio");
    assert_eq!(command(row("codex-acp").unwrap()), "codex-acp");
    assert_eq!(command(row("kimi").unwrap()), "kimi acp");
    assert!(row("no-such-agent").is_none());
    assert!(row("").is_none());
    assert!(row("custom-1").is_none());
}

#[test]
fn programs_are_found_on_the_path_in_order() {
    let tmp = TempDir::new().unwrap();
    let (empty, one, two) = (
        tmp.path().join("empty"),
        tmp.path().join("one"),
        tmp.path().join("two"),
    );
    fs::create_dir_all(&empty).unwrap();
    let first = program(&one, "gemini");
    let second = program(&two, "gemini");
    program(&empty.join("nested"), "gemini");
    let gemini = row("gemini").unwrap();

    let found = find(gemini, &path_of(&[&empty, &one, &two]), pathext()).unwrap();
    assert!(same(&found, &first), "{}", found.display());
    let found = find(gemini, &path_of(&[&two, &one]), pathext()).unwrap();
    assert!(same(&found, &second), "{}", found.display());

    assert_eq!(find(gemini, &path_of(&[&empty]), pathext()), None);
    assert_eq!(
        find(row("qwen").unwrap(), &path_of(&[&one, &two]), pathext()),
        None
    );
}
