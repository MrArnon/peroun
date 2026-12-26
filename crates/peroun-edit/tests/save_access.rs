#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;

use peroun_edit::save::{read_only, save};
use peroun_edit::text::{EditError, hash_hex};

/// A process that writes through missing permission bits (root) cannot check the rule.
fn bits_bind(path: &std::path::Path) -> bool {
    fs::OpenOptions::new().append(true).open(path).is_err()
}

#[test]
fn a_file_without_the_owner_write_bit_is_read_only() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fake-group-writable.txt");
    fs::write(&path, b"fake theirs\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o464)).unwrap();
    if !bits_bind(&path) {
        eprintln!("skipped: permission bits do not bind this process");
        return;
    }
    assert!(read_only(&path));
    let got = save(&path, b"fake mine\n", &hash_hex(b"fake theirs\n"), 1024);
    assert_eq!(got, Err(EditError::ReadOnly));
    assert_eq!(fs::read(&path).unwrap(), b"fake theirs\n");
    let left: Vec<_> = fs::read_dir(dir.path()).unwrap().flatten().collect();
    assert_eq!(left.len(), 1, "nothing else is written");
}

#[test]
fn an_owner_writable_file_is_not_read_only() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fake-mine.txt");
    fs::write(&path, b"fake\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    assert!(!read_only(&path));
}
