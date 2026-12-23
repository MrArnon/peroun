#![cfg(target_os = "macos")]

use std::fs;

use peroun_lib::{OpenAction, entry_facts, open_action};

#[test]
fn an_open_with_choice_on_the_file_reveals_it() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("notes.txt");
    fs::write(&file, "plain text").unwrap();
    let facts = entry_facts(&file, &fs::metadata(&file).unwrap());
    assert_eq!(open_action(&file, facts), OpenAction::Open);

    xattr::set(&file, "com.apple.LaunchServices.OpenWith", b"bplist00").unwrap();
    let facts = entry_facts(&file, &fs::metadata(&file).unwrap());
    assert!(facts.alias);
    assert_eq!(open_action(&file, facts), OpenAction::Reveal);
}

#[test]
fn an_unreadable_open_with_attribute_reveals_the_file() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("notes.txt");
    fs::write(&file, "plain text").unwrap();
    let meta = fs::metadata(&file).unwrap();
    fs::remove_file(&file).unwrap();
    let facts = entry_facts(&file, &meta);
    assert!(facts.alias);
    assert_eq!(open_action(&file, facts), OpenAction::Reveal);
}
