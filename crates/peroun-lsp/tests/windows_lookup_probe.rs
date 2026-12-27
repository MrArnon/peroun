//! The lookup with the agent table's fixed `pathext` on Windows, beside the files `npm` writes.
#![cfg(windows)]

use std::ffi::OsString;
use std::path::PathBuf;

use peroun_lsp::table::{Row, find_program};
use serde_json::{Value, json};

fn no_settings() -> Value {
    json!({})
}

fn fake_row() -> Row {
    Row {
        group: "fake",
        name: "Fake agent",
        files: &[],
        programs: &["fake-agent"],
        args: &[],
        root_markers: &[],
        topmost_root: false,
        hint: "fake-install fake-agent",
        settings: no_settings,
        init_options: no_settings,
    }
}

fn folder(name: &str, files: &[&str]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("peroun-lookup-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for f in files {
        std::fs::write(dir.join(f), "@echo off\r\n").unwrap();
    }
    dir
}

const PATHEXT: &str = ".COM;.EXE;.BAT;.CMD";

#[test]
fn the_cmd_wins_over_the_ps1_and_the_bare_shim() {
    let dir = folder("all", &["fake-agent", "fake-agent.cmd", "fake-agent.ps1"]);
    let found = find_program(
        &fake_row(),
        &OsString::from(&dir),
        Some(&OsString::from(PATHEXT)),
    );
    println!("probe: npm's three shims -> {found:?}");
    // The extension comes back in PATHEXT's case; Windows paths ignore case.
    let found = found.map(|p| p.to_string_lossy().to_lowercase());
    let want = dir.join("fake-agent.cmd").to_string_lossy().to_lowercase();
    assert_eq!(found, Some(want));
}

#[test]
fn a_ps1_alone_is_never_found() {
    let dir = folder("ps1", &["fake-agent.ps1"]);
    let found = find_program(
        &fake_row(),
        &OsString::from(&dir),
        Some(&OsString::from(PATHEXT)),
    );
    println!("probe: only a .ps1 -> {found:?}");
    assert_eq!(found, None);
}

#[test]
fn the_bare_shell_shim_is_found_when_no_cmd_is_there() {
    let dir = folder("bare", &["fake-agent", "fake-agent.ps1"]);
    let found = find_program(
        &fake_row(),
        &OsString::from(&dir),
        Some(&OsString::from(PATHEXT)),
    );
    println!("probe: a bare shim and a .ps1 -> {found:?}");
    assert_eq!(found, Some(dir.join("fake-agent")));
}
