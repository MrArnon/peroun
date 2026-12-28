#![cfg(unix)]

mod reader_common;

use std::fs::File;

use reader_common::*;
use serde_json::json;

const FSIZE: &[&str] = &["RLIMIT_FSIZE", "Max file size", "FSIZE", "file size"];
const NOFILE: &[&str] = &["RLIMIT_NOFILE", "Max open files", "NOFILE", "open files"];

/// The descriptors the reader holds, seen from outside it.
fn descriptors(pid: u32) -> u64 {
    #[cfg(target_os = "linux")]
    {
        std::fs::read_dir(format!("/proc/{pid}/fd"))
            .unwrap()
            .count() as u64
    }
    #[cfg(not(target_os = "linux"))]
    {
        let lsof = if std::path::Path::new("/usr/sbin/lsof").exists() {
            "/usr/sbin/lsof"
        } else {
            "lsof"
        };
        let out = std::process::Command::new(lsof)
            .args(["-n", "-P", "-p", &pid.to_string(), "-F", "f"])
            .output()
            .expect("lsof runs");
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|line| line.strip_prefix('f'))
            .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
            .count() as u64
    }
}

/// Pages, sorts, finds and filters through the reader and on the same file in this process.
fn same_answers(
    reader: &mut Reader,
    local: &mut Local,
    offsets: &[u64],
    column: u32,
    (text, word): (usize, &str),
) {
    for &offset in offsets {
        assert_eq!(
            reader.result(rows(offset, 400)),
            local.rows(offset, 400),
            "rows at {offset}"
        );
    }
    let sorted = reader.result(sort(Some(column), false));
    assert_eq!(
        sorted,
        local.sort(Some(column as usize), false),
        "sort on {column}"
    );
    assert!(sorted.is_ok(), "{sorted:?}");
    assert_eq!(
        reader.result(rows(0, 100)),
        local.rows(0, 100),
        "rows after the sort"
    );
    assert_eq!(reader.result(find(word)), local.find(word), "find {word}");
    let filtered = reader.result(filter(&contains(text, word)));
    assert_eq!(
        filtered,
        local.filter(contains(text, word)),
        "filter on {text}"
    );
    assert_eq!(
        reader.result(rows(0, 100)),
        local.rows(0, 100),
        "rows after the filter"
    );
}

#[test]
fn the_reader_is_sealed_after_open() {
    let path = epsilon("zstd");
    let second = wide();
    let mut reader = Reader::start(Some(r#"{"test":true}"#));
    let before = reader.ok(test_open(&second));
    assert_eq!(before["opened"], json!(true), "before open: {before}");

    reader.ok(open_parquet(&path));
    let after = reader.ok(test_open(&second));
    assert_eq!(after["opened"], json!(false), "after open: {after}");
    assert!(after["error"].is_string(), "{after}");

    let echo = reader.ok(test_echo());
    let text = echo["limits"].as_str().expect("limits is text");
    let size = limit_values(text, FSIZE).unwrap_or_else(|| panic!("no file size in {text}"));
    assert!(!size.is_empty(), "{text}");
    assert!(size.iter().all(|v| *v == 0), "file size {size:?} in {text}");
    let files = limit_values(text, NOFILE).unwrap_or_else(|| panic!("no open files in {text}"));
    let held = descriptors(reader.pid());
    assert!(!files.is_empty(), "{text}");
    assert!(
        files.iter().all(|v| *v <= held + 1),
        "open files {files:?} with {held} descriptors in {text}"
    );
    #[cfg(target_os = "linux")]
    {
        let procs = limit_values(text, &["Max processes"]).expect("Max processes");
        assert!(!procs.is_empty() && procs.iter().all(|v| *v == 0), "{text}");
        let privs = text
            .lines()
            .find_map(|line| line.trim().strip_prefix("NoNewPrivs:"))
            .unwrap_or_else(|| panic!("no NoNewPrivs in {text}"));
        assert_eq!(privs.trim(), "1", "{text}");
    }

    let mut local = Local::parquet(&path);
    same_answers(&mut reader, &mut local, &[0, 20], 0, (1, "row 1"));
    assert_eq!(reader.ok(close()), json!({}));
    exited_with(reader.exit_within(WAIT), 0);
}

#[test]
fn the_seal_fills_holes() {
    use std::os::fd::AsRawFd;
    use std::os::unix::net::UnixDatagram;

    let low = File::open(epsilon("zstd")).unwrap();
    let high = File::open(epsilon("gzip")).unwrap();
    assert!(low.as_raw_fd() < high.as_raw_fd());
    drop(low);

    peroun_reader::memory::seal().expect("the seal applies");
    assert!(
        File::open(epsilon("snappy")).is_err(),
        "a file opened after the seal"
    );
    assert!(
        UnixDatagram::unbound().is_err(),
        "a socket opened after the seal"
    );
    assert!(high.metadata().is_ok(), "an open file stays open");
}

#[test]
fn sealed_parquet_reads_every_column() {
    let path = wide();
    let mut reader = Reader::start(None);
    let mut local = Local::parquet(&path);
    let info = reader.ok(open_parquet(&path));
    assert_eq!(info, local.info(), "the open answers the table's info");
    assert_eq!(info["columns"].as_array().map(Vec::len), Some(40), "{info}");
    assert_eq!(info["rows"], json!(1600), "{info}");

    let last = reader.ok(rows(1200, 400));
    assert_eq!(
        last["rows"][0][0],
        json!("1201"),
        "the last row group's first id"
    );
    assert_eq!(last["rows"][0].as_array().map(Vec::len), Some(40));
    same_answers(&mut reader, &mut local, &[0, 1200], 39, (2, "alpha"));
}
