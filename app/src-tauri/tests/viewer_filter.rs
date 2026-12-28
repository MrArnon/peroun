use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use peroun_lib::viewer::tables::TableState;
use peroun_tables::TableFilter;
use serde_json::{Value, json};

const CLOSED: &str = "This table is closed";
const FRUIT: &str = "name,kind,n\nfig,fruit,3\nbean,veg,7\nberry,fruit,1\n\
    leek,veg,4\nbanana,fruit,9\nplum,fruit,2\n";

fn write_csv(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, body).unwrap();
    path
}

fn open(state: &TableState, path: &Path) -> String {
    let info = serde_json::to_value(state.open_with(path).unwrap()).unwrap();
    info["tableId"].as_str().expect("a table id").to_string()
}

fn err<T>(answer: Result<T, String>) -> String {
    match answer {
        Ok(_) => panic!("expected an error"),
        Err(e) => e,
    }
}

fn view_filter(value: Value) -> Option<TableFilter> {
    serde_json::from_value(value).expect("the view's filter shape")
}

/// `table_status` once the filter's pass has ended.
fn settled(state: &TableState, id: &str) -> Value {
    let started = Instant::now();
    loop {
        let status = serde_json::to_value(state.status_with(id).unwrap()).unwrap();
        if status["filtering"] == false && status["counting"] == false {
            return status;
        }
        assert!(started.elapsed() < Duration::from_secs(60), "{status}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn page(state: &TableState, id: &str) -> Value {
    serde_json::to_value(state.rows_with(id, 0, 100).unwrap()).unwrap()
}

fn starts_with_b() -> Value {
    json!({
        "any": null,
        "columns": [
            { "column": 0, "op": "startsWith", "value": "B", "value2": null },
            { "column": 1, "op": "equals", "value": "fruit", "value2": null }
        ]
    })
}

#[test]
fn table_filter_answers_the_filtered_count() {
    let dir = tempfile::tempdir().unwrap();
    let state = TableState::default();
    let id = open(&state, &write_csv(dir.path(), "fruit.csv", FRUIT));
    let before = settled(&state, &id);
    assert_eq!(before["filtered"], Value::Null);
    assert_eq!(before["filtering"], false);

    let info =
        serde_json::to_value(state.filter(&id, view_filter(starts_with_b())).unwrap()).unwrap();
    assert_eq!(info["tableId"], id.as_str());
    assert_eq!(info["rows"], 6);
    assert!(info["filtering"].is_boolean(), "{info}");

    let status = settled(&state, &id);
    assert_eq!(status["filtered"], 2);
    assert_eq!(status["rows"], 6, "rows stays the file's count");
    let rows = page(&state, &id);
    assert_eq!(
        rows["rows"],
        json!([["berry", "fruit", "1"], ["banana", "fruit", "9"]])
    );
    assert_eq!(rows["numbers"], json!([2, 4]));

    state.sort_with(&id, Some(2), true).unwrap();
    let rows = page(&state, &id);
    assert_eq!(
        rows["rows"],
        json!([["banana", "fruit", "9"], ["berry", "fruit", "1"]])
    );
    assert_eq!(rows["numbers"], json!([4, 2]));
    assert_eq!(settled(&state, &id)["filtered"], 2);

    let refused = state.filter(
        &id,
        view_filter(json!({
            "any": null,
            "columns": [{ "column": 0, "op": "gt", "value": "1", "value2": null }]
        })),
    );
    assert_eq!(err(refused), "This filter cannot be used");

    let cleared = serde_json::to_value(state.filter(&id, None).unwrap()).unwrap();
    assert_eq!(cleared["tableId"], id.as_str());
    let status = settled(&state, &id);
    assert_eq!(status["filtered"], Value::Null);
    assert_eq!(page(&state, &id)["numbers"], json!([4, 1, 3, 0, 5, 2]));

    let unknown = state.filter(
        "0123456789abcdef0123456789abcdef",
        view_filter(starts_with_b()),
    );
    assert_eq!(err(unknown), CLOSED);
}

#[test]
fn filters_survive_a_reload() {
    let dir = tempfile::tempdir().unwrap();
    let state = TableState::default();
    let path = write_csv(dir.path(), "fruit.csv", FRUIT);
    let first = open(&state, &path);
    state.filter(&first, view_filter(starts_with_b())).unwrap();
    let before = settled(&state, &first);
    let rows_before = page(&state, &first);
    assert_eq!(before["filtered"], 2);

    let reloaded = open(&state, &path);
    assert_eq!(
        settled(&state, &reloaded)["filtered"],
        Value::Null,
        "a fresh open has no filter until the view sends it"
    );
    state
        .filter(&reloaded, view_filter(starts_with_b()))
        .unwrap();
    let after = settled(&state, &reloaded);
    assert_eq!(after["filtered"], before["filtered"]);
    let rows_after = page(&state, &reloaded);
    assert_eq!(rows_after["rows"], rows_before["rows"]);
    assert_eq!(rows_after["numbers"], rows_before["numbers"]);
    assert_eq!(rows_after["numbers"], json!([2, 4]));
}
