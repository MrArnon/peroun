use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

use serde_json::{Map, Value, json};
use tempfile::TempDir;

const ENTRY: &str = "mcp-0123456789abcdef01234567";
const ABSENT: &str = "mcp-fedcba9876543210fedcba98";
const SECRET: &str = "fake-token-1234";
const USAGE: &str = "usage: peroun-mcp-env run <entry> -- <program> [args…] | headers <entry>";

struct Store {
    dir: TempDir,
    file: PathBuf,
}

fn store(entries: &[(&str, String)]) -> Store {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("store.json");
    let map: Map<String, Value> = entries
        .iter()
        .map(|(id, text)| (id.to_string(), Value::String(text.clone())))
        .collect();
    fs::write(&file, Value::Object(map).to_string()).unwrap();
    Store { dir, file }
}

fn entry(env: Value, headers: Value) -> String {
    json!({ "env": env, "headers": headers }).to_string()
}

fn saved_store() -> Store {
    store(&[
        (
            ENTRY,
            entry(
                json!({ "FAKE_SECRET": SECRET }),
                json!({ "Authorization": format!("Bearer {SECRET}") }),
            ),
        ),
        ("profile1", "sk-test-0000".to_string()),
    ])
}

fn helper(store: &Store, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_peroun-mcp-env"))
        .args(args)
        .env("PEROUN_KEY_TEST_STORE", &store.file)
        .env_remove("FAKE_SECRET")
        .current_dir(store.dir.path())
        .output()
        .unwrap()
}

#[cfg(unix)]
fn shell(script: &str) -> Vec<&str> {
    vec!["sh", "-c", script]
}

#[cfg(windows)]
fn shell(script: &str) -> Vec<&str> {
    vec!["cmd", "/C", script]
}

fn run_args<'a>(id: &'a str, program: &[&'a str]) -> Vec<&'a str> {
    let mut args = vec!["run", id, "--"];
    args.extend_from_slice(program);
    args
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn assert_no_fragment(haystack: &str, secret: &str) {
    let chars: Vec<char> = secret.chars().collect();
    for window in chars.windows(4) {
        let fragment: String = window.iter().collect();
        assert!(
            !haystack.contains(&fragment),
            "{fragment:?} survived in {haystack:?}"
        );
    }
}

fn assert_no_values(out: &Output) {
    for text in [stdout(out), stderr(out)] {
        assert_no_fragment(&text, SECRET);
        assert!(!text.contains("sk-test"), "{text:?}");
        assert!(!text.contains("Bearer"), "{text:?}");
    }
}

#[test]
fn run_passes_saved_env() {
    let s = saved_store();
    #[cfg(unix)]
    let program = [
        "sh",
        "-c",
        r#"printf '%s|%s|%s' "$FAKE_SECRET" "$PEROUN_TEST_MARK" "$1""#,
        "sh",
        "two words",
    ];
    #[cfg(windows)]
    let program = ["cmd", "/C", "echo %FAKE_SECRET% %PEROUN_TEST_MARK%"];

    let out = Command::new(env!("CARGO_BIN_EXE_peroun-mcp-env"))
        .args(run_args(ENTRY, &program))
        .env("PEROUN_KEY_TEST_STORE", &s.file)
        .env("FAKE_SECRET", "inherited-other")
        .env("PEROUN_TEST_MARK", "kept")
        .current_dir(s.dir.path())
        .output()
        .unwrap();

    assert!(out.status.success(), "{:?} {}", out.status, stderr(&out));
    #[cfg(unix)]
    assert_eq!(stdout(&out), "fake-token-1234|kept|two words");
    #[cfg(windows)]
    assert_eq!(stdout(&out).trim_end(), "fake-token-1234 kept");
    assert!(!stdout(&out).contains("inherited-other"));
    assert_no_fragment(&stderr(&out), SECRET);
}

#[test]
fn run_missing_entry_fails_without_values() {
    let s = saved_store();
    let marker = s.dir.path().join("ran");
    let out = helper(&s, &run_args(ABSENT, &shell("echo ran > ran")));
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty(), "{}", stdout(&out));
    assert!(
        stderr(&out).contains("no secrets saved for this server"),
        "{}",
        stderr(&out)
    );
    assert!(!stderr(&out).contains(ABSENT), "{}", stderr(&out));
    assert_no_values(&out);
    assert!(!marker.exists());
}

#[test]
fn run_forwards_exit_code() {
    let s = saved_store();
    let out = helper(&s, &run_args(ENTRY, &shell("exit 7")));
    assert_eq!(out.status.code(), Some(7));
    let out = helper(&s, &run_args(ENTRY, &shell("exit 0")));
    assert_eq!(out.status.code(), Some(0));
    assert_no_values(&out);
}

#[test]
fn headers_prints_json() {
    let s = saved_store();
    let out = helper(&s, &["headers", ENTRY]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        "{\"Authorization\":\"Bearer fake-token-1234\"}\n"
    );
    assert!(out.stderr.is_empty(), "{}", stderr(&out));

    let two = store(&[(
        ENTRY,
        entry(
            json!({}),
            json!({ "X-Api-Key": "sk-test-0001", "Authorization": "Bearer sk-test-0002" }),
        ),
    )]);
    let out = helper(&two, &["headers", ENTRY]);
    assert_eq!(out.status.code(), Some(0));
    let text = stdout(&out);
    assert!(
        text.ends_with('\n') && !text.trim_end().contains('\n'),
        "{text:?}"
    );
    let parsed: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        parsed,
        json!({ "Authorization": "Bearer sk-test-0002", "X-Api-Key": "sk-test-0001" })
    );
}

#[test]
fn headers_missing_entry_fails() {
    let s = saved_store();
    let out = helper(&s, &["headers", ABSENT]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty(), "{}", stdout(&out));
    assert!(
        stderr(&out).contains("no secrets saved for this server"),
        "{}",
        stderr(&out)
    );
    assert_no_values(&out);

    for bad in ["profile1", "mcp-0123456789ABCDEF01234567", "x; touch pwned"] {
        let out = helper(&s, &["headers", bad]);
        assert_eq!(out.status.code(), Some(2), "{bad:?}");
        assert!(out.stdout.is_empty(), "{bad:?}: {}", stdout(&out));
        assert!(
            stderr(&out).contains("invalid entry id"),
            "{bad:?}: {}",
            stderr(&out)
        );
        assert_no_values(&out);
    }
    assert!(!s.dir.path().join("pwned").exists());
}

#[test]
fn run_with_invalid_id_starts_nothing() {
    let s = saved_store();
    let marker = s.dir.path().join("ran");
    for bad in ["profile1", "mcp-0123456789abcdef0123456", "x; touch pwned"] {
        let out = helper(&s, &run_args(bad, &shell("echo ran > ran")));
        assert_eq!(out.status.code(), Some(2), "{bad:?}");
        assert!(out.stdout.is_empty(), "{bad:?}");
        assert!(
            stderr(&out).contains("invalid entry id"),
            "{bad:?}: {}",
            stderr(&out)
        );
        assert_no_values(&out);
    }
    assert!(!marker.exists());
    assert!(!s.dir.path().join("pwned").exists());
}

#[test]
fn usage_errors_exit_2() {
    let s = saved_store();
    let cases: [&[&str]; 7] = [
        &[],
        &["bogus"],
        &["run"],
        &["run", ENTRY],
        &["run", ENTRY, "--"],
        &["run", ENTRY, "sh"],
        &["headers"],
    ];
    for args in cases {
        let out = helper(&s, args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}: {}", stdout(&out));
        assert!(stderr(&out).contains(USAGE), "{args:?}: {}", stderr(&out));
        assert_no_values(&out);
    }
}

#[test]
fn program_that_cannot_start_exits_127() {
    let s = saved_store();
    let missing = s.dir.path().join("no-such-server-program");
    let missing = missing.to_str().unwrap();
    let out = helper(&s, &run_args(ENTRY, &[missing, "--token", "x"]));
    assert_eq!(out.status.code(), Some(127));
    assert!(out.stdout.is_empty());
    assert!(
        stderr(&out).contains("could not start the server program"),
        "{}",
        stderr(&out)
    );
    assert!(
        !stderr(&out).contains("no-such-server-program"),
        "{}",
        stderr(&out)
    );
    assert_no_values(&out);
}

#[test]
fn unreadable_entry_never_echoes_its_text() {
    let s = store(&[(ENTRY, format!("not json {SECRET}"))]);
    let headers = helper(&s, &["headers", ENTRY]);
    let run = helper(&s, &run_args(ENTRY, &shell("echo ran")));
    for out in [headers, run] {
        assert!(!out.status.success());
        assert!(out.stdout.is_empty(), "{}", stdout(&out));
        assert!(!out.stderr.is_empty());
        assert_no_values(&out);
    }
}
