use std::path::{Path, PathBuf};

use peroun_lsp::languages::{css, rows};
use peroun_lsp::sample;
use peroun_lsp::table::{Row, find_program, row_for};
use peroun_lsp::types::{Position, Severity};
use serde_json::json;

fn sample_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/editor/lsp/css")
        .canonicalize()
        .expect("the css sample exists")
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
fn css_row() {
    let row = css::row();
    assert_eq!(row.group, "css");
    assert_eq!(row.name, "CSS");
    assert_eq!(
        row.files,
        &[("css", "css"), ("scss", "scss"), ("less", "less")]
    );
    assert_eq!(row.programs, &["vscode-css-language-server"]);
    assert_eq!(row.args, &["--stdio"]);
    assert_eq!(row.root_markers, &["package.json"]);
    assert!(!row.topmost_root);
    assert_eq!(row.hint, "npm install -g vscode-langservers-extracted");
    assert!((row.settings)().is_object());
    assert_eq!((row.init_options)(), json!({}));

    assert_eq!(position_of("css"), position_of("python") + 3);

    let all = rows();
    let (found, id) = row_for(&all, Path::new("styles/theme.scss")).expect("a row for .scss");
    assert_eq!(found.group, "css");
    assert_eq!(id, "scss");
}

#[test]
#[ignore = "needs a CSS language server; run cargo xtask lsp css"]
fn css_sample() {
    let row = css::row();
    let program = program_for(&row);
    let project = sample_dir();
    let outcome = sample::check(
        &row,
        &program,
        &project,
        &project.join("style.scss"),
        Some(Position {
            line: 3,
            character: 10,
        }),
    )
    .unwrap_or_else(|e| panic!("sample check failed: {e}"));

    assert!(
        outcome
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Warning && d.range.start.line == 4),
        "a warning on line 4 of style.scss: {:?}\n{}",
        outcome.diagnostics,
        outcome.output
    );
    assert!(
        outcome
            .definition
            .iter()
            .any(|l| l.uri.ends_with("/style.scss") && l.range.start.line == 0),
        "the definition of $tone at line 0: {:?}\n{}",
        outcome.definition,
        outcome.output
    );
}
