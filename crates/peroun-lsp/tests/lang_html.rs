use std::path::{Path, PathBuf};

use peroun_lsp::languages::{html, rows};
use peroun_lsp::sample;
use peroun_lsp::table::{Row, find_program, row_for};
use peroun_lsp::types::Severity;
use serde_json::json;

fn sample_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/editor/lsp/html")
        .canonicalize()
        .expect("the html sample exists")
}

fn program_for(row: &Row) -> PathBuf {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let pathext = std::env::var_os("PATHEXT");
    find_program(row, &path, pathext.as_deref()).unwrap_or_else(|| {
        panic!(
            "{} server not found; install it with: {}",
            row.name, row.hint
        )
    })
}

fn position_of(group: &str) -> usize {
    rows()
        .iter()
        .position(|row| row.group == group)
        .unwrap_or_else(|| panic!("rows() holds no {group} row"))
}

#[test]
fn html_row() {
    let row = html::row();
    assert_eq!(row.group, "html");
    assert_eq!(row.name, "HTML");
    assert_eq!(row.files, &[("html", "html"), ("htm", "html")]);
    assert_eq!(row.programs, &["vscode-html-language-server"]);
    assert_eq!(row.args, &["--stdio"]);
    assert_eq!(row.root_markers, &["package.json"]);
    assert!(!row.topmost_root);
    assert_eq!(row.hint, "npm install -g vscode-langservers-extracted");
    assert!((row.settings)().is_object());
    assert_eq!((row.init_options)(), json!({ "provideFormatter": false }));

    assert_eq!(position_of("html"), position_of("python") + 2);

    let all = rows();
    let (found, id) = row_for(&all, Path::new("site/page.htm")).expect("a row for .htm");
    assert_eq!(found.group, "html");
    assert_eq!(id, "html");
}

#[test]
#[ignore = "needs an HTML language server; run cargo xtask lsp html"]
fn html_sample() {
    let row = html::row();
    let program = program_for(&row);
    let project = sample_dir();
    let outcome = sample::check(&row, &program, &project, &project.join("index.html"), None)
        .unwrap_or_else(|e| panic!("sample check failed: {e}"));

    assert!(
        outcome
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Warning && d.range.start.line == 4),
        "the embedded style's warning on line 4 of index.html: {:?}\n{}",
        outcome.diagnostics,
        outcome.output
    );
    assert!(
        outcome.definition.is_empty(),
        "no definition asked: {:?}",
        outcome.definition
    );
}
