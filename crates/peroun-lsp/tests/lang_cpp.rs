use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use peroun_lsp::languages;
use peroun_lsp::sample;
use peroun_lsp::table::{Row, find_program, row_for};
use peroun_lsp::types::{Position, Severity};
use serde_json::json;
use tempfile::TempDir;

const SAMPLE_FILES: [&str; 4] = ["compile_flags.txt", "lib.h", "lib.cpp", "main.cpp"];

fn cpp_row_from_table() -> Row {
    languages::rows()
        .into_iter()
        .find(|row| row.group == "cpp")
        .expect("the language table holds no cpp row")
}

fn sample_source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/editor/lsp/cpp")
}

fn copy_sample(into: &Path) -> PathBuf {
    let project = into.join("cpp");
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
fn cpp_row() {
    let rows = languages::rows();
    assert_eq!(
        rows.last().map(|row| row.group),
        Some("cpp"),
        "cpp is not the last row in priority order"
    );
    let row = cpp_row_from_table();
    assert_eq!(row.name, "C and C++");
    assert_eq!(
        row.files,
        &[
            ("c", "c"),
            ("h", "c"),
            ("cc", "cpp"),
            ("cpp", "cpp"),
            ("cxx", "cpp"),
            ("hh", "cpp"),
            ("hpp", "cpp"),
            ("hxx", "cpp"),
        ]
    );
    assert_eq!(row.programs, &["clangd"]);
    assert_eq!(row.args, &["--background-index=false"]);
    assert!(
        !row.args.iter().any(|a| a.contains("query-driver")),
        "args name a compiler to query: {:?}",
        row.args
    );
    assert_eq!(
        row.root_markers,
        &[
            "compile_commands.json",
            "compile_flags.txt",
            ".clangd",
            "CMakeLists.txt",
        ]
    );
    assert!(!row.topmost_root);
    assert!(row.hint.contains("clangd"), "hint: {:?}", row.hint);
    assert_eq!((row.settings)(), json!({}));
    assert_eq!((row.init_options)(), json!({}));

    let own = languages::cpp::row();
    assert_eq!(own.group, row.group);
    assert_eq!(own.files, row.files);
    assert_eq!(own.programs, row.programs);
    assert_eq!(own.args, row.args);
    assert_eq!(own.hint, row.hint);

    for (path, id) in [
        ("src/lib.H", "c"),
        ("src/main.c", "c"),
        ("src/main.CPP", "cpp"),
        ("include/lib.hpp", "cpp"),
    ] {
        let (found, language) =
            row_for(&rows, Path::new(path)).unwrap_or_else(|| panic!("no row for {path}"));
        assert_eq!(found.group, "cpp", "{path}");
        assert_eq!(language, id, "{path}");
    }
}

#[test]
#[ignore = "needs a C and C++ language server; run cargo xtask lsp cpp"]
fn cpp_sample() {
    let row = cpp_row_from_table();
    let path_var = env::var_os("PATH").unwrap_or_default();
    let pathext = env::var_os("PATHEXT");
    let program = find_program(&row, &path_var, pathext.as_deref()).unwrap_or_else(|| {
        panic!(
            "no C and C++ language server on the PATH; install `{}` with the system's package manager or run cargo xtask lsp --install cpp",
            row.hint
        )
    });

    let tmp = TempDir::new().unwrap();
    let project = copy_sample(tmp.path());
    let main = project.join("main.cpp");
    let header = project.join("lib.h");
    let call = Position {
        line: 3,
        character: 3,
    };

    let outcome = sample::check(&row, &program, &project, &main, Some(call))
        .unwrap_or_else(|e| panic!("sample check with {}: {e}", program.display()));

    assert!(
        outcome
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error && d.range.start.line == 3),
        "no error on line 3 of main.cpp: {:?}\n{}",
        outcome.diagnostics,
        outcome.output
    );
    assert!(
        outcome.definition.iter().any(|loc| {
            let path = url::Url::parse(&loc.uri)
                .ok()
                .and_then(|u| u.to_file_path().ok());
            path.is_some_and(|p| same_file(&p, &header)) && loc.range.start.line == 0
        }),
        "no definition in lib.h at line 0: {:?}\n{}",
        outcome.definition,
        outcome.output
    );
}
