use std::cell::Cell;

use peroun_lib::git_init_notice_with;

#[test]
fn no_usable_git_skips_with_the_not_found_notice() {
    let tmp = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let cwd = tmp.path().to_string_lossy().into_owned();
    assert_eq!(
        git_init_notice_with(&cwd, true, || None),
        Some(format!(
            "Did not create a git repository in {cwd}: git was not found"
        ))
    );
    assert!(!tmp.path().join(".git").exists());
}

#[test]
fn git_is_not_looked_for_when_nothing_would_run() {
    let asked = Cell::new(0);
    let find = || {
        asked.set(asked.get() + 1);
        None
    };
    let project = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    assert_eq!(
        git_init_notice_with(&project.path().to_string_lossy(), false, find),
        None
    );
    let temp = tempfile::tempdir().unwrap();
    assert_eq!(
        git_init_notice_with(&temp.path().to_string_lossy(), true, find),
        None
    );
    assert_eq!(asked.get(), 0);
}
