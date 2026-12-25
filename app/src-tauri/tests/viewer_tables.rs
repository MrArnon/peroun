use std::path::{Path, PathBuf};

use peroun_lib::viewer::tables::{MAX_OPEN_TABLES, TableState, guarded};
use serde_json::{Value, json};

const CLOSED: &str = "This table is closed";

fn write_csv(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, body).unwrap();
    path
}

fn err<T>(answer: Result<T, String>) -> String {
    match answer {
        Ok(_) => panic!("expected an error"),
        Err(e) => e,
    }
}

fn open(state: &TableState, path: &Path) -> (String, Value) {
    let info = serde_json::to_value(state.open_with(path).unwrap()).unwrap();
    let id = info["tableId"].as_str().expect("a table id").to_string();
    (id, info)
}

#[test]
fn state_keeps_sixteen_tables() {
    assert_eq!(MAX_OPEN_TABLES, 16);
    let dir = tempfile::tempdir().unwrap();
    let state = TableState::default();
    let mut ids = Vec::new();
    for i in 0..16 {
        let path = write_csv(
            dir.path(),
            &format!("t{i}.csv"),
            &format!("name,n\nrow,{i}\n"),
        );
        let (id, _) = open(&state, &path);
        assert_eq!(id.len(), 32, "32 hex characters: {id}");
        assert!(id.chars().all(|c| c.is_ascii_hexdigit()), "{id}");
        assert!(!ids.contains(&id), "ids are distinct");
        ids.push(id);
    }
    for id in &ids {
        state.status_with(id).unwrap();
    }
    state.rows_with(&ids[0], 0, 10).unwrap();

    let extra = write_csv(dir.path(), "t16.csv", "name,n\nrow,16\n");
    let (newest, _) = open(&state, &extra);
    assert_eq!(
        err(state.status_with(&ids[1])),
        CLOSED,
        "the least recently used closes"
    );
    state
        .status_with(&ids[0])
        .expect("a table in use stays open");
    state.status_with(&newest).unwrap();
    for id in &ids[2..] {
        state.status_with(id).unwrap();
    }

    state.close_with(&newest);
    assert_eq!(err(state.status_with(&newest)), CLOSED);
    assert_eq!(
        err(state.rows_with("0123456789abcdef0123456789abcdef", 0, 1)),
        CLOSED
    );
}

#[test]
fn a_panicking_reader_answers_the_fixed_error() {
    assert_eq!(
        err(guarded::<()>(|| panic!("x"))),
        "The file could not be read"
    );
    assert_eq!(guarded(|| Ok(7)), Ok(7));
    assert_eq!(
        guarded::<()>(|| Err("kept".to_string())),
        Err("kept".to_string())
    );
}

#[test]
fn page_limit_is_clamped() {
    let dir = tempfile::tempdir().unwrap();
    let mut body = String::from("name,n\n");
    for i in 0..1_200 {
        body.push_str(&format!("row {i},{i}\n"));
    }
    let state = TableState::default();
    let (id, _) = open(&state, &write_csv(dir.path(), "big.csv", &body));
    let page = serde_json::to_value(state.rows_with(&id, 0, 10_000).unwrap()).unwrap();
    let rows = page["rows"].as_array().unwrap();
    assert!(rows.len() <= 500, "{} rows", rows.len());
    assert_eq!(rows.len(), 500);
    assert_eq!(page["offset"], 0);
    assert_eq!(rows[0], json!(["row 0", "0"]));
}

#[test]
fn table_dto_shapes() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_csv(
        dir.path(),
        "shapes.csv",
        "name,amount\nfig,3\npear,1\nplum,2\n",
    );
    let state = TableState::default();
    let (id, info) = open(&state, &path);

    assert_eq!(info["format"], "csv");
    assert_eq!(info["delimiter"], ",");
    assert_eq!(info["sort"], Value::Null);
    assert_eq!(info["header"], true);
    assert_eq!(info["sheet"], 0);
    let columns = info["columns"].as_array().unwrap();
    assert_eq!(columns.len(), 2);
    assert_eq!(columns[0]["name"], "name");
    assert_eq!(columns[1]["name"], "amount");
    for c in columns {
        let kind = c["type"].as_str().expect("a column type");
        assert!(
            ["text", "number", "date", "bool", "mixed"].contains(&kind),
            "{kind}"
        );
    }
    assert_eq!(columns[0]["type"], "text");
    assert_eq!(columns[1]["type"], "number");

    let sorted = serde_json::to_value(state.sort_with(&id, Some(1), true).unwrap()).unwrap();
    assert_eq!(sorted["sort"], json!({ "column": 1, "descending": true }));
    assert_eq!(sorted["tableId"], id.as_str());
    let status = serde_json::to_value(state.status_with(&id).unwrap()).unwrap();
    assert_eq!(status["sort"], json!({ "column": 1, "descending": true }));
    let page = serde_json::to_value(state.rows_with(&id, 0, 10).unwrap()).unwrap();
    assert_eq!(
        page["rows"],
        json!([["fig", "3"], ["plum", "2"], ["pear", "1"]])
    );
}
