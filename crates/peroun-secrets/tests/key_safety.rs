use std::fs;
use std::process::Command;

#[test]
fn peroun_key_rejects_injection_ids() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("store.json");
    fs::write(&file, r#"{"x; touch pwned":"sk-test-not-real"}"#).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_peroun-key"))
        .arg("x; touch pwned")
        .env("PEROUN_KEY_TEST_STORE", &file)
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert!(!dir.path().join("pwned").exists());
}

#[test]
fn peroun_key_without_an_id_fails() {
    let out = Command::new(env!("CARGO_BIN_EXE_peroun-key"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
}
