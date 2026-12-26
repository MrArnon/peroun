use std::fs;
use std::path::Path;

use tempfile::TempDir;
use xtask::budget::{lazy_budgets, required_lazy_budgets};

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
fn the_gate_needs_its_folder() {
    let empty = TempDir::new().unwrap();
    let absent = empty.path().join("absent");
    let err = required_lazy_budgets(&absent).unwrap_err();
    assert!(err.contains(&absent.display().to_string()), "{err}");
    assert!(required_lazy_budgets(empty.path()).is_err());
    let dir = folder(&[("Alpha.json", r#"{ "kb": 16 }"#)]);
    assert_eq!(
        required_lazy_budgets(dir.path()),
        Ok(vec![("Alpha".to_string(), 16)])
    );
}

#[test]
fn repository_declares_extensions_view() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../app/ui/lazy-chunks.d");
    let budgets = required_lazy_budgets(&dir).unwrap();
    let want = [
        ("ChangesView", 16),
        ("ExtensionsView", 30),
        ("ImagePreview", 3),
        ("NewSessionDialog", 3),
        ("ProfileForm", 3),
        ("SessionMenu", 4),
        ("SettingsView", 3),
        ("TasksPanel", 6),
        ("TranscriptView", 2),
        ("attaching", 3),
        ("dropping", 2),
        ("terminalAttach", 2),
    ];
    for (name, kb) in want {
        assert!(
            budgets.iter().any(|(n, k)| n == name && *k == kb),
            "{name} ({kb} KB) missing from {budgets:?}"
        );
    }
}
