use std::fs;
use std::path::{Path, PathBuf};

use peroun_edit::text::hash_hex;
use peroun_lib::ResolvedPaths;
use peroun_lib::editor::save::{
    CANNOT_SAVE, editor_compare_with, editor_open_with, editor_save_with,
};
use peroun_lib::editor::{EditBase, SaveOutcome, WriteEnds};
use peroun_lib::viewer::ViewKind;
use peroun_lib::viewer::access::ViewerState;
use serde_json::{Value, json};

const OUTSIDE: &str = "This file is outside the folders Peroun knows; it opens read-only";
const IN_GIT: &str = "Files inside .git are not edited here";
const LOSSY: &str = "Some characters could not be read; editing is off so the file is not damaged";
const CHANGED: &str = "The file changed; open it again";
const OLD: &str = "fake-sample old\nline two\n";
const NEW: &str = "fake-sample new\nline two\nline three\n";

fn base() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let real = fs::canonicalize(tmp.path()).unwrap();
    (tmp, real)
}

fn s(p: &Path) -> String {
    p.to_str().unwrap().to_string()
}

fn file(path: &Path, bytes: &[u8]) -> PathBuf {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
    path.to_path_buf()
}

fn no_links() -> ResolvedPaths {
    ResolvedPaths::new(8)
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/editor/text")
        .join(name)
}

// The kind `viewer_open` would have recorded for the id.
#[allow(clippy::let_unit_value)]
fn opened_as(state: &ViewerState, id: &str, kind: ViewKind) {
    let _ = state.record_kind(id, kind);
}

fn known_id(state: &ViewerState, path: &Path, known: &[PathBuf]) -> String {
    let (id, _) = state
        .admit(&s(path), &no_links(), known)
        .unwrap_or_else(|e| panic!("admit refused: {e}"));
    opened_as(state, &id, ViewKind::Code);
    id
}

fn open(state: &ViewerState, id: &str, known: &[PathBuf]) -> Value {
    match editor_open_with(state, id, known) {
        Ok(text) => serde_json::to_value(text).unwrap(),
        Err(e) => panic!("open refused: {e}"),
    }
}

fn refused<T>(result: Result<T, String>, what: &str) -> String {
    match result {
        Ok(_) => panic!("{what}: accepted"),
        Err(e) => e,
    }
}

fn save(
    state: &ViewerState,
    id: &str,
    text: &str,
    base_hash: &str,
    ends: WriteEnds,
    known: &[PathBuf],
) -> Result<Value, String> {
    editor_save_with(state, id, text, base_hash, ends, known)
        .map(|outcome| serde_json::to_value(outcome).unwrap())
}

fn assert_saved(got: Result<Value, String>, bytes: &[u8]) {
    let v = got.unwrap_or_else(|e| panic!("save refused: {e}"));
    assert_eq!(v["kind"], "saved", "{v}");
    assert_eq!(v["base"]["hash"], hash_hex(bytes), "{v}");
    assert_eq!(v["base"]["bytes"], bytes.len(), "{v}");
}

fn assert_read_only(v: &Value, line: &str) {
    assert_eq!(v["writable"], false, "{v}");
    assert_eq!(v["readOnly"], line, "{v}");
}

#[test]
fn known_folder_files_are_writable() {
    let (_tmp, base) = base();
    let root = base.join("repo");
    let a = file(&root.join("docs").join("a.txt"), OLD.as_bytes());
    let known = vec![root.clone()];
    let state = ViewerState::default();
    let id = known_id(&state, &a, &known);

    let v = open(&state, &id, &known);
    assert_eq!(v["writable"], true, "{v}");
    assert_eq!(v["readOnly"], Value::Null, "{v}");
    assert_eq!(v["text"], OLD);
    assert_eq!(v["encoding"], "utf-8");
    assert_eq!(v["lineEnds"], "lf");
    assert_eq!(v["base"]["hash"], hash_hex(OLD.as_bytes()));
    assert_eq!(v["base"]["bytes"], OLD.len());
    assert!(
        v["base"]["modifiedMs"].as_u64().is_some_and(|ms| ms > 0),
        "{v}"
    );

    let hash = v["base"]["hash"].as_str().unwrap();
    assert_saved(
        save(&state, &id, NEW, hash, WriteEnds::Lf, &known),
        NEW.as_bytes(),
    );
    assert_eq!(fs::read_to_string(&a).unwrap(), NEW);
}

#[test]
fn picked_files_are_writable() {
    let (_tmp, base) = base();
    let root = base.join("repo");
    fs::create_dir_all(&root).unwrap();
    let p = file(&base.join("picked").join("p.txt"), OLD.as_bytes());
    let known = vec![root];
    let state = ViewerState::default();
    let (id, _) = state.admit_picked(&p).unwrap();
    opened_as(&state, &id, ViewKind::Code);

    let v = open(&state, &id, &known);
    assert_eq!(v["writable"], true, "{v}");
    assert_eq!(v["readOnly"], Value::Null, "{v}");
    let hash = hash_hex(OLD.as_bytes());
    assert_saved(
        save(&state, &id, NEW, &hash, WriteEnds::Lf, &known),
        NEW.as_bytes(),
    );
    assert_eq!(fs::read_to_string(&p).unwrap(), NEW);
}

#[test]
fn link_files_outside_known_folders_are_read_only() {
    let (_tmp, base) = base();
    let root = base.join("repo");
    fs::create_dir_all(&root).unwrap();
    let linked = base.join("linked");
    let l = file(&linked.join("l.txt"), OLD.as_bytes());
    let known = vec![root];
    let links = no_links();
    links.remember(s(&l), linked.clone());
    let state = ViewerState::default();
    let (id, _) = state.admit(&s(&l), &links, &known).unwrap();
    opened_as(&state, &id, ViewKind::Code);

    assert_read_only(&open(&state, &id, &known), OUTSIDE);
    let hash = hash_hex(OLD.as_bytes());
    let e = refused(save(&state, &id, NEW, &hash, WriteEnds::Lf, &known), "link");
    assert_eq!(e, CANNOT_SAVE);
    assert_eq!(fs::read_to_string(&l).unwrap(), OLD);
}

#[test]
fn server_grants_are_read_only() {
    let (_tmp, base) = base();
    let root = base.join("repo");
    let served = file(&root.join("served.txt"), OLD.as_bytes());
    let known = vec![root];
    let state = ViewerState::default();
    assert!(state.grant_read(&served));
    let (id, _) = state.admit(&s(&served), &no_links(), &[]).unwrap();
    opened_as(&state, &id, ViewKind::Code);

    assert_read_only(&open(&state, &id, &known), CANNOT_SAVE);
    let hash = hash_hex(OLD.as_bytes());
    let e = refused(
        save(&state, &id, NEW, &hash, WriteEnds::Lf, &known),
        "server",
    );
    assert_eq!(e, CANNOT_SAVE);
    assert_eq!(fs::read_to_string(&served).unwrap(), OLD);
}

#[test]
fn picked_files_under_git_are_refused() {
    let (_tmp, base) = base();
    let root = base.join("repo");
    fs::create_dir_all(&root).unwrap();
    let other = base.join("elsewhere");
    file(&other.join(".git").join("HEAD"), b"ref: refs/heads/main\n");
    let hook_bytes = b"#!/bin/sh\necho fake-hook\n";
    let hook = file(
        &other.join(".git").join("hooks").join("pre-commit"),
        hook_bytes,
    );
    let known = vec![root];
    let state = ViewerState::default();
    let (id, _) = state.admit_picked(&hook).unwrap();
    opened_as(&state, &id, ViewKind::Code);

    assert_read_only(&open(&state, &id, &known), IN_GIT);
    let hash = hash_hex(hook_bytes);
    let e = refused(
        save(&state, &id, "echo planted\n", &hash, WriteEnds::Lf, &known),
        "picked hook",
    );
    assert_eq!(e, CANNOT_SAVE);
    assert_eq!(fs::read(&hook).unwrap(), hook_bytes);
}

#[test]
fn git_folders_are_never_written() {
    let (_tmp, base) = base();
    let root = base.join("repo");
    let config_bytes = b"[core]\n\tfake = true\n";
    let hook_bytes = b"#!/bin/sh\necho fake-hook\n";
    let config = file(&root.join(".git").join("config"), config_bytes);
    let hook = file(
        &root.join(".git").join("hooks").join("pre-commit"),
        hook_bytes,
    );
    let known = vec![root];
    let state = ViewerState::default();
    for (path, bytes) in [(config, &config_bytes[..]), (hook, &hook_bytes[..])] {
        let id = known_id(&state, &path, &known);
        assert_read_only(&open(&state, &id, &known), IN_GIT);
        let hash = hash_hex(bytes);
        let e = refused(
            save(&state, &id, "planted\n", &hash, WriteEnds::Lf, &known),
            "git file",
        );
        assert_eq!(e, CANNOT_SAVE);
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
}

#[test]
fn lossy_and_non_text_files_are_read_only() {
    let (_tmp, base) = base();
    let root = base.join("repo");
    let bad_bytes = fs::read(fixture("invalid-utf8.txt")).unwrap();
    let bad = file(&root.join("invalid-utf8.txt"), &bad_bytes);
    let table_bytes = b"a\tb\n1\t2\n";
    let table = file(&root.join("cells.tab"), table_bytes);
    let known = vec![root];
    let state = ViewerState::default();

    let id = known_id(&state, &bad, &known);
    assert_read_only(&open(&state, &id, &known), LOSSY);

    let (id, _) = state.admit(&s(&table), &no_links(), &known).unwrap();
    opened_as(&state, &id, ViewKind::Table);
    let hash = hash_hex(table_bytes);
    let e = refused(
        save(&state, &id, "a\tc\n", &hash, WriteEnds::Lf, &known),
        "table",
    );
    assert_eq!(e, CANNOT_SAVE);
    assert_eq!(fs::read(&table).unwrap(), table_bytes);
    assert_eq!(fs::read(&bad).unwrap(), bad_bytes);
}

#[test]
fn each_encoding_and_line_end_opens_as_it_is() {
    let (_tmp, base) = base();
    let root = base.join("repo");
    let known = vec![root.clone()];
    let state = ViewerState::default();
    let utf16be = |text: &str| {
        let mut out = vec![0xfe, 0xff];
        text.encode_utf16()
            .for_each(|u| out.extend(u.to_be_bytes()));
        out
    };
    let cases: [(&str, Vec<u8>, &str, &str); 5] = [
        ("plain.txt", b"fake one\nfake two\n".to_vec(), "utf-8", "lf"),
        (
            "bom.txt",
            b"\xef\xbb\xbffake one\r\nfake two\r\n".to_vec(),
            "utf-8-bom",
            "crlf",
        ),
        (
            "wide.txt",
            utf16be("fake one\nfake two\n"),
            "utf-16be",
            "lf",
        ),
        (
            "mixed.txt",
            b"fake one\r\nfake two\n".to_vec(),
            "utf-8",
            "mixed",
        ),
        ("single.txt", b"fake single line".to_vec(), "utf-8", "none"),
    ];
    for (name, bytes, encoding, ends) in cases {
        let path = file(&root.join(name), &bytes);
        let id = known_id(&state, &path, &known);
        let v = open(&state, &id, &known);
        assert_eq!(v["encoding"], encoding, "{name}: {v}");
        assert_eq!(v["lineEnds"], ends, "{name}: {v}");
        assert_eq!(v["writable"], true, "{name}: {v}");
    }
}

#[test]
fn a_lossy_file_is_never_written_even_with_its_own_hash() {
    let (_tmp, base) = base();
    let root = base.join("repo");
    let bytes = b"fake \xff\xfe bytes\n".to_vec();
    let bad = file(&root.join("bad.txt"), &bytes);
    let known = vec![root];
    let state = ViewerState::default();
    let id = known_id(&state, &bad, &known);
    let v = open(&state, &id, &known);
    assert_read_only(&v, LOSSY);
    let hash = v["base"]["hash"].as_str().unwrap().to_string();
    assert_eq!(hash, hash_hex(&bytes));

    let e = refused(
        save(&state, &id, NEW, &hash, WriteEnds::Lf, &known),
        "lossy",
    );
    assert_eq!(e, CANNOT_SAVE);
    assert_eq!(fs::read(&bad).unwrap(), bytes);
}

#[test]
fn a_file_past_the_limit_or_gone_is_not_opened_compared_or_saved() {
    const TOO_LARGE: &str = "Too large to show here";
    let git = peroun_git::git_program(&peroun_paths::Env::current().path).expect("git not found");
    let (_tmp, base) = base();
    let root = base.join("repo");
    let a = file(&root.join("a.txt"), OLD.as_bytes());
    let temp = base.join("app-temp");
    fs::create_dir_all(&temp).unwrap();
    let known = vec![root];
    let state = ViewerState::default();
    let id = known_id(&state, &a, &known);
    let hash = hash_hex(OLD.as_bytes());

    let big = vec![b'x'; 10_485_761];
    fs::write(&a, &big).unwrap();
    assert_eq!(
        refused(editor_open_with(&state, &id, &known), "open"),
        TOO_LARGE
    );
    assert_eq!(
        refused(
            editor_compare_with(&state, &id, OLD, WriteEnds::Lf, &git, &temp),
            "compare"
        ),
        "Too large to show"
    );
    let v = save(&state, &id, NEW, &hash, WriteEnds::Lf, &known).unwrap();
    assert_eq!(v, json!({ "kind": "conflict", "disk": null }));
    assert_eq!(fs::metadata(&a).unwrap().len(), big.len() as u64);
}

#[test]
fn save_checks_the_rule_again() {
    let (_tmp, base) = base();
    let root = base.join("repo");
    let a = file(&root.join("a.txt"), OLD.as_bytes());
    let known = vec![root];
    let state = ViewerState::default();
    let id = known_id(&state, &a, &known);
    assert_eq!(open(&state, &id, &known)["writable"], true);

    let hash = hash_hex(OLD.as_bytes());
    let e = refused(save(&state, &id, NEW, &hash, WriteEnds::Lf, &[]), "unknown");
    assert_eq!(e, CANNOT_SAVE);
    assert_eq!(fs::read_to_string(&a).unwrap(), OLD);
}

#[test]
fn kind_change_is_refused() {
    let (_tmp, base) = base();
    let root = base.join("repo");
    let a = file(&root.join("a.txt"), OLD.as_bytes());
    let known = vec![root];
    let state = ViewerState::default();
    let id = known_id(&state, &a, &known);

    let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    png.extend_from_slice(&[0, 0, 0, 0x0d, b'I', b'H', b'D', b'R']);
    png.extend_from_slice(b"fake-not-an-image");
    fs::write(&a, &png).unwrap();

    let e = refused(editor_open_with(&state, &id, &known), "open");
    assert_eq!(e, CHANGED);
    let hash = hash_hex(&png);
    let e = refused(save(&state, &id, NEW, &hash, WriteEnds::Lf, &known), "save");
    assert_eq!(e, CHANGED);
    assert_eq!(fs::read(&a).unwrap(), png);
}

fn utf16le(text: &str) -> Vec<u8> {
    let mut out = vec![0xff, 0xfe];
    text.encode_utf16()
        .for_each(|u| out.extend(u.to_le_bytes()));
    out
}

#[test]
fn line_ends_and_encoding_round_trip() {
    let (_tmp, base) = base();
    let root = base.join("repo");
    let bytes = fs::read(fixture("utf16le-crlf.txt")).unwrap();
    let wide = file(&root.join("wide.txt"), &bytes);
    let known = vec![root];
    let state = ViewerState::default();
    let id = known_id(&state, &wide, &known);

    let v = open(&state, &id, &known);
    assert_eq!(v["writable"], true, "{v}");
    assert_eq!(v["encoding"], "utf-16le");
    assert_eq!(v["lineEnds"], "crlf");
    let text = v["text"].as_str().unwrap().to_string();
    assert!(!text.contains('\r'), "{text:?}");
    assert!(text.contains("fake-sample alpha\n"), "{text:?}");
    assert_eq!(utf16le(&text.replace('\n', "\r\n")), bytes);

    let edited = text.replace("alpha", "omega");
    let expected = utf16le(&edited.replace('\n', "\r\n"));
    let hash = v["base"]["hash"].as_str().unwrap();
    assert_saved(
        save(&state, &id, &edited, hash, WriteEnds::Crlf, &known),
        &expected,
    );
    assert_eq!(fs::read(&wide).unwrap(), expected);
}

#[test]
fn compare_answers_a_file_diff() {
    let git = peroun_git::git_program(&peroun_paths::Env::current().path).expect("git not found");
    let (_tmp, base) = base();
    let root = base.join("repo");
    let a = file(&root.join("a.txt"), b"a\nb\n");
    let temp = base.join("app-temp");
    fs::create_dir_all(&temp).unwrap();
    let known = vec![root];
    let state = ViewerState::default();
    let id = known_id(&state, &a, &known);

    let diff = editor_compare_with(&state, &id, "a\nc\n", WriteEnds::Lf, &git, &temp)
        .unwrap_or_else(|e| panic!("compare refused: {e}"));
    let v = serde_json::to_value(diff).unwrap();
    assert_eq!(v["path"], "a.txt", "{v}");
    assert_eq!(v["binary"], false, "{v}");
    assert_eq!(v["tooLarge"], false, "{v}");
    let hunks = v["hunks"].as_array().unwrap();
    assert_eq!(hunks.len(), 1, "{v}");
    let changed: Vec<&Value> = hunks[0]["lines"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|l| l["op"] != " ")
        .collect();
    assert_eq!(
        changed,
        [
            &json!({ "op": "-", "text": "b", "oldNo": 2, "newNo": null }),
            &json!({ "op": "+", "text": "c", "oldNo": null, "newNo": 2 }),
        ]
    );
    assert_eq!(fs::read_dir(&temp).unwrap().count(), 0);
    assert_eq!(fs::read(&a).unwrap(), b"a\nb\n");

    let same = editor_compare_with(&state, &id, "a\nb\n", WriteEnds::Lf, &git, &temp)
        .unwrap_or_else(|e| panic!("compare refused: {e}"));
    assert_eq!(serde_json::to_value(same).unwrap()["hunks"], json!([]));
}

#[test]
fn save_outcome_shapes() {
    let stamp = || EditBase {
        hash: "fake0000".repeat(8),
        bytes: 12,
        modified_ms: 1_700_000_000_000,
    };
    let want =
        json!({ "hash": "fake0000".repeat(8), "bytes": 12, "modifiedMs": 1_700_000_000_000u64 });
    assert_eq!(
        serde_json::to_value(SaveOutcome::Saved { base: stamp() }).unwrap(),
        json!({ "kind": "saved", "base": want })
    );
    assert_eq!(
        serde_json::to_value(SaveOutcome::Conflict {
            disk: Some(stamp())
        })
        .unwrap(),
        json!({ "kind": "conflict", "disk": want })
    );
    assert_eq!(
        serde_json::to_value(SaveOutcome::Conflict { disk: None }).unwrap(),
        json!({ "kind": "conflict", "disk": null })
    );
}
