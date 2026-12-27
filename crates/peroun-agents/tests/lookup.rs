use std::fs;
use std::path::{Path, PathBuf};

use peroun_agents::table::windows_extensions;

fn program(dir: &Path, file: &str) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    let path = dir.join(file);
    fs::write(&path, b"#!/bin/sh\nexit 0\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    path
}

#[test]
fn a_bare_name_never_shadows_a_later_folder_s_shim() {
    let tmp = tempfile::tempdir().unwrap();
    let (early, late) = (tmp.path().join("early"), tmp.path().join("late"));
    program(&early, "fake-agent");
    let shim = program(&late, "fake-agent.CMD");
    let path = std::env::join_paths([&early, &late]).unwrap();
    let extensions = windows_extensions(None);
    assert_eq!(extensions, [".COM", ".EXE", ".BAT", ".CMD"]);
    assert_eq!(
        peroun_paths::find_program_as(&["fake-agent"], &path, &extensions),
        Some(shim)
    );
}

#[cfg(windows)]
#[test]
fn a_row_is_found_only_with_an_agent_extension() {
    use peroun_agents::table::{AGENT_PATHEXT, find, row};
    let tmp = tempfile::tempdir().unwrap();
    let (early, late) = (tmp.path().join("early"), tmp.path().join("late"));
    program(&early, "gemini");
    let shim = program(&late, "gemini.CMD");
    let path = std::env::join_paths([&early, &late]).unwrap();
    let pathext = std::ffi::OsStr::new(AGENT_PATHEXT);
    assert_eq!(
        find(row("gemini").unwrap(), &path, Some(pathext)),
        Some(shim)
    );
}
