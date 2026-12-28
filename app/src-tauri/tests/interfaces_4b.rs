use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use peroun_docs::limits::{
    MAX_GROUP_DEPTH, MAX_LAYOUT_TEXT, MAX_MEDIA_BYTES, MAX_RUNS, MAX_SHAPES_DECK, MAX_SHAPES_SLIDE,
    MAX_SPANS, MAX_WIDGET_DEPTH, MAX_WIDGET_STATE, MAX_WIDGET_TEXT, MAX_WIDGETS,
};
use peroun_docs::{MAX_NOTEBOOK_IMAGES, MAX_SLIDES};
use peroun_edit::text::hash_hex;
use peroun_lib::ResolvedPaths;
use peroun_lib::editor::save::editor_open_with;
use peroun_lib::viewer::access::ViewerState;
use peroun_lib::viewer::isolated::{ReaderPool, ReaderSpec};
use peroun_lib::viewer::limits::*;
use peroun_lib::viewer::read::read_text;
use peroun_lib::viewer::tables::{MAX_OPEN_TABLES, TableFormat, TableSource, TableState};
use peroun_lib::viewer::{ViewKind, prefs, reader_program};
use peroun_lib::{DROP_TTL, git_file_diff_with};
use peroun_reader_protocol::limits::{
    PREVIEW_MAX_BYTES, PREVIEW_SIDE, PREVIEW_TIMEOUT, READER_AS_MAX, READER_HEAP_MAX, READER_IDLE,
    READER_JOB_MAX, READER_LINE_MAX, READER_LONG, READER_OOM_EXIT, READER_OPEN, READER_PAGE,
    READER_START, READER_STDERR_KEPT, READER_SWEEP, READERS_MAX,
};
use peroun_tables::{
    BIFF_MAX_RECORDS, CFB_MAX_SECTORS, CFB_MAX_STREAM, FILTER_MAX_ROWS, FILTER_REFUSED,
    FILTER_TOO_MANY, FILTER_VALUE_MAX, FILTERS_MAX, IsolatedFormat, ODS_MAX_COL_REPEAT,
    ODS_MAX_ROW_REPEAT, SORT_MAX_ROWS, Table,
};
use serde_json::{Value, json};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read_repo(rel: &str) -> String {
    fs::read_to_string(repo_root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn base() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let real = fs::canonicalize(tmp.path()).unwrap();
    (tmp, real)
}

fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

fn json_of<T: serde::Serialize>(value: T) -> Value {
    serde_json::to_value(value).unwrap()
}

fn keys(value: &Value) -> BTreeSet<String> {
    value
        .as_object()
        .unwrap_or_else(|| panic!("not an object: {value}"))
        .keys()
        .cloned()
        .collect()
}

fn as_usize<T: TryInto<usize>>(value: T) -> usize
where
    T::Error: std::fmt::Debug,
{
    value.try_into().unwrap()
}

fn closed<T>(answer: Result<T, String>) -> bool {
    matches!(answer, Err(e) if e == "This table is closed")
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Want {
    Count(u128),
    Secs(u64),
}

#[derive(Debug)]
enum Got {
    Count(u128),
    Time(Duration),
}

trait Amount {
    fn got(&self) -> Got;
}

macro_rules! counts {
    ($($t:ty),*) => { $(impl Amount for $t {
        fn got(&self) -> Got { Got::Count(*self as u128) }
    })* };
}
counts!(u8, u16, u32, u64, usize, i32, i64);

impl Amount for Duration {
    fn got(&self) -> Got {
        Got::Time(*self)
    }
}

fn matches_want(got: &Got, want: Want) -> bool {
    match (got, want) {
        (Got::Count(n), Want::Count(w)) => *n == w,
        (Got::Time(d), Want::Secs(s)) => *d == Duration::from_secs(s),
        (Got::Count(n), Want::Secs(s)) => *n == u128::from(s),
        (Got::Time(_), Want::Count(_)) => false,
    }
}

// The first number of a value cell's part, with its unit: "1,024 px", "2^20", "1.5 GiB", "60 s".
fn parse_part(part: &str) -> Want {
    let start = part
        .find(|c: char| c.is_ascii_digit())
        .unwrap_or_else(|| panic!("{part}"));
    let rest = &part[start..];
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || c == ',' || c == '.'))
        .unwrap_or(rest.len());
    let raw = rest[..end].trim_end_matches([',', '.']);
    let mut tail = &rest[raw.len()..];
    let mut value: f64 = raw
        .replace(',', "")
        .parse()
        .unwrap_or_else(|_| panic!("{part}"));
    if let Some(power) = tail.strip_prefix('^') {
        let n = power
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(power.len());
        value = value.powi(power[..n].parse().unwrap());
        tail = &power[n..];
    }
    let unit = tail
        .trim_start()
        .split(|c: char| !c.is_ascii_alphabetic())
        .next()
        .unwrap_or("");
    let scale = match unit {
        "KiB" => 1024.0,
        "MiB" => 1024.0 * 1024.0,
        "GiB" => 1024.0 * 1024.0 * 1024.0,
        "s" => return Want::Secs(value as u64),
        _ => 1.0,
    };
    Want::Count((value * scale) as u128)
}

fn code_spans_named(cell: &str) -> Vec<String> {
    let pieces: Vec<&str> = cell.split('`').collect();
    (1..pieces.len())
        .step_by(2)
        .filter(|&i| !pieces[i - 1].trim_end().ends_with('='))
        .map(|i| pieces[i].to_string())
        .collect()
}

// Each row of the spec's Limits table: its constants with their values and its file.
fn limit_rows() -> Vec<(Vec<(String, Want)>, String)> {
    let spec = read_repo("docs/specs/2026-12-31-viewers-follow-up.md");
    let start = spec
        .find("\n### Limits\n")
        .expect("the spec has a Limits section");
    let section = &spec[start + 1..];
    let section = &section[..section.find("\n## ").unwrap_or(section.len())];
    let mut out = Vec::new();
    for line in section.lines().filter(|l| l.starts_with("| ")) {
        let cells: Vec<&str> = line
            .trim()
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        if cells[0] == "Limit" || cells[0].starts_with("---") {
            continue;
        }
        let names = code_spans_named(cells[2]);
        let parts: Vec<&str> = cells[1].split(", ").collect();
        assert_eq!(names.len(), parts.len(), "one value a constant: {line}");
        let file = cells[3].trim_matches('`').to_string();
        let pairs = names
            .into_iter()
            .zip(parts.into_iter().map(parse_part))
            .collect();
        out.push((pairs, file));
    }
    assert!(out.len() > 40, "{} rows", out.len());
    out
}

macro_rules! put {
    ($map:ident; $($c:ident),* $(,)?) => { $( $map.insert(stringify!($c), Amount::got(&$c)); )* };
}

const FIXED_LINES: [(&str, &str); 22] = [
    (
        READER_FAILED,
        "This file is too large or too damaged to read here",
    ),
    (READER_EVICTED, "Closed to make room; Reload"),
    (
        READER_MISSING,
        "This file needs Peroun's reader, which is missing; reinstall Peroun",
    ),
    (QUERY_NO_TOOL, "No query tool found"),
    (
        QUERY_TOO_OLD,
        "This query tool is too old for safe use here",
    ),
    (
        QUERY_NO_READER,
        "Your query tool has no reader for this format here",
    ),
    (
        QUERY_BAD_PATH,
        "This file's path cannot be passed to the query tool",
    ),
    (QUERY_DOT_LINE, "Lines starting with a dot are not run here"),
    (
        QUERY_TOO_MUCH,
        "The query tool's answer is too long; add a LIMIT",
    ),
    (
        QUERY_NOT_LOCKED,
        "Your query tool did not confirm its locked settings; nothing was shown",
    ),
    (
        QUERY_TIMED_OUT,
        "The query took longer than 60 s and was stopped",
    ),
    (
        QUERY_BUSY_TABLE,
        "A query is already running for this table",
    ),
    (QUERY_BUSY, "Two queries are running; wait for one"),
    (REVERT_NEW_FILE, "A new file cannot be rejected here"),
    (
        REVERT_OUTSIDE,
        "This file is not in a repository Peroun knows",
    ),
    (DROP_AGAIN, "Drop the file again"),
    (PREVIEW_NONE, "The system has no preview for this file"),
    (PREVIEW_FAILED, "The previewer could not open this file"),
    (CMAP_UNKNOWN, "Unknown character map"),
    (CMAP_UNREADABLE, "The character map could not be read"),
    (FILTER_REFUSED, "This filter cannot be used"),
    (FILTER_TOO_MANY, "Too many rows to filter"),
];

#[test]
fn viewer_follow_up_limits_match_the_spec() {
    let mut got: BTreeMap<&str, Got> = BTreeMap::new();
    put!(got; FILTERS_MAX, FILTER_VALUE_MAX, FILTER_MAX_ROWS, CFB_MAX_SECTORS, CFB_MAX_STREAM,
        BIFF_MAX_RECORDS, ODS_MAX_ROW_REPEAT, ODS_MAX_COL_REPEAT);
    put!(got; QUERY_MAX_BYTES, QUERY_MAX_ROWS, QUERY_MAX_STDOUT, QUERY_MAX_STDERR, QUERY_TIMEOUT,
        QUERIES_MAX, QUERY_ERROR_SHOWN, VIEWER_PREFS_MAX, MAX_OPEN_TABLES, DROP_TTL);
    put!(got; READER_HEAP_MAX, READER_AS_MAX, READER_JOB_MAX, READERS_MAX, READER_IDLE,
        READER_SWEEP, READER_START, READER_OPEN, READER_PAGE, READER_LONG, READER_LINE_MAX,
        READER_OOM_EXIT, READER_STDERR_KEPT, PREVIEW_SIDE, PREVIEW_MAX_BYTES, PREVIEW_TIMEOUT);
    put!(got; MAX_SLIDES, MAX_SHAPES_SLIDE, MAX_SHAPES_DECK, MAX_GROUP_DEPTH, MAX_RUNS,
        MAX_LAYOUT_TEXT, MAX_MEDIA_BYTES, MAX_WIDGETS, MAX_WIDGET_DEPTH, MAX_WIDGET_STATE,
        MAX_WIDGET_TEXT, MAX_NOTEBOOK_IMAGES, MAX_SPANS);

    let mut named = BTreeSet::new();
    for (pairs, file) in limit_rows() {
        if !file.ends_with(".rs") {
            continue;
        }
        for (name, want) in pairs {
            let value = got
                .get(name.as_str())
                .unwrap_or_else(|| panic!("{name} ({file}) has no check here"));
            assert!(
                matches_want(value, want),
                "{name} in {file}: {value:?}, the spec says {want:?}"
            );
            named.insert(name);
        }
    }
    let mapped: BTreeSet<String> = got.keys().map(|k| k.to_string()).collect();
    assert_eq!(named, mapped, "every Rust row is checked, and only those");

    assert_eq!(FILTER_MAX_ROWS, SORT_MAX_ROWS);
    assert_eq!(READER_JOB_MAX as u128, 3 * (1u128 << 29), "1.5 GiB");
    assert_eq!(DROP_OPEN_MAX, 10, "mirrors the UI's");
    assert_eq!(QUERY_SENTINEL, "peroun-locked");
    let floor: String = format!("{QUERY_TOOL_FLOOR:?}")
        .chars()
        .filter(char::is_ascii_digit)
        .collect();
    assert_eq!(floor, "120", "the floor is 1.2.0: {QUERY_TOOL_FLOOR:?}");
    assert_eq!(peroun_lib::viewer::NOT_AVAILABLE, "Not available yet");
    for (line, want) in FIXED_LINES {
        assert_eq!(line, want);
    }
}

fn git(repo: &Path, args: &[&str]) {
    let program = peroun_git::git_program(&peroun_paths::Env::current().path).expect("git");
    let status = Command::new(program)
        .arg("-C")
        .arg(repo)
        .args([
            "-c",
            "user.name=Fake Person",
            "-c",
            "user.email=fake@example.invalid",
        ])
        .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
        .args(args)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

fn plain(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy().into_owned();
    text.strip_prefix(r"\\?\").map_or(path, PathBuf::from)
}

#[test]
fn follow_up_types_serialise_in_camel_case() {
    use peroun_git::hunks::{Change, ChangeRef};
    use peroun_tables::{ColumnCondition, FilterOp, Format, Info, TableFilter, TablePage};

    for (format, name) in [
        (IsolatedFormat::Parquet, "parquet"),
        (IsolatedFormat::Xls, "xls"),
        (IsolatedFormat::Xlsb, "xlsb"),
        (IsolatedFormat::Ods, "ods"),
    ] {
        assert_eq!(json_of(format), json!(name));
        let back: IsolatedFormat = serde_json::from_value(json!(name)).unwrap();
        assert_eq!(json_of(back), json!(name));
    }
    for (format, name) in [
        (Format::Xls, "xls"),
        (Format::Xlsb, "xlsb"),
        (Format::Ods, "ods"),
    ] {
        assert_eq!(json_of(format), json!(name));
    }
    assert_eq!(json_of(TableFormat::Xls), json!("xls"));
    let ops = [
        (FilterOp::Contains, "contains"),
        (FilterOp::NotContains, "notContains"),
        (FilterOp::Equals, "equals"),
        (FilterOp::NotEquals, "notEquals"),
        (FilterOp::StartsWith, "startsWith"),
        (FilterOp::Empty, "empty"),
        (FilterOp::NotEmpty, "notEmpty"),
        (FilterOp::Eq, "eq"),
        (FilterOp::Ne, "ne"),
        (FilterOp::Lt, "lt"),
        (FilterOp::Le, "le"),
        (FilterOp::Gt, "gt"),
        (FilterOp::Ge, "ge"),
        (FilterOp::Between, "between"),
    ];
    for (op, name) in ops {
        assert_eq!(json_of(op), json!(name));
    }
    let filter = TableFilter {
        any: None,
        columns: vec![ColumnCondition {
            column: 3,
            op: FilterOp::NotEmpty,
            value: None,
            value2: None,
        }],
    };
    let want = json!({ "any": null, "columns": [
        { "column": 3, "op": "notEmpty", "value": null, "value2": null }] });
    assert_eq!(json_of(&filter), want);
    let back: TableFilter = serde_json::from_value(want.clone()).unwrap();
    assert_eq!(json_of(back), want);
    let page = TablePage {
        rows: vec![vec![None, Some("fake".into())]],
        numbers: vec![12],
    };
    assert_eq!(
        json_of(&page),
        json!({ "rows": [[null, "fake"]], "numbers": [12] })
    );

    let change = Change {
        index: 1,
        old_start: 2,
        new_start: 3,
        removed: 1,
        added: 2,
        fingerprint: "ab".repeat(32),
    };
    assert_eq!(
        json_of(&change),
        json!({ "index": 1, "oldStart": 2, "newStart": 3, "removed": 1, "added": 2,
            "fingerprint": "ab".repeat(32) })
    );
    let wire = json!({ "oldStart": 4, "newStart": 5, "fingerprint": "cd".repeat(32) });
    let change_ref: ChangeRef = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(json_of(&change_ref), wire);

    let (_tmp, dir) = base();
    let csv = write(&dir, "fake-rows.csv", b"name,amount\nfig,3\npear,1\n");
    let table = Table::open(&csv).unwrap();
    table.wait_counted();
    let info = json_of(table.info());
    for key in [
        "format",
        "sheets",
        "sheet",
        "columns",
        "rows",
        "counting",
        "header",
        "delimiter",
    ] {
        assert!(info.get(key).is_some(), "Info has {key}: {info}");
    }
    assert_eq!(info["format"], "csv");
    assert_eq!(
        (&info["isolated"], &info["filtered"], &info["filtering"]),
        (&json!(false), &Value::Null, &json!(false)),
        "{info}"
    );
    let back: Info = serde_json::from_value(info.clone()).unwrap();
    assert_eq!(
        json_of(back),
        info,
        "Info reads back from the reader's JSON"
    );

    let tables = TableState::default();
    let host = json_of(tables.open_with(&csv).unwrap());
    assert_eq!(
        (&host["isolated"], &host["filtered"], &host["filtering"]),
        (&json!(false), &Value::Null, &json!(false)),
        "{host}"
    );
    let rows = json_of(
        tables
            .rows_with(host["tableId"].as_str().unwrap(), 0, 10)
            .unwrap(),
    );
    assert_eq!(
        keys(&rows),
        BTreeSet::from(["offset", "rows", "numbers"].map(String::from))
    );

    let path = repo_root().join("fixtures/viewers-4b/notebooks/phi-ansi.ipynb");
    let notebook = json_of(peroun_lib::viewer::docs::notebook_read_with(&path).unwrap());
    let outputs: Vec<&Value> = notebook["cells"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|c| c["outputs"].as_array().into_iter().flatten())
        .collect();
    let texts = outputs.iter().filter(|o| o["kind"] == "text").count();
    let errors = outputs.iter().filter(|o| o["kind"] == "error").count();
    assert!(texts > 0 && errors > 0, "{notebook}");
    for output in &outputs {
        match output["kind"].as_str() {
            Some("text") => assert!(output.get("spans").is_some(), "{output}"),
            Some("error") => assert!(output.get("tracebackSpans").is_some(), "{output}"),
            _ => {}
        }
    }

    let repo = plain(dir.join("fake-repo"));
    fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q"]);
    fs::write(repo.join("notes.txt"), "fake one\nfake two\nfake three\n").unwrap();
    git(&repo, &["add", "notes.txt"]);
    git(&repo, &["commit", "-q", "-m", "first"]);
    fs::write(repo.join("notes.txt"), "fake one\nfake TWO\nfake three\n").unwrap();
    let known = vec![repo.clone()];
    let program = peroun_git::git_program(&peroun_paths::Env::current().path).unwrap();
    let cwd = repo.to_string_lossy().into_owned();
    let diffs = [
        json_of(git_file_diff_with(&cwd, "notes.txt", &known, &program).unwrap()),
        json_of(
            peroun_lib::viewer::diff::git_file_diff_full_with(&cwd, "notes.txt", &known, &program)
                .unwrap(),
        ),
    ];
    for diff in diffs {
        let hunks = diff["hunks"].as_array().unwrap();
        assert!(!hunks.is_empty(), "{diff}");
        for hunk in hunks {
            assert!(
                hunk["changes"].is_array(),
                "every hunk carries its changes: {hunk}"
            );
        }
    }

    use peroun_lib::editor::EditBase;
    use peroun_lib::viewer::dropped::DroppedOpen;
    use peroun_lib::viewer::hunks::RevertOutcome;
    use peroun_lib::viewer::query::{QueryOutcome, QueryTool};

    let tool = QueryTool {
        found: true,
        path: None,
        version: Some("1.4.0".into()),
        usable: true,
        line: None,
        chosen: false,
        spreadsheet: true,
    };
    assert_eq!(
        json_of(&tool),
        json!({ "found": true, "path": null, "version": "1.4.0", "usable": true, "line": null,
            "chosen": false, "spreadsheet": true })
    );
    let result = json_of(QueryOutcome::Result {
        table: tables.open_with(&csv).unwrap(),
        cut: true,
    });
    assert_eq!(
        keys(&result),
        BTreeSet::from(["kind", "table", "cut"].map(String::from))
    );
    assert_eq!(
        (&result["kind"], &result["cut"]),
        (&json!("result"), &json!(true))
    );
    assert_eq!(
        json_of(QueryOutcome::Error {
            text: "fake error".into()
        }),
        json!({ "kind": "error", "text": "fake error" })
    );
    assert_eq!(json_of(QueryOutcome::Stopped), json!({ "kind": "stopped" }));
    assert_eq!(
        json_of(QueryOutcome::Refused {
            line: QUERY_BUSY.into()
        }),
        json!({ "kind": "refused", "line": QUERY_BUSY })
    );

    let base = EditBase {
        hash: "ef".repeat(32),
        bytes: 12,
        modified_ms: 1_700_000_000_000,
    };
    assert_eq!(
        json_of(RevertOutcome::Reverted {
            base,
            before: "fake before\n".into()
        }),
        json!({ "kind": "reverted", "base": { "hash": "ef".repeat(32), "bytes": 12,
            "modifiedMs": 1_700_000_000_000_u64 }, "before": "fake before\n" })
    );
    assert_eq!(json_of(RevertOutcome::Moved), json!({ "kind": "moved" }));
    assert_eq!(
        json_of(RevertOutcome::Changed),
        json!({ "kind": "changed" })
    );
    assert_eq!(
        json_of(RevertOutcome::Refused {
            line: REVERT_NEW_FILE.into()
        }),
        json!({ "kind": "refused", "line": REVERT_NEW_FILE })
    );

    let dropped = DroppedOpen {
        opened: vec![],
        folders: 1,
        refused: 2,
        more: 3,
    };
    assert_eq!(
        json_of(&dropped),
        json!({ "opened": [], "folders": 1, "refused": 2, "more": 3 })
    );

    #[cfg(windows)]
    {
        use peroun_winproc::JobLimits;
        assert_eq!(
            json_of(JobLimits::default()),
            json!({ "processMemory": null, "activeProcesses": null })
        );
        let limits = JobLimits {
            process_memory: Some(READER_JOB_MAX),
            active_processes: Some(1),
        };
        let text = serde_json::to_string(&limits).unwrap();
        let back: JobLimits = serde_json::from_str(&text).unwrap();
        assert_eq!(
            json_of(back),
            json!({ "processMemory": READER_JOB_MAX, "activeProcesses": 1 })
        );
    }
}

const READER_PROBE: &str = "PEROUN_FAKE_READER_PROBE";
const READER_NAME: &str = if cfg!(windows) {
    "peroun-reader.exe"
} else {
    "peroun-reader"
};

fn missing_pool(program: Option<PathBuf>) -> String {
    let pool = ReaderPool::new(
        ReaderSpec {
            program,
            limits_env: None,
        },
        Arc::new(Instant::now),
    );
    let (_tmp, dir) = base();
    let file = write(&dir, "fake.parquet", b"PAR1 fake bytes PAR1");
    match pool.open(&file, &dir, IsolatedFormat::Parquet) {
        Err(e) => e,
        Ok(_) => panic!("a pool with no reader opened a table"),
    }
}

// Each case runs in a copy of this test binary, so the variable and the folder are its own.
fn probe(case: &str, exe: &Path, reader: Option<&str>) {
    let name = "reader_program_is_found_next_to_the_app";
    let mut command = Command::new(exe);
    command.args([name, "--exact", "--nocapture", "--test-threads=1"]);
    command.env(READER_PROBE, case).env_remove("PEROUN_READER");
    if let Some(reader) = reader {
        command.env("PEROUN_READER", reader);
    }
    let out = command.output().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "{case}: {text}");
    assert!(text.contains("1 passed"), "{case}: {text}");
}

#[test]
fn reader_program_is_found_next_to_the_app() {
    let exe = std::env::current_exe().unwrap();
    let dir = exe.parent().unwrap().to_path_buf();
    match std::env::var(READER_PROBE).as_deref() {
        Ok("env") => {
            assert_eq!(
                reader_program(),
                Some(PathBuf::from("/fake/tools/peroun-reader"))
            );
            return;
        }
        Ok("beside") => {
            let found = reader_program().map(|p| fs::canonicalize(p).unwrap());
            assert_eq!(
                found,
                Some(fs::canonicalize(dir.join(READER_NAME)).unwrap())
            );
            return;
        }
        Ok("none") => {
            assert_eq!(reader_program(), None);
            assert_eq!(missing_pool(reader_program()), READER_MISSING);
            return;
        }
        _ => {}
    }

    let copy_of = |folder: &Path| {
        let name = exe.file_name().unwrap();
        let copy = folder.join(name);
        if fs::hard_link(&exe, &copy).is_err() {
            fs::copy(&exe, &copy).unwrap();
        }
        copy
    };
    let beside = tempfile::Builder::new()
        .prefix("fake-app-")
        .tempdir_in(&dir)
        .unwrap();
    let with_reader = copy_of(beside.path());
    fs::write(beside.path().join(READER_NAME), b"fake reader").unwrap();
    let alone = tempfile::Builder::new()
        .prefix("fake-app-")
        .tempdir_in(&dir)
        .unwrap();
    let without = copy_of(alone.path());

    probe("env", &with_reader, Some("/fake/tools/peroun-reader"));
    probe("beside", &with_reader, None);
    probe("none", &without, None);
}

fn csv_table(dir: &Path, name: &str, body: &str) -> (PathBuf, Box<Table>) {
    let path = write(dir, name, body.as_bytes());
    let table = Table::open(&path).unwrap();
    table.wait_counted();
    (path, Box::new(table))
}

fn table_id(info: Value) -> String {
    info["tableId"].as_str().expect("a table id").to_string()
}

#[test]
fn results_never_evict_their_source() {
    let (_tmp, dir) = base();
    let state = TableState::default();
    let ids: Vec<String> = (0..MAX_OPEN_TABLES)
        .map(|i| {
            let path = write(
                &dir,
                &format!("t{i}.csv"),
                format!("name,n\nrow,{i}\n").as_bytes(),
            );
            table_id(json_of(state.open_with(&path).unwrap()))
        })
        .collect();
    let source = &ids[0];
    let (_, ops) = csv_table(&dir, "result-1.csv", "x\nfake result one\n");
    let first = state.insert_result(source, ops).unwrap();
    for id in &ids[1..] {
        let _ = state.status_with(id);
    }
    state.status_with(&first).unwrap();

    let extra = write(&dir, "extra.csv", b"name,n\nrow,extra\n");
    let newest = table_id(json_of(state.open_with(&extra).unwrap()));
    state
        .status_with(source)
        .expect("a table with a live result stays open");
    state
        .status_with(&first)
        .expect("the live result stays open");
    state.status_with(&newest).unwrap();
    assert!(
        closed(state.status_with(&ids[1])),
        "the least recently used other table closes"
    );

    let (_, ops) = csv_table(&dir, "result-2.csv", "x\nfake result two\n");
    let second = state.insert_result(source, ops).unwrap();
    assert_ne!(second, first);
    assert!(closed(state.status_with(&first)), "one result a source");
    state.status_with(&second).unwrap();

    state.close_result(source);
    assert!(closed(state.status_with(&second)));
    state
        .status_with(source)
        .expect("closing the result keeps its source");

    let (_, ops) = csv_table(&dir, "result-3.csv", "x\nfake result three\n");
    let third = state.insert_result(source, ops).unwrap();
    state.close_with(&third);
    assert!(
        closed(state.status_with(&third)),
        "closing a result id closes it"
    );
    state.status_with(source).unwrap();
    assert!(
        state
            .insert_result(&"0".repeat(32), csv_table(&dir, "r4.csv", "x\n1\n").1)
            .is_err()
    );
}

#[test]
fn table_source_follows_the_header() {
    let (_tmp, dir) = base();
    let state = TableState::default();
    let (path, ops) = csv_table(&dir, "semi.csv", "name;amount\nfig;3\npear;1\n");
    let source = TableSource {
        path: path.clone(),
        root: dir.clone(),
        format: TableFormat::Csv,
        delimiter: Some('|'),
        header: false,
    };
    let id = state.insert(ops, Some(source));
    let got = state.source_of(&id).expect("a source");
    assert_eq!((got.path, got.root), (path.clone(), dir.clone()));
    assert_eq!(
        (got.delimiter, got.header),
        (Some(';'), true),
        "from the table's own info"
    );

    state.set_header_with(&id, false).unwrap();
    let got = state.source_of(&id).expect("a source");
    assert_eq!((got.delimiter, got.header), (Some(';'), false));
    assert_eq!(json_of(got.format), json!("csv"));
    assert!(state.source_of(&"0".repeat(32)).is_none());
}

fn direct_rows(table: &mut Table, offset: u64, limit: usize) -> Value {
    json_of(table.rows(offset, limit).unwrap())
}

#[test]
fn table_ops_serve_in_process_tables() {
    let (_tmp, dir) = base();
    let state = TableState::default();
    let csv = write(&dir, "shapes.csv", b"name,amount\nfig,3\npear,1\nplum,2\n");
    let id = table_id(json_of(state.open_with(&csv).unwrap()));
    let page = json_of(state.rows_with(&id, 0, 10).unwrap());
    assert_eq!(
        page["rows"],
        json!([["fig", "3"], ["pear", "1"], ["plum", "2"]])
    );
    assert_eq!(
        (&page["offset"], &page["numbers"]),
        (&json!(0), &json!([0, 1, 2]))
    );
    let page = json_of(state.rows_with(&id, 1, 2).unwrap());
    assert_eq!(
        (&page["rows"], &page["numbers"]),
        (&json!([["pear", "1"], ["plum", "2"]]), &json!([1, 2]))
    );
    assert_eq!(
        json_of(state.find_with(&id, "plum", None, false).unwrap()),
        json!({ "row": 2, "column": 0 })
    );
    let sorted = json_of(state.sort_with(&id, Some(1), true).unwrap());
    assert_eq!(sorted["sort"], json!({ "column": 1, "descending": true }));
    let page = json_of(state.rows_with(&id, 0, 10).unwrap());
    assert_eq!(
        page["rows"],
        json!([["fig", "3"], ["plum", "2"], ["pear", "1"]])
    );
    assert_eq!(
        page["numbers"],
        json!([0, 2, 1]),
        "the file's rows in the sorted order"
    );
    state.sort_with(&id, None, false).unwrap();
    let headless = json_of(state.set_header_with(&id, false).unwrap());
    assert_eq!(headless["header"], false);
    let page = json_of(state.rows_with(&id, 0, 1).unwrap());
    assert_eq!(
        (&page["rows"], &page["numbers"]),
        (&json!([["name", "amount"]]), &json!([0]))
    );
    state.close_with(&id);
    assert!(closed(state.status_with(&id)));

    let gamma = repo_root().join("fixtures/viewers/gamma.xlsx");
    let mut direct = Table::open(&gamma).unwrap();
    direct.wait_counted();
    let info = json_of(state.open_with(&gamma).unwrap());
    assert_eq!(info["format"], "xlsx");
    assert_eq!(info["sheets"], json!(["Data", "Calc"]));
    let id = table_id(info.clone());
    for sheet in [0, 1] {
        if sheet == 1 {
            let picked = json_of(state.select_sheet_with(&id, 1).unwrap());
            assert_eq!(picked["sheet"], 1);
            direct.select_sheet(1).unwrap();
            direct.wait_counted();
        }
        let page = json_of(state.rows_with(&id, 0, 50).unwrap());
        let rows = page["rows"].as_array().unwrap();
        assert!(!rows.is_empty(), "sheet {sheet}: {page}");
        assert_eq!(
            page["rows"],
            direct_rows(&mut direct, 0, 50),
            "sheet {sheet}"
        );
        let numbers: Vec<u64> = (0..rows.len() as u64).collect();
        assert_eq!(page["numbers"], json!(numbers), "sheet {sheet}");
    }
    let status = json_of(state.status_with(&id).unwrap());
    assert_eq!(status["rows"], json!(direct.info().rows));
}

#[test]
fn viewer_prefs_round_trip() {
    let (_tmp, dir) = base();
    let file = dir.join("viewers.json");
    assert_eq!(
        prefs::load(&dir).query_tool,
        None,
        "a missing file loads the default"
    );

    let tool = dir.join("fake-bin").join("duckdb");
    prefs::save(
        &dir,
        &prefs::ViewerPrefs {
            query_tool: Some(tool.clone()),
        },
    )
    .unwrap();
    assert_eq!(prefs::load(&dir).query_tool, Some(tool.clone()));
    let saved: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(saved["queryTool"], json!(tool.to_string_lossy()));
    let names: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["viewers.json"], "no temporary file is left");

    prefs::save(&dir, &prefs::ViewerPrefs { query_tool: None }).unwrap();
    assert_eq!(prefs::load(&dir).query_tool, None);

    let sized = |len: usize| {
        let mut text = json!({ "queryTool": "/fake/bin/duckdb" }).to_string();
        text.push_str(&" ".repeat(len - text.len()));
        text
    };
    fs::write(&file, sized(as_usize(VIEWER_PREFS_MAX))).unwrap();
    assert_eq!(
        prefs::load(&dir).query_tool,
        Some(PathBuf::from("/fake/bin/duckdb"))
    );
    fs::write(&file, sized(as_usize(VIEWER_PREFS_MAX) + 1)).unwrap();
    assert_eq!(
        prefs::load(&dir).query_tool,
        None,
        "a file past the limit loads the default"
    );
    for broken in ["{not json", "[]", "{\"queryTool\": 7}", ""] {
        fs::write(&file, broken).unwrap();
        assert_eq!(prefs::load(&dir).query_tool, None, "{broken:?}");
    }
}

fn lib_source() -> String {
    read_repo("app/src-tauri/src/lib.rs")
}

#[test]
fn reader_pool_is_managed() {
    assert_eq!(missing_pool(None), READER_MISSING);
    let pool = ReaderPool::new(
        ReaderSpec {
            program: None,
            limits_env: None,
        },
        Arc::new(Instant::now),
    );
    assert_eq!(pool.live(), 0);
    pool.sweep_idle();
    assert_eq!(pool.live(), 0);

    let lib = lib_source();
    for needle in [
        "ReaderPool::new",
        "reader_program()",
        "QueryToolState",
        "sweep_idle",
        "READER_SWEEP",
    ] {
        assert!(lib.contains(needle), "lib.rs names {needle}");
    }
    assert!(lib.contains(".manage("), "lib.rs manages its state");
}

#[cfg(target_os = "macos")]
#[test]
fn quick_look_follows_the_previewer() {
    assert!(peroun_lib::viewer::quicklook::available());
}

const FOLLOW_UP_COMMANDS: [&str; 12] = [
    "viewer_change_revert",
    "table_filter",
    "table_query",
    "table_query_stop",
    "query_tool",
    "query_tool_pick",
    "query_tool_reset",
    "slides_layout",
    "slides_media",
    "viewer_pdf_cmap",
    "viewer_system_preview",
    "viewer_open_dropped",
];

// The names inside lib.rs's `generate_handler!`, each as its last path segment.
fn handler_names(lib: &str) -> BTreeSet<String> {
    let start = lib
        .find("generate_handler!")
        .expect("lib.rs registers its commands");
    let rest = &lib[start..];
    let open = rest.find('[').unwrap();
    let close = rest[open..].find(']').unwrap() + open;
    rest[open + 1..close]
        .split(',')
        .map(|item| {
            item.trim()
                .rsplit("::")
                .next()
                .unwrap_or("")
                .trim()
                .to_string()
        })
        .filter(|name| !name.is_empty())
        .collect()
}

#[test]
fn follow_up_commands_are_registered() {
    let names = handler_names(&lib_source());
    for command in FOLLOW_UP_COMMANDS {
        assert!(
            names.contains(command),
            "{command} is registered: {names:?}"
        );
    }
    for command in [
        "table_open",
        "table_rows",
        "viewer_text",
        "viewer_quick_look",
    ] {
        assert!(
            names.contains(command),
            "Plan 4's {command} stays registered"
        );
    }
}

#[test]
fn cmap_names_match_the_copied_files() {
    use peroun_lib::viewer::cmap_names::CMAP_NAMES;
    let folder = repo_root().join("node_modules/pdfjs-dist/cmaps");
    let files: BTreeSet<String> = fs::read_dir(&folder)
        .unwrap_or_else(|e| panic!("{}: {e}; run npm ci", folder.display()))
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter_map(|name| name.strip_suffix(".bcmap").map(str::to_string))
        .collect();
    let listed: BTreeSet<String> = CMAP_NAMES.iter().map(|n| n.to_string()).collect();
    assert_eq!(listed.len(), CMAP_NAMES.len(), "each name once");
    assert_eq!(listed, files);
    assert_eq!(CMAP_NAMES.len(), 168);
    assert!(listed.contains("UniJIS-UCS2-H"));
    assert!(
        CMAP_NAMES
            .iter()
            .all(|n| !n.contains('.') && !n.contains('/')),
        "file stems"
    );

    let vite = read_repo("app/ui/vite.config.ts");
    assert!(
        vite.contains("pdfjs-dist/cmaps") || vite.contains("cmaps/"),
        "vite copies the maps"
    );
    assert!(vite.contains("pdf-cmaps"), "into assets/pdf-cmaps");
}

#[test]
fn viewer_text_hash_matches_the_editor() {
    let (_tmp, dir) = base();
    let mut utf16 = vec![0xFF, 0xFE];
    utf16.extend(
        "h\u{e9}llo fake\r\nsecond line\r\n"
            .encode_utf16()
            .flat_map(u16::to_le_bytes),
    );
    let files = [
        ("crlf.txt", b"fake one\r\nfake two\r\n".to_vec()),
        ("utf16.txt", utf16),
        ("plain.txt", b"fake plain\n".to_vec()),
    ];
    let state = ViewerState::default();
    let known = vec![dir.clone()];
    for (name, bytes) in files {
        let path = write(&dir, name, &bytes);
        let (id, granted) = state
            .admit(&path.to_string_lossy(), &ResolvedPaths::new(8), &known)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let _ = state.record_kind(&id, ViewKind::Code);
        let text = read_text(&granted).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(
            text.hash,
            hash_hex(&bytes),
            "{name}: the hash of the bytes read"
        );
        assert_eq!(json_of(&text)["hash"], json!(hash_hex(&bytes)), "{name}");
        let opened = json_of(editor_open_with(&state, &id, &known).unwrap());
        assert_eq!(opened["base"]["hash"], json!(text.hash), "{name}: {opened}");
    }
}
