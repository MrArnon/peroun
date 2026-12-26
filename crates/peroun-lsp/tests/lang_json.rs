use std::io::ErrorKind;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use peroun_lsp::languages::{json as json_lang, rows};
use peroun_lsp::sample;
use peroun_lsp::table::{Row, find_program, row_for};
use peroun_lsp::types::Severity;
use serde_json::json;

fn sample_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/editor/lsp/json")
        .canonicalize()
        .expect("the json sample exists")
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

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("peroun-lang-json-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir.canonicalize().unwrap())
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn json_row() {
    let row = json_lang::row();
    assert_eq!(row.group, "json");
    assert_eq!(row.name, "JSON");
    assert_eq!(row.files, &[("json", "json"), ("jsonc", "jsonc")]);
    assert_eq!(row.programs, &["vscode-json-language-server"]);
    assert_eq!(row.args, &["--stdio"]);
    assert_eq!(row.root_markers, &["package.json"]);
    assert!(!row.topmost_root);
    assert_eq!(row.hint, "npm install -g vscode-langservers-extracted");

    let settings = (row.settings)();
    assert_eq!(
        settings,
        json!({ "json": { "schemas": [], "validate": { "enable": true } } })
    );
    assert_eq!(settings["json"]["schemas"], json!([]));

    let init = (row.init_options)();
    assert_eq!(
        init,
        json!({ "provideFormatter": false, "handledSchemaProtocols": ["file"] })
    );
    assert_eq!(init["handledSchemaProtocols"], json!(["file"]));

    assert_eq!(position_of("json"), position_of("python") + 4);

    let all = rows();
    let (found, id) = row_for(&all, Path::new("config/settings.jsonc")).expect("a row for .jsonc");
    assert_eq!(found.group, "json");
    assert_eq!(id, "jsonc");
}

#[test]
#[ignore = "needs a JSON language server; run cargo xtask lsp json"]
fn json_sample() {
    let row = json_lang::row();
    let program = program_for(&row);
    let project = sample_dir();
    let outcome = sample::check(&row, &program, &project, &project.join("data.json"), None)
        .unwrap_or_else(|e| panic!("sample check failed: {e}"));
    assert!(
        outcome
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error && d.range.start.line == 2),
        "an error on line 2 of data.json: {:?}\n{}",
        outcome.diagnostics,
        outcome.output
    );
    assert!(
        outcome.definition.is_empty(),
        "no definition asked: {:?}",
        outcome.definition
    );

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let copy = TempDir::new();
    std::fs::copy(project.join("data.json"), copy.0.join("data.json")).unwrap();
    let remote = format!(
        "{{\n  \"$schema\": \"http://127.0.0.1:{port}/s.json\",\n  \"name\": \"fake-remote\",\n  \"items\": [1, 2],\n}}\n"
    );
    std::fs::write(copy.0.join("remote.json"), remote).unwrap();

    let outcome = sample::check(&row, &program, &copy.0, &copy.0.join("remote.json"), None)
        .unwrap_or_else(|e| panic!("sample check on remote.json failed: {e}"));
    assert!(
        !outcome.diagnostics.is_empty(),
        "remote.json's diagnostics arrived\n{}",
        outcome.output
    );
    match listener.accept() {
        Err(e) if e.kind() == ErrorKind::WouldBlock => {}
        Ok((_, from)) => panic!("the remote $schema was fetched from {from}"),
        Err(e) => panic!("the listener failed: {e}"),
    }
}
