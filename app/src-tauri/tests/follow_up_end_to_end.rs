mod config_common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use config_common::*;
use peroun_edit::text::hash_hex;
use peroun_git::hunks::ChangeRef;
use peroun_git::{DEFAULT_LIMITS, file_diff_full};
use peroun_lib::editor::WriteEnds;
use peroun_lib::editor::save::editor_save_with;
use peroun_lib::viewer::ViewKind;
use peroun_lib::viewer::access::ViewerState;
use peroun_lib::viewer::diff::git_file_diff_full_with;
use peroun_lib::viewer::dropped::open_dropped_with;
use peroun_lib::viewer::hunks::change_revert_with;
use peroun_lib::viewer::isolated::{ReaderPool, ReaderSpec, open_isolated};
use peroun_lib::viewer::limits::DROP_AGAIN;
use peroun_lib::viewer::query::{QueryDeps, QueryToolState, prelude, query_with, tool_with};
use peroun_lib::viewer::read::{file_facts, read_text_as, text_allowed};
use peroun_lib::viewer::tables::{TableFormat, TableInfo, TableState, isolated_format};
use peroun_lib::{DropLog, ResolvedPaths};
use peroun_tables::{ColumnCondition, FilterOp, TableFilter};
use serde_json::{Value, json};

const QUERY_WAIT: Duration = Duration::from_secs(30);

fn built(var: &str, name: &str) -> PathBuf {
    let path = std::env::var_os(var).map(PathBuf::from).unwrap_or_else(|| {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/debug")
            .join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
    });
    assert!(
        path.is_file(),
        "{name} is missing at {}; `cargo xtask check` builds it and sets {var}",
        path.display()
    );
    path
}

fn reader_pool() -> ReaderPool {
    let spec = ReaderSpec {
        program: Some(built("PEROUN_READER", "peroun-reader")),
        limits_env: None,
    };
    ReaderPool::new(spec, Arc::new(Instant::now))
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/viewers-4b/tables")
        .join(name)
}

fn real_dir() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let real = fs::canonicalize(tmp.path()).unwrap();
    (tmp, real)
}

fn js(value: impl serde::Serialize) -> Value {
    serde_json::to_value(value).unwrap()
}

// What `viewer_open` records: the id, then the kind the file was opened as.
fn open_file(state: &ViewerState, path: &Path, known: &[PathBuf]) -> (String, ViewKind) {
    let (id, granted) = state
        .admit(&s(path), &ResolvedPaths::new(8), known)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let file = file_facts(id.clone(), &granted, known).unwrap();
    assert!(state.record_kind(&id, file.kind.clone()));
    (id, file.kind)
}

// `table_open`'s body, without the app handle.
fn table_open(
    state: &ViewerState,
    tables: &TableState,
    pool: &ReaderPool,
    id: &str,
) -> Result<TableInfo, String> {
    let (granted, kind) = state.granted_as(id)?;
    match isolated_format(&granted.path) {
        Some(format) if kind == Some(ViewKind::Table) => {
            open_isolated(tables, pool, &granted, format)
        }
        _ => tables.open_in(&granted.path, &granted.root),
    }
}

fn first_column(tables: &TableState, id: &str, offset: u64) -> (Vec<String>, Value) {
    let page = js(tables.rows_with(id, offset, 100).unwrap());
    let names = page["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r[0].as_str().unwrap_or_default().to_string())
        .collect();
    (names, page["numbers"].clone())
}

#[test]
fn isolated_tables_filter_end_to_end() {
    let (_tmp, root) = real_dir();
    let path = root.join("phi.ods");
    fs::copy(fixture("phi.ods"), &path).unwrap();
    let known = vec![root.clone()];
    let state = ViewerState::default();
    let (id, kind) = open_file(&state, &path, &known);
    assert_eq!(kind, ViewKind::Table);

    let pool = reader_pool();
    let tables = TableState::default();
    let info = js(table_open(&state, &tables, &pool, &id).unwrap());
    assert_eq!(info["format"], "ods", "{info}");
    assert_eq!(info["isolated"], true, "{info}");
    assert_eq!(info["sheets"], json!(["alpha", "beta"]));
    assert_eq!(info["rows"], 3, "{info}");
    assert_eq!(pool.live(), 1);
    let table = info["tableId"].as_str().unwrap().to_string();

    // A typed condition on the numbers column, evaluated inside the reader.
    let positive = TableFilter {
        any: None,
        columns: vec![ColumnCondition {
            column: 1,
            op: FilterOp::Gt,
            value: Some("0".to_string()),
            value2: None,
        }],
    };
    let filtered = js(tables.filter(&table, Some(positive)).unwrap());
    assert_eq!(filtered["filtered"], 2, "{filtered}");
    assert_eq!(
        filtered["filtering"], false,
        "the sealed reader filters inline"
    );
    assert_eq!(filtered["isolated"], true);
    let (names, numbers) = first_column(&tables, &table, 0);
    assert_eq!(names, ["fake-one", "fake-three"]);
    assert_eq!(numbers, json!([0, 2]));

    let sorted = js(tables.sort_with(&table, Some(1), true).unwrap());
    assert_eq!(sorted["sort"], json!({ "column": 1, "descending": true }));
    assert_eq!(sorted["filtered"], 2, "{sorted}");
    let (names, numbers) = first_column(&tables, &table, 0);
    assert_eq!(names, ["fake-three", "fake-one"]);
    assert_eq!(numbers, json!([2, 0]));

    let one = tables.find_with(&table, "FAKE-ONE", None, false).unwrap();
    assert_eq!(js(one), json!({ "row": 1, "column": 0 }));
    let hidden = tables.find_with(&table, "fake-two", None, false).unwrap();
    assert_eq!(js(hidden), Value::Null, "a filtered-out row is not found");

    let cleared = js(tables.filter(&table, None).unwrap());
    assert_eq!(cleared["filtered"], Value::Null, "{cleared}");
    let (names, numbers) = first_column(&tables, &table, 0);
    assert_eq!(names, ["fake-three", "fake-one", "fake-two"]);
    assert_eq!(numbers, json!([2, 0, 1]));

    tables.close_with(&table);
    let started = Instant::now();
    while pool.live() > 0 && started.elapsed() < QUERY_WAIT {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(pool.live(), 0, "closing the table ends its reader");
}

#[test]
fn isolated_parquet_queries_end_to_end() {
    let (_tmp, base) = real_dir();
    let (root, home, scratch, bin) = (
        base.join("granted"),
        base.join("home"),
        base.join("scratch"),
        base.join("bin"),
    );
    for dir in [&root, &home, &scratch, &bin] {
        fs::create_dir_all(dir).unwrap();
    }
    let tool_file = format!("duckdb{}", std::env::consts::EXE_SUFFIX);
    let tool_path = bin.join(&tool_file);
    fs::copy(
        built("PEROUN_FAKE_QUERY_TOOL", "fake-query-tool"),
        &tool_path,
    )
    .unwrap();
    fs::write(tool_path.with_extension("version"), "v1.4.4 fake000000").unwrap();
    let tool = QueryToolState::default();
    let login = std::env::join_paths([&bin]).unwrap();
    let found = js(tool_with(&tool, &login, None, &home));
    assert_eq!(found["usable"], true, "{found}");

    let path = root.join("wide.parquet");
    fs::copy(fixture("wide.parquet"), &path).unwrap();
    let known = vec![root.clone()];
    let state = ViewerState::default();
    let (id, kind) = open_file(&state, &path, &known);
    assert_eq!(kind, ViewKind::Table);
    let pool = reader_pool();
    let tables = TableState::default();
    let info = js(table_open(&state, &tables, &pool, &id).unwrap());
    assert_eq!(info["format"], "parquet", "{info}");
    assert_eq!(info["isolated"], true, "{info}");
    assert_eq!(info["rows"], 1600, "{info}");
    let table = info["tableId"].as_str().unwrap().to_string();

    let source = tables
        .source_of(&table)
        .expect("the reader's table has a source");
    assert_eq!(source.format, TableFormat::Parquet);
    assert_eq!(source.path, path);
    assert_eq!(source.root, root);

    let log = base.join("log.jsonl");
    let env = vec![
        ("PATH".to_string(), s(&bin)),
        ("FAKE_TOOL_LOG".to_string(), s(&log)),
        ("FAKE_TOOL_MODE".to_string(), "result".to_string()),
        ("FAKE_TOOL_ROWS".to_string(), "250".to_string()),
    ];
    let deps = QueryDeps {
        tables: &tables,
        tool: &tool,
        env: &env,
        scratch: &scratch,
        timeout: QUERY_WAIT,
    };
    let sql = "SELECT * FROM t";
    let outcome = js(query_with(&deps, &table, sql).unwrap());
    assert_eq!(outcome["kind"], "result", "{outcome}");
    assert_eq!(outcome["cut"], false, "{outcome}");

    let text = fs::read_to_string(&log).unwrap();
    let runs: Vec<Value> = text
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(runs.len(), 1, "one run of the tool");
    let cwd = PathBuf::from(runs[0]["cwd"].as_str().unwrap());
    let expected = prelude(&source, &cwd, false).unwrap();
    assert!(
        expected.contains("read_parquet("),
        "the Parquet prelude: {expected}"
    );
    assert_eq!(runs[0]["stdin"], format!("{expected}\n{sql}"));

    let result = &outcome["table"];
    assert_eq!(result["rows"], 250, "{result}");
    let result_id = result["tableId"].as_str().unwrap();
    let (first, numbers) = first_column(&tables, result_id, 0);
    assert_eq!(first.len(), 100);
    assert_eq!(first[0], "0");
    assert_eq!(numbers[99], 99);
    let (last, numbers) = first_column(&tables, result_id, 200);
    assert_eq!(last.len(), 50);
    assert_eq!(last[49], "249");
    assert_eq!(numbers[0], 200);
    assert!(
        fs::read_dir(&scratch).unwrap().next().is_none(),
        "the run's folder is removed"
    );
}

fn git_program() -> PathBuf {
    peroun_git::git_program(&peroun_paths::Env::current().path).expect("git not found on PATH")
}

// Git for Windows does not take verbatim `\\?\` paths.
fn plain(path: &Path) -> PathBuf {
    let text = path.to_string_lossy().into_owned();
    text.strip_prefix(r"\\?\")
        .map_or_else(|| path.to_path_buf(), PathBuf::from)
}

fn git(repo: &Path, args: &[&str]) {
    let out = Command::new(git_program())
        .arg("-C")
        .arg(plain(repo))
        .args([
            "-c",
            "user.name=Fake Person",
            "-c",
            "user.email=fake@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.autocrlf=false",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn numbered(change: impl Fn(u32) -> Option<&'static str>) -> String {
    (1..=20)
        .filter_map(|i| match change(i) {
            Some("") => None,
            Some(text) => Some(format!("{text}\n")),
            None => Some(format!("line {i}\n")),
        })
        .collect()
}

#[test]
fn reject_then_undo_end_to_end() {
    let mut w = World::new();
    let repo = w.home.join("work").join("three-e2e");
    fs::create_dir_all(&repo).unwrap();
    w.known = vec![repo.clone()];
    let committed = numbered(|_| None);
    let written = numbered(|i| match i {
        3 => Some("third changed"),
        10 => Some("tenth changed"),
        17 => Some(""),
        _ => None,
    });
    git(&repo, &["init", "-q"]);
    put(&repo.join("three.txt"), &committed);
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "fake base"]);
    let path = repo.join("three.txt");
    put(&path, &written);

    let host_changes = || {
        let diff = git_file_diff_full_with(&s(&repo), "three.txt", &w.known, &git_program())
            .unwrap_or_else(|e| panic!("the host diff: {e}"));
        assert_eq!(diff.hunks.len(), 1, "one whole-file hunk: {diff:?}");
        diff.hunks[0].changes.clone()
    };
    let all = host_changes();
    assert_eq!(all.len(), 3, "{all:?}");

    let (id, _) = w.grant_known(&path);
    let (granted, kind) = w.viewer.granted_as(&id).unwrap();
    let base = read_text_as(&granted, kind.as_ref()).unwrap().hash;
    let second = ChangeRef {
        old_start: all[1].old_start,
        new_start: all[1].new_start,
        fingerprint: all[1].fingerprint.clone(),
    };
    let diff = |cwd: &str, name: &str| {
        file_diff_full(&plain(Path::new(cwd)), &git_program(), name, DEFAULT_LIMITS)
            .map_err(|e| format!("{e:?}"))
    };
    let outcome = w
        .run(|deps| change_revert_with(deps, &id, &s(&repo), &second, &base, &diff))
        .map(js)
        .unwrap_or_else(|e| panic!("the reject: {e}"));
    assert_eq!(outcome["kind"], "reverted", "{outcome}");
    let rejected = written.replace("tenth changed\n", "line 10\n");
    assert_eq!(fs::read(&path).unwrap(), rejected.as_bytes());
    assert_eq!(outcome["base"]["hash"], hash_hex(rejected.as_bytes()));
    assert_eq!(outcome["before"], written.as_str());

    let left = host_changes();
    let prints = |c: &[peroun_git::hunks::Change]| -> Vec<String> {
        c.iter().map(|c| c.fingerprint.clone()).collect()
    };
    assert_eq!(
        prints(&left),
        [all[0].fingerprint.clone(), all[2].fingerprint.clone()],
        "only the second change is gone"
    );

    let before = outcome["before"].as_str().unwrap();
    let new_base = outcome["base"]["hash"].as_str().unwrap();
    let undo = editor_save_with(&w.viewer, &id, before, new_base, WriteEnds::Lf, &w.known)
        .map(js)
        .unwrap_or_else(|e| panic!("the undo: {e}"));
    assert_eq!(undo["kind"], "saved", "{undo}");
    assert_eq!(
        fs::read(&path).unwrap(),
        written.as_bytes(),
        "the undo restores the file byte for byte"
    );
    assert_eq!(prints(&host_changes()), prints(&all));
}

#[test]
fn dropped_file_opens_end_to_end() {
    let w = World::new();
    // As the system names them; the core canonicalizes when it grants.
    let tmp = tempfile::tempdir().unwrap();
    let drop_dir = tmp.path().join("dropped");
    let notes = drop_dir.join("fake-notes.md");
    let beside = drop_dir.join("fake-beside.txt");
    let folder = drop_dir.join("fake-folder");
    let body = "# Fake notes\n\nfake dropped text\n";
    put(&notes, body);
    put(&beside, "fake text beside the drop\n");
    fs::create_dir_all(&folder).unwrap();

    let log = DropLog::default();
    let now = Instant::now();
    let dropped = vec![notes.clone(), folder.clone()];
    log.record(dropped.clone(), now);

    let got = open_dropped_with(&w.viewer, &log, &dropped, now).unwrap();
    assert_eq!((got.folders, got.refused, got.more), (1, 0, 0));
    assert_eq!(got.opened.len(), 1);
    let file = &got.opened[0];
    assert_eq!(file.name, "fake-notes.md");
    assert_eq!(file.kind, ViewKind::Markdown);

    // `viewer_text`'s body on the answered id.
    let (granted, opened) = w.viewer.granted_as(&file.id).unwrap();
    assert_eq!(granted.path, fs::canonicalize(&notes).unwrap());
    assert_eq!(granted.root, granted.path, "a dropped file is its own root");
    text_allowed(&granted, &w.roots(), &w.known).unwrap();
    let text = read_text_as(&granted, opened.as_ref()).unwrap();
    assert_eq!(text.text, body);
    assert_eq!(text.hash, hash_hex(body.as_bytes()));

    assert!(
        w.viewer
            .admit_relative(&file.id, "fake-beside.txt")
            .is_err(),
        "nothing beside a dropped file opens from its tab"
    );
    assert_eq!(
        open_dropped_with(&w.viewer, &log, &dropped, now),
        Err(DROP_AGAIN.to_string()),
        "a drop opens once"
    );
}

#[cfg(windows)]
mod windows_preview {
    use super::*;
    use peroun_lib::viewer::preview::system_preview_with;
    use peroun_reader_protocol::limits::PREVIEW_SIDE;

    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

    fn crc32(data: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in data {
            crc ^= u32::from(b);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        !crc
    }

    fn adler32(data: &[u8]) -> u32 {
        let (mut a, mut b) = (1u32, 0u32);
        for &byte in data {
            a = (a + u32::from(byte)) % 65_521;
            b = (b + a) % 65_521;
        }
        (b << 16) | a
    }

    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&u32::try_from(data.len()).unwrap().to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc32(&body).to_be_bytes());
    }

    // A grey 8-bit PNG with stored deflate blocks.
    fn synthetic_png(width: u32, height: u32) -> Vec<u8> {
        let mut raw = Vec::new();
        for y in 0..height {
            raw.push(0);
            for x in 0..width {
                raw.push(((x ^ y) & 0xff) as u8);
            }
        }
        let mut zlib = vec![0x78, 0x01];
        let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
        for (i, block) in blocks.iter().enumerate() {
            zlib.push(u8::from(i + 1 == blocks.len()));
            let len = u16::try_from(block.len()).unwrap();
            zlib.extend_from_slice(&len.to_le_bytes());
            zlib.extend_from_slice(&(!len).to_le_bytes());
            zlib.extend_from_slice(block);
        }
        zlib.extend_from_slice(&adler32(&raw).to_be_bytes());
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&width.to_be_bytes());
        ihdr.extend_from_slice(&height.to_be_bytes());
        ihdr.extend_from_slice(&[8, 0, 0, 0, 0]);
        let mut out = SIGNATURE.to_vec();
        chunk(&mut out, b"IHDR", &ihdr);
        chunk(&mut out, b"IDAT", &zlib);
        chunk(&mut out, b"IEND", &[]);
        out
    }

    #[test]
    fn windows_preview_end_to_end() {
        let (_tmp, root) = real_dir();
        let path = root.join("fake-drawing.png");
        fs::write(&path, synthetic_png(1600, 800)).unwrap();
        let state = ViewerState::default();
        let (id, _) = open_file(&state, &path, std::slice::from_ref(&root));
        let pool = reader_pool();

        let png = system_preview_with(&state, &pool, &id)
            .unwrap_or_else(|e| panic!("the system drew no preview: {e}"));
        assert!(png.len() > 24 && png[..8] == SIGNATURE, "not a PNG");
        assert_eq!(&png[12..16], b"IHDR");
        let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
        let height = u32::from_be_bytes(png[20..24].try_into().unwrap());
        assert!(width > 0 && height > 0, "{width}x{height}");
        assert!(
            width <= PREVIEW_SIDE && height <= PREVIEW_SIDE,
            "{width}x{height} past {PREVIEW_SIDE}"
        );
        assert_eq!(pool.live(), 0, "the preview's reader served one request");
    }
}
