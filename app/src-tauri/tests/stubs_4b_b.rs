use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::path::PathBuf;
use std::time::Duration;

use peroun_lib::viewer::NOT_AVAILABLE;
use peroun_lib::viewer::query::{
    QueryDeps, QueryToolState, pick_with, query_with, reset_with, stop_with, tool_with,
};
use peroun_lib::viewer::tables::TableState;
use peroun_tables::{ColumnCondition, FilterOp, TableError, TableFilter};
use serde_json::Value;

const TOOL_KEYS: [&str; 7] = [
    "found",
    "path",
    "version",
    "usable",
    "line",
    "chosen",
    "spreadsheet",
];

fn not_found(tool: Value) {
    assert_eq!(tool["found"], false, "{tool}");
    let keys: BTreeSet<&str> = tool
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(keys, BTreeSet::from(TOOL_KEYS), "{tool}");
}

#[test]
fn lane_b_stubs_answer_not_available() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("fake-home");
    let config = tmp.path().join("fake-config");
    let scratch = tmp.path().join("fake-scratch");
    for dir in [&home, &config, &scratch] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let login = OsStr::new("");
    let state = QueryToolState::default();
    let picked = tmp.path().join("fake-bin").join("duckdb");

    not_found(serde_json::to_value(tool_with(&state, login, None, &home)).unwrap());
    not_found(serde_json::to_value(tool_with(&state, login, Some(&picked), &home)).unwrap());
    let pick = || Some(PathBuf::from(&picked));
    not_found(serde_json::to_value(pick_with(&state, &config, login, &home, &pick)).unwrap());
    not_found(serde_json::to_value(reset_with(&state, &config, login, &home)).unwrap());

    let csv = tmp.path().join("fake-rows.csv");
    std::fs::write(&csv, "name,amount\nfig,3\npear,1\n").unwrap();
    let tables = TableState::default();
    let info = serde_json::to_value(tables.open_with(&csv).unwrap()).unwrap();
    let id = info["tableId"].as_str().unwrap().to_string();

    let filter = TableFilter {
        any: Some("fig".into()),
        columns: vec![ColumnCondition {
            column: 1,
            op: FilterOp::Gt,
            value: Some("1".into()),
            value2: None,
        }],
    };
    match tables.filter(&id, Some(filter)) {
        Err(e) => assert_eq!(e, TableError::Unsupported.message()),
        Ok(info) => panic!("the stub filtered: {:?}", serde_json::to_value(info)),
    }

    let deps = QueryDeps {
        tables: &tables,
        tool: &state,
        env: &[],
        scratch: &scratch,
        timeout: Duration::from_secs(5),
    };
    match query_with(&deps, &id, "SELECT 1") {
        Err(e) => assert_eq!(e, NOT_AVAILABLE),
        Ok(outcome) => panic!("the stub ran a query: {:?}", serde_json::to_value(outcome)),
    }
    stop_with(&deps, &id);
}
