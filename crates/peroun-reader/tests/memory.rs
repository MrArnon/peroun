mod reader_common;

use std::time::Duration;

use peroun_reader_protocol::limits::Limits;
use reader_common::*;
use serde_json::json;

const KIB: u64 = 1024;
const TIB: u64 = 1024 * 1024 * MIB;

fn bomb() -> std::path::PathBuf {
    fixture("viewers-4b/tables", "bomb.parquet")
}

fn ended_out_of_memory(reader: &mut Reader, status: std::process::ExitStatus) {
    exited_with(status, OOM_EXIT);
    let stderr = reader.stderr();
    assert!(stderr.contains("reader: out of memory"), "{stderr:?}");
    assert!(reader.home.is_empty(), "nothing is written into HOME");
}

#[test]
fn heap_cap_ends_the_reader() {
    let capped = format!(r#"{{"heap":{}}}"#, 64 * MIB);
    let mut reader = Reader::start(Some(&capped));
    reader.request(open_parquet(&bomb()));
    if let Some(answer) = reader.answer() {
        assert!(
            answer.get("ok").is_some(),
            "the open failed some other way: {answer}"
        );
        reader.request(rows(0, 10));
        assert_eq!(
            reader.answer(),
            None,
            "a capped reader does not answer the bomb's rows"
        );
    }
    let status = reader.exit_within(WAIT);
    ended_out_of_memory(&mut reader, status);

    let mut reader = Reader::start(None);
    let opened = reader.result(open_parquet(&bomb()));
    if opened.is_ok() {
        let _ = reader.result(rows(0, 10));
    }
    assert_eq!(reader.ok(close()), json!({}), "the reader is still there");
    exited_with(reader.exit_within(WAIT), 0);
    assert!(reader.home.is_empty());

    let tested = format!(r#"{{"heap":{},"test":true}}"#, 64 * MIB);
    let mut reader = Reader::start(Some(&tested));
    let status = reader.ends_on(test_allocate(128 * MIB));
    ended_out_of_memory(&mut reader, status);

    let mut reader = Reader::start(Some(&tested));
    reader.ok(open_parquet(&epsilon("zstd")));
    let status = reader.ends_on(json!({ "op": "testCrash" }));
    exited_with(status, CRASH_EXIT);
    assert!(reader.home.is_empty(), "a crash writes no report");
}

fn same(a: &Limits, b: &Limits) {
    assert_eq!(a.heap, b.heap, "heap");
    assert_eq!(a.address_space, b.address_space, "address_space");
    assert_eq!(a.start, b.start, "start");
    assert_eq!(a.open, b.open, "open");
    assert_eq!(a.page, b.page, "page");
    assert_eq!(a.long, b.long, "long");
    assert_eq!(a.line, b.line, "line");
    assert_eq!(a.preview_bytes, b.preview_bytes, "preview_bytes");
    assert_eq!(a.test, b.test, "test");
}

#[test]
fn smaller_limits_come_from_the_environment() {
    let defaults = Limits::default();
    assert!(!defaults.test, "test-only requests are off by default");
    same(&Limits::from_env(None), &defaults);

    let var = json!({
        "heap": MIB, "addressSpace": MIB, "line": KIB, "previewBytes": KIB,
        "start": 1, "open": 2, "page": 3, "long": 4, "test": true,
    })
    .to_string();
    let limits = Limits::from_env(Some(&var));
    assert_eq!(limits.heap as u64, MIB);
    assert_eq!(limits.address_space, MIB);
    assert_eq!(limits.line as u64, KIB);
    assert_eq!(limits.preview_bytes as u64, KIB);
    assert_eq!(limits.start, Duration::from_secs(1));
    assert_eq!(limits.open, Duration::from_secs(2));
    assert_eq!(limits.page, Duration::from_secs(3));
    assert_eq!(limits.long, Duration::from_secs(4));
    assert!(limits.test);

    let one = Limits::from_env(Some(r#"{"heap":1048576}"#));
    assert_eq!(one.heap as u64, MIB);
    same(
        &Limits {
            heap: defaults.heap,
            ..one
        },
        &defaults,
    );

    let zero = Limits::from_env(Some(r#"{"page":0}"#));
    assert_eq!(zero.page, Duration::ZERO, "zero counts as smaller");
}

#[test]
fn larger_limits_are_ignored() {
    let defaults = Limits::default();
    let var = json!({
        "heap": TIB, "addressSpace": 64 * TIB, "line": TIB, "previewBytes": TIB,
        "start": 1_000_000_000u64, "open": 1_000_000_000u64, "page": 1_000_000_000u64,
        "long": 1_000_000_000u64,
    })
    .to_string();
    same(&Limits::from_env(Some(&var)), &defaults);

    for garbage in [
        "",
        "not json",
        "[1,2,3]",
        "1048576",
        r#"{"heap":"1048576"}"#,
        r#"{"heap":-1}"#,
        r#"{"heap":1.5}"#,
        r#"{"heap":null}"#,
        r#"{"test":"yes"}"#,
        r#"{"unknown":1}"#,
        r#"{"heap":1048576"#,
    ] {
        let limits = Limits::from_env(Some(garbage));
        same(&limits, &defaults);
    }
}

#[cfg(target_os = "linux")]
#[test]
fn address_space_is_limited_on_linux() {
    let var = format!(r#"{{"addressSpace":{},"test":true}}"#, 256 * MIB);
    let mut reader = Reader::start(Some(&var));
    let echo = reader.ok(test_echo());
    let text = echo["limits"].as_str().expect("limits is text");
    let values = limit_values(text, &["Max address space"]).expect("the address space limit");
    assert!(!values.is_empty(), "{text}");
    assert!(
        values.iter().all(|v| *v == 256 * MIB),
        "{values:?} in {text}"
    );

    reader.request(test_allocate(512 * MIB));
    assert_eq!(
        reader.answer(),
        None,
        "512 MiB is not allocated under 256 MiB"
    );
    let status = reader.exit_within(WAIT);
    assert!(!status.success(), "{status:?}");
    assert!(reader.home.is_empty());
}

#[cfg(windows)]
#[test]
fn job_limits_are_read_back() {
    use peroun_winproc::{Job, JobLimits};

    fn echoed(reader: &mut Reader) -> JobLimits {
        let echo = reader.ok(test_echo());
        let text = echo["limits"].as_str().expect("limits is text");
        serde_json::from_str(text).unwrap_or_else(|e| panic!("{text:?} is not JobLimits: {e}"))
    }

    let job = Job::kill_on_close().unwrap();
    job.limit_memory(512 * MIB).unwrap();
    job.limit_active_processes(1).unwrap();
    let mut reader = Reader::start(Some(r#"{"test":true}"#));
    job.assign(reader.pid()).unwrap();
    let limits = echoed(&mut reader);
    assert_eq!(limits.process_memory, Some(512 * MIB));
    assert_eq!(limits.active_processes, Some(1));
    assert_eq!(reader.ok(close()), json!({}));
    exited_with(reader.exit_within(WAIT), 0);

    let plain = Job::kill_on_close().unwrap();
    let mut reader = Reader::start(Some(r#"{"test":true}"#));
    plain.assign(reader.pid()).unwrap();
    let limits = echoed(&mut reader);
    assert_eq!(limits.process_memory, None);
    assert_eq!(limits.active_processes, None);
    assert_eq!(reader.ok(close()), json!({}));
    exited_with(reader.exit_within(WAIT), 0);
}
