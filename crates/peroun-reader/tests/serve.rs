mod reader_common;

use peroun_tables::{PAGE_MAX, Table};
use reader_common::*;
use serde_json::{Value, json};

fn names(info: &Value) -> Vec<String> {
    info["columns"]
        .as_array()
        .expect("columns")
        .iter()
        .map(|c| c["name"].as_str().unwrap().to_string())
        .collect()
}

fn numbers(page: &Value) -> Vec<u64> {
    page["numbers"]
        .as_array()
        .expect("numbers")
        .iter()
        .map(|n| n.as_u64().unwrap())
        .collect()
}

fn page_rows(page: &Value) -> &Vec<Value> {
    page["rows"].as_array().expect("rows")
}

#[test]
fn serve_answers_each_request_in_order() {
    let path = epsilon("zstd");
    let mut reader = Reader::start(None);
    let opened = reader.ok(open_parquet(&path));
    assert_eq!(opened["isolated"], json!(true), "{opened}");

    let info = reader.ok(info());
    assert_eq!(info["isolated"], json!(true), "{info}");
    assert_eq!(info["format"], json!("parquet"), "{info}");
    assert_eq!(info["rows"], json!(30), "{info}");
    assert_eq!(names(&info), ["id", "name", "score", "day", "tags"]);

    let first = reader.ok(rows(0, 10_000));
    let count = page_rows(&first).len();
    assert!(count > 0 && count <= PAGE_MAX, "{count} rows");
    assert_eq!(numbers(&first), (0..count as u64).collect::<Vec<_>>());
    assert_eq!(page_rows(&first)[1][0], json!("1"));
    assert_eq!(page_rows(&first)[1][1], json!("row 1"));
    assert_eq!(page_rows(&first)[0][3], json!("2026-01-01"));

    let sorted = reader.ok(sort(Some(0), true));
    assert_eq!(sorted["rows"], json!(30), "{sorted}");
    assert!(
        !sorted["sort"].is_null(),
        "the sort is in the info: {sorted}"
    );
    let page = reader.ok(rows(0, 10_000));
    let count = page_rows(&page).len();
    assert!(count > 0 && count <= PAGE_MAX, "{count} rows");
    let want: Vec<u64> = (0..30u64).rev().take(count).collect();
    assert_eq!(numbers(&page), want, "the file's rows after the sort");
    for (row, number) in page_rows(&page).iter().zip(&want) {
        assert_eq!(row[0], json!(number.to_string()), "id is the file row");
    }

    let found = reader.ok(find("row 17"));
    let mut local = Local::parquet(&path);
    local.sort(Some(0), true).unwrap();
    assert_eq!(Ok(found.clone()), local.find("row 17"));
    assert_eq!(found["column"], json!(1), "{found}");

    assert_eq!(reader.ok(close()), json!({}));
    exited_with(reader.exit_within(WAIT), 0);

    let mut reader = Reader::start(None);
    reader.ok(open_parquet(&wide()));
    let page = reader.ok(rows(0, 10_000));
    let count = page_rows(&page).len();
    assert!(count > 0 && count <= PAGE_MAX, "{count} rows of 1,600");
    assert_eq!(numbers(&page).len(), count);
}

#[test]
fn bad_lines_end_the_reader() {
    let mut reader = Reader::start(None);
    assert_eq!(reader.err(info()), UNREADABLE, "a request before open");
    reader.send_line(b"this line is not JSON").unwrap();
    assert_eq!(reader.answer(), None, "a bad line is not answered");
    exited_with(reader.exit_within(WAIT), BAD_LINE_EXIT);
}

/// `{"id":N,"op":"info"` padded with spaces to `len` bytes before its closing brace.
fn info_line(id: u64, len: usize) -> Vec<u8> {
    let head = format!(r#"{{"id":{id},"op":"info""#);
    let mut line = head.into_bytes();
    line.resize(len - 1, b' ');
    line.push(b'}');
    assert_eq!(line.len(), len);
    line
}

#[test]
fn long_lines_end_the_reader() {
    let mut reader = Reader::start(Some(r#"{"line":1024}"#));
    reader.send_line(&info_line(1, 1023)).unwrap();
    let answer = reader.answer().expect("a line within 1 KiB is read");
    assert_eq!(answer["id"], json!(1), "{answer}");
    assert_eq!(answer["err"], json!(UNREADABLE), "{answer}");

    reader.send_line(&info_line(2, 1025)).unwrap();
    assert_eq!(reader.answer(), None, "a line past 1 KiB is not answered");
    exited_with(reader.exit_within(WAIT), BAD_LINE_EXIT);
}

#[test]
fn stdin_closed_ends_the_reader() {
    let mut reader = Reader::start(None);
    reader.close_stdin();
    exited_with(reader.exit_within(WAIT), 0);

    let mut reader = Reader::start(None);
    reader.ok(open_parquet(&epsilon("snappy")));
    reader.close_stdin();
    assert_eq!(reader.answer(), None);
    exited_with(reader.exit_within(WAIT), 0);
}

#[test]
fn close_ends_the_reader() {
    let mut reader = Reader::start(None);
    reader.ok(open_parquet(&epsilon("snappy")));
    assert_eq!(reader.ok(close()), json!({}));
    assert_eq!(reader.answer(), None, "nothing after close");
    exited_with(reader.exit_within(WAIT), 0);
}

fn test_only_requests(path: &std::path::Path) -> Vec<Value> {
    vec![
        test_allocate(MIB),
        json!({ "op": "testCrash" }),
        json!({ "op": "testHang" }),
        json!({ "op": "testSlowRows", "seconds": 1 }),
        test_echo(),
        test_open(path),
    ]
}

#[test]
fn test_requests_need_the_test_flag() {
    let other = epsilon("gzip");
    for limits in [
        None,
        Some(r#"{"test":false}"#),
        Some(r#"{"heap":1048576000}"#),
    ] {
        let mut reader = Reader::start(limits);
        for op in test_only_requests(&other) {
            assert_eq!(reader.err(op.clone()), TEST_ONLY, "{op} with {limits:?}");
        }
        reader.ok(open_parquet(&epsilon("zstd")));
        for op in test_only_requests(&other) {
            assert_eq!(reader.err(op.clone()), TEST_ONLY, "{op} after open");
        }
        let page = reader.ok(rows(0, 5));
        assert!(!page_rows(&page).is_empty(), "the reader goes on");
        assert_eq!(reader.ok(close()), json!({}));
        exited_with(reader.exit_within(WAIT), 0);
    }
}

#[test]
fn one_file_a_reader() {
    let mut reader = Reader::start(None);
    reader.ok(open_parquet(&epsilon("zstd")));
    let before = reader.ok(rows(0, 10));
    assert_eq!(reader.err(open_parquet(&wide())), ONE_FILE);
    assert_eq!(reader.err(open_parquet(&epsilon("zstd"))), ONE_FILE);
    assert_eq!(
        reader.ok(rows(0, 10)),
        before,
        "the first table still answers"
    );
    let info = reader.ok(info());
    assert_eq!(info["rows"], json!(30), "{info}");
    assert_eq!(names(&info)[0], "id");
}

/// Every row of `path` through the reader, a page at a time.
fn reader_rows(path: &std::path::Path) -> Vec<Value> {
    let mut reader = Reader::start(None);
    let info = reader.ok(open_parquet(path));
    let total = info["rows"].as_u64().unwrap();
    let mut out = Vec::new();
    while (out.len() as u64) < total {
        let page = reader.ok(rows(out.len() as u64, 500));
        let got = page_rows(&page).clone();
        assert!(!got.is_empty(), "{} ended early", path.display());
        out.extend(got);
    }
    out
}

fn local_rows(path: &std::path::Path) -> Vec<Value> {
    let mut table = Table::open(path).expect("Plan 4's reader opens it");
    let total = table.info().rows;
    let mut out = Vec::new();
    while (out.len() as u64) < total {
        let page = table.rows(out.len() as u64, 500).unwrap();
        assert!(!page.is_empty());
        out.extend(
            page.into_iter()
                .map(|row| serde_json::to_value(row).unwrap()),
        );
    }
    out
}

#[test]
fn parquet_opens_in_the_reader() {
    let mut first: Option<Vec<Value>> = None;
    for codec in ["snappy", "zstd", "gzip", "lz4"] {
        let path = epsilon(codec);
        let read = reader_rows(&path);
        assert_eq!(read.len(), 30, "{codec}");
        assert_eq!(read, local_rows(&path), "{codec} reads as Plan 4 reads it");
        assert_eq!(read[1][0], json!("1"));
        assert_eq!(read[1][1], json!("row 1"));
        assert_eq!(read[6][1], Value::Null, "a null name");
        assert_eq!(read[1][2], json!("1.5"));
        let tags = read[2][4].as_str().expect("a list of tags as JSON");
        assert!(tags.contains("tag0") && tags.contains("tag1"), "{tags}");
        match &first {
            None => first = Some(read),
            Some(rows) => assert_eq!(&read, rows, "{codec} reads like snappy"),
        }
    }
}

#[test]
fn brotli_is_not_supported() {
    let mut reader = Reader::start(None);
    assert_eq!(
        reader.err(open_parquet(&epsilon("brotli"))),
        "This compression is not supported here"
    );
}
