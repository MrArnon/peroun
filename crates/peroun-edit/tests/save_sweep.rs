use std::fs;
use std::time::{Duration, SystemTime};

use peroun_edit::save::{Saved, save};
use peroun_edit::text::hash_hex;

fn aged(path: &std::path::Path, by: Duration) {
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(SystemTime::now() - by).unwrap();
}

#[test]
fn a_save_removes_temporary_files_a_crash_left() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fake.txt");
    fs::write(&path, b"fake theirs\n").unwrap();
    let stale = dir.path().join(".peroun-0123456789abcdef.tmp");
    let young = dir.path().join(".peroun-fedcba9876543210.tmp");
    let other = dir.path().join(".peroun-fake-notes.tmp");
    for p in [&stale, &young, &other] {
        fs::write(p, b"fake unsaved text\n").unwrap();
    }
    aged(&stale, Duration::from_secs(600));
    aged(&other, Duration::from_secs(600));

    let got = save(&path, b"fake mine\n", &hash_hex(b"fake theirs\n"), 1024).unwrap();
    assert!(matches!(got, Saved::Written(_)), "{got:?}");
    assert!(!stale.exists(), "an old temporary file is removed");
    assert!(young.exists(), "a running save's file is kept");
    assert!(other.exists(), "a name Peroun never makes is kept");
    let mut names: Vec<String> = fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            ".peroun-fake-notes.tmp",
            ".peroun-fedcba9876543210.tmp",
            "fake.txt"
        ]
    );
}
