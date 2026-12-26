use std::path::Path;

use peroun_lsp::languages;
use peroun_lsp::table::{Row, row_for};
use serde_json::{Value, json};

fn no_settings() -> Value {
    Value::Null
}

fn fake_options() -> Value {
    json!({ "fake": true })
}

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

fn fake_row() -> Row {
    let files: &'static [(&'static str, &'static str)] = Box::leak(
        vec![(leak("py"), leak("python")), (leak("pyi"), leak("python"))].into_boxed_slice(),
    );
    Row {
        group: leak("python"),
        name: leak("Fake Python"),
        files,
        programs: Box::leak(vec![leak("fake-python-server")].into_boxed_slice()),
        args: Box::leak(vec![leak("--stdio")].into_boxed_slice()),
        root_markers: Box::leak(vec![leak("pyproject.toml")].into_boxed_slice()),
        topmost_root: false,
        hint: leak("fake-install fake-python-server"),
        settings: no_settings,
        init_options: fake_options,
    }
}

fn other_row() -> Row {
    Row {
        group: "other",
        name: "Fake Other",
        files: &[("PY", "other-python"), ("txt", "plaintext")],
        programs: &["fake-other-server"],
        args: &[],
        root_markers: &[],
        topmost_root: true,
        hint: "fake-install fake-other-server",
        settings: no_settings,
        init_options: no_settings,
    }
}

#[test]
fn row_for_finds_by_extension() {
    let rows = [fake_row(), other_row()];
    let (row, id) = row_for(&rows, Path::new("a.PY")).expect("a.PY has a row");
    assert_eq!((row.group, id), ("python", "python"));
    let (row, id) = row_for(&rows, Path::new("/fake/src/b.py")).expect("b.py has a row");
    assert_eq!((row.group, id), ("python", "python"));
    assert_eq!((row.settings)(), Value::Null);
    assert_eq!((row.init_options)(), json!({ "fake": true }));
    let (row, id) = row_for(&rows, Path::new("notes.TXT")).expect("notes.TXT has a row");
    assert_eq!((row.group, id), ("other", "plaintext"));
    assert!(row_for(&rows, Path::new("a.rs")).is_none());
    assert!(row_for(&rows, Path::new("py")).is_none());
}

#[test]
fn empty_rows() {
    // The language tasks filled the table; an empty table still matches nothing.
    assert!(!languages::rows().is_empty());
    assert!(row_for(&[], Path::new("a.py")).is_none());
}
