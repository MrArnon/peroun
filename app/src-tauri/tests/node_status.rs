// Fake `node` programs are shell scripts.
#![cfg(unix)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use peroun_lib::node_check::status_of;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(3);
const TODAY: (i32, u32, u32) = (2027, 1, 1);
const HELPER_DIR: &str = "PEROUN_FAKE_NODE_RECORD_DIR";

fn fake_node(dir: &Path, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(dir).unwrap();
    let path = dir.join("node");
    fs::write(&path, format!("#!/bin/sh\n{body}")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn status(path: &Path) -> Value {
    serde_json::to_value(status_of(Some(path), TIMEOUT, TODAY)).unwrap()
}

#[test]
fn an_old_node_is_too_old() {
    let tmp = tempfile::tempdir().unwrap();
    let node = fake_node(tmp.path(), "echo v20.11.1\n");
    let s = status(&node);
    assert_eq!(s["state"], "tooOld", "{s}");
    assert_eq!(s["path"], json!(node.to_string_lossy()), "{s}");
    assert_eq!(s["version"], "20.11.1", "{s}");
    assert_eq!(s["major"], 20, "{s}");
    assert_eq!(s["endOfLife"], "2026-04-30", "{s}");
}

#[test]
fn a_hanging_node_is_unreadable_in_time() {
    let tmp = tempfile::tempdir().unwrap();
    let node = fake_node(tmp.path(), "sleep 30\necho v22.12.0\n");
    let started = Instant::now();
    let s = status(&node);
    let took = started.elapsed();
    assert!(took < Duration::from_secs(6), "status_of took {took:?}");
    assert_eq!(s["state"], "unreadable", "{s}");
    assert_eq!(s["path"], json!(node.to_string_lossy()), "{s}");
    assert_eq!(s["version"], Value::Null, "{s}");
}

#[test]
fn an_empty_answer_is_unreadable() {
    let tmp = tempfile::tempdir().unwrap();
    let node = fake_node(tmp.path(), "exit 0\n");
    let s = status(&node);
    assert_eq!(s["state"], "unreadable", "{s}");
    assert_eq!(s["path"], json!(node.to_string_lossy()), "{s}");
    assert_eq!(s["version"], Value::Null, "{s}");
    assert_eq!(s["major"], Value::Null, "{s}");
}

// The check runs in a helper process (this binary re-run) whose environment holds the loader
// variable, since a test may not change its own environment.
#[test]
fn it_runs_in_an_empty_folder_without_loader_vars() {
    if let Some(dir) = std::env::var_os(HELPER_DIR).map(PathBuf::from) {
        let s = status(&dir.join("node"));
        assert_eq!(s["state"], "endingSoon", "{s}");
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("fixture");
    let d = dir.display();
    fake_node(
        &dir,
        &format!(
            "pwd -P > '{d}/pwd'\nls -A | wc -l | tr -d ' ' > '{d}/entries'\n\
             if [ -n \"${{NODE_OPTIONS+x}}\" ]; then echo \"set:$NODE_OPTIONS\"; \
             else echo unset; fi > '{d}/node-options'\necho v22.12.0\n"
        ),
    );
    let status = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "it_runs_in_an_empty_folder_without_loader_vars",
            "--test-threads=1",
        ])
        .env(HELPER_DIR, &dir)
        .env("NODE_OPTIONS", "--fake-loader-option")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success(), "the helper's check failed");

    let read = |name: &str| {
        fs::read_to_string(dir.join(name))
            .unwrap()
            .trim()
            .to_string()
    };
    assert_eq!(read("node-options"), "unset");
    assert_eq!(read("entries"), "0", "the folder was not empty");
    let ran_in = PathBuf::from(read("pwd"));
    let here = fs::canonicalize(std::env::current_dir().unwrap()).unwrap();
    assert_ne!(ran_in, here, "it ran in the caller's folder");
    assert!(!ran_in.starts_with(fs::canonicalize(&dir).unwrap()));
    assert!(!ran_in.starts_with(fs::canonicalize(env!("CARGO_MANIFEST_DIR")).unwrap()));
}
