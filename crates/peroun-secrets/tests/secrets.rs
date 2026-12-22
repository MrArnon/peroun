use std::fs;
use std::process::Command;

use peroun_secrets::{MemoryStore, SecretStore};

#[test]
fn memory_store_roundtrip() {
    let store = MemoryStore::new();
    assert_eq!(store.get("p1").unwrap(), None);
    store.set("p1", "sk-test-not-real").unwrap();
    assert_eq!(
        store.get("p1").unwrap().as_deref(),
        Some("sk-test-not-real")
    );
    store.set("p1", "sk-test-other").unwrap();
    assert_eq!(store.get("p1").unwrap().as_deref(), Some("sk-test-other"));
    store.delete("p1").unwrap();
    assert_eq!(store.get("p1").unwrap(), None);
    store.delete("p1").unwrap();
}

#[test]
fn peroun_key_prints_secret_or_fails() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("store.json");
    fs::write(&file, r#"{"p1":"sk-test-not-real"}"#).unwrap();
    let bin = env!("CARGO_BIN_EXE_peroun-key");

    let ok = Command::new(bin)
        .arg("p1")
        .env("PEROUN_KEY_TEST_STORE", &file)
        .output()
        .unwrap();
    assert!(ok.status.success());
    assert_eq!(
        String::from_utf8_lossy(&ok.stdout).trim_end(),
        "sk-test-not-real"
    );

    let missing = Command::new(bin)
        .arg("absent")
        .env("PEROUN_KEY_TEST_STORE", &file)
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(1));
    assert!(missing.stdout.is_empty());
    assert!(!missing.stderr.is_empty());
    assert!(!String::from_utf8_lossy(&missing.stderr).contains("sk-test-not-real"));
}
