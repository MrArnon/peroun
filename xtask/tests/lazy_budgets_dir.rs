use std::fs;
use std::path::Path;

use tempfile::TempDir;
use xtask::budget::lazy_budgets;

fn folder(files: &[(&str, &str)]) -> TempDir {
    let dir = TempDir::new().unwrap();
    for (name, body) in files {
        fs::write(dir.path().join(name), body).unwrap();
    }
    dir
}

#[test]
fn lazy_budgets_come_from_the_folder() {
    let dir = folder(&[
        ("Beta.json", r#"{ "kb": 6 }"#),
        ("Alpha.json", r#"{ "kb": 16 }"#),
    ]);
    assert_eq!(
        lazy_budgets(dir.path()),
        Ok(vec![("Alpha".to_string(), 16), ("Beta".to_string(), 6)])
    );
}

#[test]
fn missing_or_empty_folder_has_no_budgets() {
    let empty = TempDir::new().unwrap();
    assert_eq!(lazy_budgets(empty.path()), Ok(vec![]));
    assert_eq!(lazy_budgets(&empty.path().join("absent")), Ok(vec![]));
}

#[test]
fn bad_budget_file_names_its_path() {
    for body in [r#"{ "kb": 0 }"#, r#"{ "kb": "x" }"#, "not json"] {
        let dir = folder(&[("Broken.json", body)]);
        let path = dir.path().join("Broken.json");
        let err = lazy_budgets(dir.path()).unwrap_err();
        assert!(err.contains(&path.display().to_string()), "{body}: {err}");
    }
}

#[test]
fn repository_declares_extensions_view() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../app/ui/lazy-chunks.d");
    let budgets = lazy_budgets(&dir).unwrap();
    assert!(
        budgets.contains(&("ExtensionsView".to_string(), 30)),
        "{budgets:?}"
    );
}
