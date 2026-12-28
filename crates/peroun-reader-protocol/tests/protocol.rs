use std::path::PathBuf;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use peroun_reader_protocol::limits::{
    Limits, PREVIEW_MAX_BYTES, READER_AS_MAX, READER_HEAP_MAX, READER_LINE_MAX, READER_LONG,
    READER_ONE_FILE, READER_OPEN, READER_PAGE, READER_START, READER_WINDOWS_ENV, TEST_ONLY,
};
use peroun_reader_protocol::{
    Answer, CellRef, LineError, Op, ReaderEcho, Request, read_answer, read_request, write_answer,
    write_request,
};
use peroun_tables::{ColumnCondition, FilterOp, IsolatedFormat, Table, TableFilter, TablePage};
use serde_json::{Value, json};

type Fields = (
    usize,
    u64,
    Duration,
    Duration,
    Duration,
    Duration,
    usize,
    usize,
    bool,
);

fn fields(l: &Limits) -> Fields {
    (
        l.heap,
        l.address_space,
        l.start,
        l.open,
        l.page,
        l.long,
        l.line,
        l.preview_bytes,
        l.test,
    )
}

fn request_line(request: &Request) -> Vec<u8> {
    let mut out = Vec::new();
    write_request(&mut out, request).unwrap();
    out
}

fn answer_line(answer: &Answer) -> Vec<u8> {
    let mut out = Vec::new();
    write_answer(&mut out, answer).unwrap();
    out
}

fn one_json_line(bytes: &[u8]) -> Value {
    let text = std::str::from_utf8(bytes).unwrap();
    assert!(text.ends_with('\n'), "{text:?}");
    assert_eq!(text.matches('\n').count(), 1, "one line: {text:?}");
    serde_json::from_str(text.trim_end()).unwrap()
}

fn read_back(bytes: &[u8]) -> Request {
    let mut input: &[u8] = bytes;
    match read_request(&mut input, READER_LINE_MAX) {
        Ok(Some(request)) => request,
        Ok(None) => panic!("no request read"),
        Err(_) => panic!("the request did not read"),
    }
}

fn csv_info() -> Value {
    let dir = std::env::temp_dir().join(format!("peroun-protocol-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("fake-rows.csv");
    std::fs::write(&path, "name,amount\nfig,3\npear,1\n").unwrap();
    let table = Table::open(&path).unwrap();
    table.wait_counted();
    let info = serde_json::to_value(table.info()).unwrap();
    drop(table);
    let _ = std::fs::remove_dir_all(&dir);
    info
}

fn ops() -> Vec<(Op, Value)> {
    let path = PathBuf::from("/fake/root/alpha.parquet");
    let root = PathBuf::from("/fake/root");
    let filter = TableFilter {
        any: Some("fake".into()),
        columns: vec![ColumnCondition {
            column: 2,
            op: FilterOp::Between,
            value: Some("1".into()),
            value2: Some("9".into()),
        }],
    };
    vec![
        (
            Op::Open {
                path: path.clone(),
                root: root.clone(),
                format: IsolatedFormat::Parquet,
            },
            json!({ "op": "open", "path": "/fake/root/alpha.parquet", "root": "/fake/root",
                "format": "parquet" }),
        ),
        (
            Op::Open {
                path: path.clone(),
                root: root.clone(),
                format: IsolatedFormat::Xlsb,
            },
            json!({ "op": "open", "path": "/fake/root/alpha.parquet", "root": "/fake/root",
                "format": "xlsb" }),
        ),
        (Op::Info, json!({ "op": "info" })),
        (
            Op::SelectSheet { sheet: 2 },
            json!({ "op": "selectSheet", "sheet": 2 }),
        ),
        (
            Op::SetHeader { header: false },
            json!({ "op": "setHeader", "header": false }),
        ),
        (
            Op::Rows {
                offset: 4_000_000_000,
                limit: 200,
            },
            json!({ "op": "rows", "offset": 4_000_000_000_u64, "limit": 200 }),
        ),
        (
            Op::Sort {
                column: Some(3),
                descending: true,
            },
            json!({ "op": "sort", "column": 3, "descending": true }),
        ),
        (
            Op::Sort {
                column: None,
                descending: false,
            },
            json!({ "op": "sort", "column": null, "descending": false }),
        ),
        (
            Op::Find {
                query: "lantern".into(),
                from: None,
                backwards: false,
            },
            json!({ "op": "find", "query": "lantern", "from": null, "backwards": false }),
        ),
        (
            Op::Find {
                query: "lantern".into(),
                from: Some(CellRef { row: 7, column: 1 }),
                backwards: true,
            },
            json!({ "op": "find", "query": "lantern", "from": { "row": 7, "column": 1 },
                "backwards": true }),
        ),
        (
            Op::Filter { filter: None },
            json!({ "op": "filter", "filter": null }),
        ),
        (
            Op::Filter {
                filter: Some(filter),
            },
            json!({ "op": "filter", "filter": { "any": "fake", "columns": [
                { "column": 2, "op": "between", "value": "1", "value2": "9" }] } }),
        ),
        (
            Op::Thumbnail {
                path: path.clone(),
                root: root.clone(),
                side: 1024,
            },
            json!({ "op": "thumbnail", "path": "/fake/root/alpha.parquet", "root": "/fake/root",
                "side": 1024 }),
        ),
        (Op::Close, json!({ "op": "close" })),
        (
            Op::TestAllocate { bytes: 1 << 33 },
            json!({ "op": "testAllocate", "bytes": 1_u64 << 33 }),
        ),
        (Op::TestCrash, json!({ "op": "testCrash" })),
        (Op::TestHang, json!({ "op": "testHang" })),
        (
            Op::TestSlowRows { seconds: 3 },
            json!({ "op": "testSlowRows", "seconds": 3 }),
        ),
        (Op::TestEcho, json!({ "op": "testEcho" })),
        (
            Op::TestOpen {
                path: PathBuf::from("/fake/other.txt"),
            },
            json!({ "op": "testOpen", "path": "/fake/other.txt" }),
        ),
    ]
}

fn answers() -> Vec<(Answer, Value)> {
    let info = csv_info();
    let page = TablePage {
        rows: vec![
            vec![Some("fig".into()), None],
            vec![Some("pear".into()), Some("1".into())],
        ],
        numbers: vec![0, 41],
    };
    let echo = ReaderEcho {
        env: vec![("FAKE_READER_VAR".into(), "fake-value".into())],
        args: vec!["--serve".into()],
        cwd: PathBuf::from("/fake/cwd"),
        limits: "fake limits".into(),
    };
    let png = STANDARD.encode(b"\x89PNG fake");
    let values = vec![
        info,
        serde_json::to_value(&page).unwrap(),
        serde_json::to_value(Some(CellRef { row: 9, column: 2 })).unwrap(),
        serde_json::to_value(None::<CellRef>).unwrap(),
        json!({ "png": png }),
        json!({}),
        serde_json::to_value(&echo).unwrap(),
        json!({ "opened": false, "error": "fake error" }),
    ];
    let mut out: Vec<(Answer, Value)> = values
        .into_iter()
        .enumerate()
        .map(|(i, ok)| {
            let id = i as u64 + 1;
            (
                Answer::Ok { id, ok: ok.clone() },
                json!({ "id": id, "ok": ok }),
            )
        })
        .collect();
    out.push((
        Answer::Err {
            id: 99,
            err: "This file is too large to show here".into(),
        },
        json!({ "id": 99, "err": "This file is too large to show here" }),
    ));
    out
}

#[test]
fn reader_protocol_round_trips() {
    for (i, (op, mut want)) in ops().into_iter().enumerate() {
        let id = i as u64 + 10;
        want["id"] = json!(id);
        let line = request_line(&Request { id, op });
        assert_eq!(one_json_line(&line), want);
        let back = read_back(&line);
        assert_eq!(back.id, id);
        assert_eq!(
            one_json_line(&request_line(&back)),
            want,
            "read back the same"
        );
    }

    for (answer, want) in answers() {
        let line = answer_line(&answer);
        assert_eq!(one_json_line(&line), want);
        let mut input: &[u8] = &line;
        let back = match read_answer(&mut input, READER_LINE_MAX) {
            Ok(Some(back)) => back,
            _ => panic!("the answer did not read: {want}"),
        };
        assert_eq!(
            one_json_line(&answer_line(&back)),
            want,
            "read back the same"
        );
    }

    let info = csv_info();
    for key in [
        "format",
        "sheets",
        "columns",
        "rows",
        "header",
        "isolated",
        "filtered",
        "filtering",
    ] {
        assert!(info.get(key).is_some(), "Info has {key}: {info}");
    }
    let echo = serde_json::to_value(ReaderEcho {
        env: vec![("FAKE_A".into(), "fake-1".into())],
        args: vec![],
        cwd: PathBuf::from("/fake/cwd"),
        limits: "fake".into(),
    })
    .unwrap();
    assert_eq!(
        echo,
        json!({ "env": [["FAKE_A", "fake-1"]], "args": [], "cwd": "/fake/cwd", "limits": "fake" })
    );

    let two = [
        request_line(&Request {
            id: 1,
            op: Op::Info,
        }),
        request_line(&Request {
            id: 2,
            op: Op::Close,
        }),
    ]
    .concat();
    let mut input: &[u8] = &two;
    let ids: Vec<u64> = std::iter::from_fn(|| match read_request(&mut input, READER_LINE_MAX) {
        Ok(Some(r)) => Some(r.id),
        Ok(None) => None,
        Err(_) => panic!("a request did not read"),
    })
    .collect();
    assert_eq!(ids, [1, 2], "one request a line, then the end");

    lines_are_bounded();
    limits_take_smaller_values_only();
}

// A line's length counts its bytes before the newline.
fn padded(len: usize) -> Vec<u8> {
    let head = br#"{"id":5,"op":"info"}"#;
    assert!(len >= head.len());
    let mut line = head.to_vec();
    line.resize(len, b' ');
    line.push(b'\n');
    line
}

fn lines_are_bounded() {
    let max = 64;
    let mut at: &[u8] = &padded(max);
    match read_request(&mut at, max) {
        Ok(Some(r)) => assert_eq!(r.id, 5),
        _ => panic!("a line of max bytes reads"),
    }
    let mut over: &[u8] = &padded(max + 1);
    assert!(matches!(
        read_request(&mut over, max),
        Err(LineError::TooLong)
    ));

    let answer = br#"{"id":5,"err":"fake"}"#;
    let mut line = answer.to_vec();
    line.resize(max, b' ');
    line.push(b'\n');
    let mut at: &[u8] = &line;
    assert!(matches!(read_answer(&mut at, max), Ok(Some(_))));
    line.pop();
    line.push(b' ');
    line.push(b'\n');
    let mut over: &[u8] = &line;
    assert!(matches!(
        read_answer(&mut over, max),
        Err(LineError::TooLong)
    ));

    let mut junk: &[u8] = b"not json at all\n";
    assert!(matches!(
        read_request(&mut junk, max),
        Err(LineError::NotJson)
    ));
    let mut junk: &[u8] = b"{\"id\":1,\"op\":\"fakeUnknownOp\"}\n";
    assert!(matches!(
        read_request(&mut junk, max),
        Err(LineError::NotJson)
    ));
    let mut junk: &[u8] = b"[1, 2]\n";
    assert!(matches!(
        read_answer(&mut junk, max),
        Err(LineError::NotJson)
    ));
    let mut empty: &[u8] = b"";
    assert!(matches!(read_request(&mut empty, max), Ok(None)));
    let mut empty: &[u8] = b"";
    assert!(matches!(read_answer(&mut empty, max), Ok(None)));
}

fn limits_take_smaller_values_only() {
    let default = fields(&Limits::default());
    assert_eq!(
        default,
        (
            READER_HEAP_MAX,
            READER_AS_MAX,
            READER_START,
            READER_OPEN,
            READER_PAGE,
            READER_LONG,
            READER_LINE_MAX,
            PREVIEW_MAX_BYTES,
            false,
        )
    );
    assert_eq!(fields(&Limits::from_env(None)), default);

    let smaller = json!({
        "heap": 1024, "addressSpace": 4096, "start": 2, "open": 3, "page": 2, "long": 5,
        "line": 100, "previewBytes": 10, "test": true
    })
    .to_string();
    assert_eq!(
        fields(&Limits::from_env(Some(&smaller))),
        (
            1024,
            4096,
            Duration::from_secs(2),
            Duration::from_secs(3),
            Duration::from_secs(2),
            Duration::from_secs(5),
            100,
            10,
            true,
        )
    );

    let zero = json!({ "heap": 0, "page": 0 }).to_string();
    let got = Limits::from_env(Some(&zero));
    assert_eq!(
        (got.heap, got.page),
        (0, Duration::ZERO),
        "zero counts as smaller"
    );
    assert_eq!(got.open, READER_OPEN);

    let at = json!({ "heap": READER_HEAP_MAX, "line": READER_LINE_MAX }).to_string();
    assert_eq!(fields(&Limits::from_env(Some(&at))), default);
    let larger = json!({
        "heap": READER_HEAP_MAX as u64 + 1, "addressSpace": READER_AS_MAX + 1,
        "start": READER_START.as_secs() + 1, "open": READER_OPEN.as_secs() + 1,
        "page": READER_PAGE.as_secs() + 1, "long": READER_LONG.as_secs() + 1,
        "line": READER_LINE_MAX as u64 + 1, "previewBytes": PREVIEW_MAX_BYTES as u64 + 1
    })
    .to_string();
    assert_eq!(
        fields(&Limits::from_env(Some(&larger))),
        default,
        "larger values are ignored"
    );

    let odd = json!({
        "heap": "1024", "addressSpace": -1, "start": 1.5, "open": null, "page": true,
        "line": [1], "fakeUnknown": 1, "test": "yes"
    })
    .to_string();
    assert_eq!(fields(&Limits::from_env(Some(&odd))), default);
    let mixed = json!({ "heap": 2048, "fakeUnknown": 1, "page": "2" }).to_string();
    let got = Limits::from_env(Some(&mixed));
    assert_eq!((got.heap, got.page), (2048, READER_PAGE));
    for text in ["", "not json", "[1, 2]", "7", "{\"heap\":"] {
        assert_eq!(fields(&Limits::from_env(Some(text))), default, "{text:?}");
    }

    assert_eq!(READER_ONE_FILE, "This reader serves one file");
    assert_eq!(TEST_ONLY, "Not available");
    if cfg!(windows) {
        assert_eq!(READER_WINDOWS_ENV, ["SystemRoot"]);
    } else {
        assert!(READER_WINDOWS_ENV.is_empty(), "{READER_WINDOWS_ENV:?}");
    }
}
