use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use peroun_lsp::languages;
use peroun_lsp::sample;
use peroun_lsp::table::{Row, find_program};
use peroun_lsp::types::{Position, Severity};
use serde_json::json;
use tempfile::TempDir;

const SAMPLE_FILES: [&str; 3] = ["pyproject.toml", "lib.py", "main.py"];

fn python_row_from_table() -> Row {
    languages::rows()
        .into_iter()
        .next()
        .expect("the language table holds no rows")
}

fn sample_source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/editor/lsp/python")
}

fn copy_sample(into: &Path) -> PathBuf {
    let project = into.join("python");
    fs::create_dir(&project).unwrap();
    for name in SAMPLE_FILES {
        fs::copy(sample_source().join(name), project.join(name))
            .unwrap_or_else(|e| panic!("copying {name}: {e}"));
    }
    project.canonicalize().unwrap()
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

#[test]
fn python_row() {
    let row = python_row_from_table();
    assert_eq!(row.group, "python", "the first row is not Python");
    assert_eq!(row.name, "Python");
    assert_eq!(row.files, &[("py", "python"), ("pyi", "python")]);
    assert_eq!(
        row.programs,
        &["basedpyright-langserver", "pyright-langserver"]
    );
    assert_eq!(row.args, &["--stdio"]);
    assert_eq!(
        row.root_markers,
        &[
            "pyproject.toml",
            "setup.py",
            "setup.cfg",
            "pyrightconfig.json",
            "requirements.txt",
        ]
    );
    assert!(!row.topmost_root);
    assert!(
        row.hint.contains("npm install -g basedpyright"),
        "hint: {:?}",
        row.hint
    );
    assert_eq!((row.settings)(), json!({}));
    assert_eq!((row.init_options)(), json!({}));

    let own = languages::python::row();
    assert_eq!(own.group, row.group);
    assert_eq!(own.programs, row.programs);
    assert_eq!(own.hint, row.hint);
}

#[test]
#[ignore = "needs a Python language server; run cargo xtask lsp python"]
fn python_sample() {
    let row = python_row_from_table();
    assert_eq!(row.group, "python");
    let path_var = env::var_os("PATH").unwrap_or_default();
    let pathext = env::var_os("PATHEXT");
    let program = find_program(&row, &path_var, pathext.as_deref()).unwrap_or_else(|| {
        panic!(
            "no Python language server on the PATH; install one with `{}` or run cargo xtask lsp --install python",
            row.hint
        )
    });

    let tmp = TempDir::new().unwrap();
    let project = copy_sample(tmp.path());
    let main = project.join("main.py");
    let lib = project.join("lib.py");
    let call = Position {
        line: 2,
        character: 0,
    };

    let outcome = sample::check(&row, &program, &project, &main, Some(call))
        .unwrap_or_else(|e| panic!("sample check with {}: {e}", program.display()));

    assert!(
        outcome
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error && d.range.start.line == 2),
        "no error on line 2 of main.py: {:?}\n{}",
        outcome.diagnostics,
        outcome.output
    );
    assert!(
        outcome.definition.iter().any(|loc| {
            let path = url::Url::parse(&loc.uri)
                .ok()
                .and_then(|u| u.to_file_path().ok());
            path.is_some_and(|p| same_file(&p, &lib)) && loc.range.start.line == 0
        }),
        "no definition in lib.py at line 0: {:?}\n{}",
        outcome.definition,
        outcome.output
    );
}
