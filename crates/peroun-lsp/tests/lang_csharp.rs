use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use peroun_lsp::languages;
use peroun_lsp::sample;
use peroun_lsp::table::{Row, find_program, root_for, row_for};
use peroun_lsp::types::{Position, Severity};
use serde_json::json;
use tempfile::TempDir;

const SAMPLE_FILES: [&str; 3] = ["Sample.csproj", "Lib.cs", "Program.cs"];
const PRIORITY: [&str; 8] = [
    "python",
    "typescript",
    "html",
    "css",
    "json",
    "csharp",
    "rust",
    "cpp",
];
const HINT: &str = "dotnet tool install --global csharp-ls --version 0.16.0";

fn csharp_row_from_table() -> Row {
    languages::rows()
        .into_iter()
        .find(|row| row.group == "csharp")
        .expect("the language table holds no csharp row")
}

fn sample_source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/editor/lsp/csharp")
}

fn copy_sample(into: &Path) -> PathBuf {
    let project = into.join("csharp");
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
fn csharp_row() {
    let row = csharp_row_from_table();
    assert_eq!(row.name, "C#");
    assert_eq!(row.files, &[("cs", "csharp")]);
    assert_eq!(row.programs, &["csharp-ls"]);
    assert!(row.args.is_empty(), "args: {:?}", row.args);
    assert_eq!(row.root_markers, &["*.sln", "*.slnx", "*.csproj"]);
    assert!(!row.topmost_root);
    assert_eq!(row.hint, HINT);
    assert_eq!((row.settings)(), json!({}));
    assert_eq!((row.init_options)(), json!({}));

    let own = languages::csharp::row();
    assert_eq!(own.group, "csharp");
    assert_eq!(own.programs, row.programs);
    assert_eq!(own.hint, row.hint);

    let rows = languages::rows();
    let ranks: Vec<usize> = rows
        .iter()
        .filter_map(|row| PRIORITY.iter().position(|g| *g == row.group))
        .collect();
    assert!(
        ranks.windows(2).all(|w| w[0] < w[1]),
        "rows out of priority order: {:?}",
        rows.iter().map(|r| r.group).collect::<Vec<_>>()
    );
    assert_eq!(rows.iter().filter(|r| r.group == "csharp").count(), 1);

    let (found, language) =
        row_for(&rows, Path::new("src/Program.CS")).expect("no row for a .CS file");
    assert_eq!(found.group, "csharp");
    assert_eq!(language, "csharp");

    let tmp = TempDir::new().unwrap();
    let folder = tmp.path().canonicalize().unwrap();
    for (dir, marker) in [
        ("csproj", "Fake.csproj"),
        ("sln", "Fake.sln"),
        ("slnx", "Fake.slnx"),
    ] {
        let project = folder.join(dir);
        fs::create_dir_all(project.join("src")).unwrap();
        fs::write(project.join(marker), "").unwrap();
        let file = project.join("src/Program.cs");
        fs::write(&file, "").unwrap();
        assert_eq!(root_for(&row, &file, &folder), project, "marker {marker}");
    }

    let bare = folder.join("bare");
    fs::create_dir(&bare).unwrap();
    let file = bare.join("Loose.cs");
    fs::write(&file, "").unwrap();
    assert_eq!(root_for(&row, &file, &folder), folder);
}

#[test]
#[ignore = "needs a C# language server; run cargo xtask lsp csharp"]
fn csharp_sample() {
    let row = csharp_row_from_table();
    let path_var = env::var_os("PATH").unwrap_or_default();
    let pathext = env::var_os("PATHEXT");
    let program = find_program(&row, &path_var, pathext.as_deref()).unwrap_or_else(|| {
        panic!(
            "no C# language server on the PATH; install one with `{}` or run cargo xtask lsp --install csharp",
            row.hint
        )
    });

    let tmp = TempDir::new().unwrap();
    let project = copy_sample(tmp.path());
    let main = project.join("Program.cs");
    let lib = project.join("Lib.cs");
    let call = Position {
        line: 0,
        character: 4,
    };

    let outcome = sample::check(&row, &program, &project, &main, Some(call))
        .unwrap_or_else(|e| panic!("sample check with {}: {e}", program.display()));

    assert!(
        outcome
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error && d.range.start.line == 0),
        "no error on line 0 of Program.cs: {:?}\n{}",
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
        "no definition in Lib.cs at line 0: {:?}\n{}",
        outcome.definition,
        outcome.output
    );
}
