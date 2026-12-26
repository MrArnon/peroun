use std::fs;
use std::path::{Path, PathBuf};

use peroun_lsp::languages::rows;
use peroun_lsp::sample::check;
use peroun_lsp::table::{Row, find_program, root_for, row_for};
use peroun_lsp::types::{Position, Severity};
use serde_json::json;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn sample_dir() -> PathBuf {
    repo_root().join("fixtures/editor/lsp/rust")
}

fn table_row() -> Row {
    rows()
        .into_iter()
        .find(|row| row.group == "rust")
        .expect("a rust row in languages::rows()")
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

fn pinned_channel() -> String {
    let text = fs::read_to_string(repo_root().join("rust-toolchain.toml")).unwrap();
    text.lines()
        .find_map(|line| {
            let rest = line.trim().strip_prefix("channel")?.trim_start();
            let value = rest.strip_prefix('=')?.trim();
            Some(value.trim_matches('"').to_string())
        })
        .expect("a channel in rust-toolchain.toml")
}

#[test]
fn rust_row() {
    let all = rows();
    let groups: Vec<&str> = all.iter().map(|row| row.group).collect();
    assert_eq!(
        groups.iter().filter(|g| **g == "rust").count(),
        1,
        "{groups:?}"
    );
    let at = groups.iter().position(|g| *g == "rust").unwrap();
    for earlier in ["python", "typescript", "html", "css", "json", "csharp"] {
        if let Some(i) = groups.iter().position(|g| *g == earlier) {
            assert!(i < at, "{earlier} comes before rust: {groups:?}");
        }
    }
    if let Some(i) = groups.iter().position(|g| *g == "cpp") {
        assert!(at < i, "rust comes before cpp: {groups:?}");
    }

    let row = table_row();
    assert_eq!(row.name, "Rust");
    assert_eq!(row.files, &[("rs", "rust")]);
    assert_eq!(row.programs, &["rust-analyzer"]);
    assert!(row.args.is_empty(), "{:?}", row.args);
    assert_eq!(row.root_markers, &["Cargo.toml"]);
    assert!(row.topmost_root);
    assert_eq!(row.hint, "rustup component add rust-analyzer rust-src");
    assert_eq!(
        (row.settings)(),
        json!({ "rust-analyzer": { "checkOnSave": false } })
    );
    assert_eq!((row.init_options)(), json!({ "checkOnSave": false }));

    for name in ["src/main.rs", "SRC/LIB.RS"] {
        let (found, language) = row_for(&all, Path::new(name)).expect(name);
        assert_eq!((found.group, language), ("rust", "rust"), "{name}");
    }

    let folder = tempfile::tempdir().unwrap();
    let member = folder.path().join("fake-member");
    fs::create_dir_all(member.join("src")).unwrap();
    fs::write(folder.path().join("Cargo.toml"), "[workspace]\n").unwrap();
    fs::write(member.join("Cargo.toml"), "[package]\n").unwrap();
    let file = member.join("src").join("lib.rs");
    fs::write(&file, "").unwrap();
    assert_eq!(root_for(&row, &file, folder.path()), folder.path());
}

#[test]
#[ignore = "needs the Rust language server; run cargo xtask lsp rust"]
fn rust_sample() {
    let row = table_row();
    let path_var = std::env::var_os("PATH").unwrap_or_default();
    let pathext = std::env::var_os("PATHEXT");
    let program = find_program(&row, &path_var, pathext.as_deref())
        .unwrap_or_else(|| panic!("server not installed; install it with: {}", row.hint));

    let work = tempfile::tempdir().unwrap();
    let project = work.path().join("fake-sample");
    copy_dir(&sample_dir(), &project);
    let target = work.path().join("target");
    fs::create_dir_all(project.join(".cargo")).unwrap();
    fs::write(
        project.join(".cargo").join("config.toml"),
        format!("[build]\ntarget-dir = '{}'\n", target.display()),
    )
    .unwrap();
    fs::write(
        project.join("rust-toolchain.toml"),
        format!("[toolchain]\nchannel = \"{}\"\n", pinned_channel()),
    )
    .unwrap();
    let project = project.canonicalize().unwrap();
    let main = project.join("src").join("main.rs");

    let call = Position {
        line: 1,
        character: 17,
    };
    let outcome = check(&row, &program, &project, &main, Some(call))
        .unwrap_or_else(|e| panic!("the sample check failed: {e}"));

    assert!(
        outcome
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error && d.range.start.line == 1),
        "an error on line 1 of src/main.rs: {:?}\n{}",
        outcome.diagnostics,
        outcome.output
    );
    assert!(
        outcome
            .definition
            .iter()
            .any(|l| l.uri.ends_with("/src/lib.rs") && l.range.start.line == 0),
        "the definition in src/lib.rs at line 0: {:?}\n{}",
        outcome.definition,
        outcome.output
    );
}
