use std::path::{Path, PathBuf};

use peroun_lsp::languages::{rows, typescript};
use peroun_lsp::sample;
use peroun_lsp::table::{Row, find_program, row_for};
use peroun_lsp::types::{Position, Severity};
use serde_json::json;

fn sample_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/editor/lsp/typescript")
        .canonicalize()
        .expect("the typescript sample exists")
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
fn typescript_row() {
    let row = typescript::row();
    assert_eq!(row.group, "typescript");
    assert_eq!(row.name, "JavaScript and TypeScript");
    assert_eq!(
        row.files,
        &[
            ("ts", "typescript"),
            ("mts", "typescript"),
            ("cts", "typescript"),
            ("tsx", "typescriptreact"),
            ("js", "javascript"),
            ("mjs", "javascript"),
            ("cjs", "javascript"),
            ("jsx", "javascriptreact"),
        ]
    );
    assert_eq!(row.programs, &["typescript-language-server"]);
    assert_eq!(row.args, &["--stdio"]);
    assert_eq!(
        row.root_markers,
        &["tsconfig.json", "jsconfig.json", "package.json"]
    );
    assert!(!row.topmost_root);
    assert_eq!(
        row.hint,
        "npm install -g typescript-language-server typescript@6"
    );
    assert!(row.hint.contains("typescript@6"));
    assert!((row.settings)().is_object());

    let init = (row.init_options)();
    assert_eq!(
        init,
        json!({
            "preferences": { "includeCompletionsForModuleExports": true },
            "disableAutomaticTypingAcquisition": true
        })
    );
    assert_eq!(init["disableAutomaticTypingAcquisition"], json!(true));
    assert!(init.get("plugins").is_none());

    let python = position_of("python");
    assert_eq!(position_of("typescript"), python + 1);
    assert_eq!(position_of("html"), python + 2);
    assert_eq!(position_of("css"), python + 3);
    assert_eq!(position_of("json"), python + 4);

    let all = rows();
    let (found, id) = row_for(&all, Path::new("src/App.tsx")).expect("a row for .tsx");
    assert_eq!(found.group, "typescript");
    assert_eq!(id, "typescriptreact");
    let (found, id) = row_for(&all, Path::new("src/index.mjs")).expect("a row for .mjs");
    assert_eq!(found.group, "typescript");
    assert_eq!(id, "javascript");
}

#[test]
#[ignore = "needs a TypeScript language server; run cargo xtask lsp typescript"]
fn typescript_sample() {
    let row = typescript::row();
    let program = program_for(&row);
    let project = sample_dir();
    let outcome = sample::check(
        &row,
        &program,
        &project,
        &project.join("main.ts"),
        Some(Position {
            line: 2,
            character: 0,
        }),
    )
    .unwrap_or_else(|e| panic!("sample check failed: {e}"));

    assert!(
        outcome
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error && d.range.start.line == 2),
        "an error on line 2 of main.ts: {:?}\n{}",
        outcome.diagnostics,
        outcome.output
    );
    assert!(
        outcome
            .definition
            .iter()
            .any(|l| l.uri.ends_with("/lib.ts") && l.range.start.line == 0),
        "a definition in lib.ts at line 0: {:?}\n{}",
        outcome.definition,
        outcome.output
    );
}
