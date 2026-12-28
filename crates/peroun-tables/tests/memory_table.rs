use std::time::{Duration, Instant};

use peroun_tables::{
    Column, ColumnCondition, ColumnType, FilterOp, Format, Row, Table, TableFilter,
};

const ROWS: u64 = 10_000;
const NOTE: &str = "Fake result note: first rows only";
const WORDS: [&str; 5] = ["apple", "Banana", "cherry", "kiwi", "plum"];

fn word(i: u64) -> Option<String> {
    match i {
        42 | 7_000 => Some("Needle".to_string()),
        _ if i.is_multiple_of(97) => None,
        _ => Some(WORDS[(i % 5) as usize].to_string()),
    }
}

fn result() -> Table {
    let columns = vec![
        Column {
            name: "id".to_string(),
            kind: ColumnType::Number,
        },
        Column {
            name: "word".to_string(),
            kind: ColumnType::Text,
        },
    ];
    let rows: Vec<Row> = (0..ROWS)
        .map(|i| vec![Some(i.to_string()), word(i)])
        .collect();
    Table::from_rows(columns, rows, Some(NOTE.to_string()))
}

fn settle(table: &Table) {
    let started = Instant::now();
    while table.info().filtering {
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "the filter did not end"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn ids(page: &[Row]) -> Vec<u64> {
    page.iter()
        .map(|r| r[0].as_deref().unwrap().parse().unwrap())
        .collect()
}

fn filter(column: usize, op: FilterOp, value: &str) -> TableFilter {
    TableFilter {
        any: None,
        columns: vec![ColumnCondition {
            column,
            op,
            value: Some(value.to_string()),
            value2: None,
        }],
    }
}

#[test]
fn result_tables_page_sort_and_find() {
    let mut t = result();
    let info = t.info();
    assert_eq!(info.format, Format::Csv);
    assert_eq!(info.rows, ROWS);
    assert!(!info.counting);
    assert_eq!(info.note.as_deref(), Some(NOTE));
    assert_eq!(info.sort, None);
    assert_eq!(info.filtered, None);
    assert!(!info.filtering);
    let names: Vec<&str> = info.columns.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["id", "word"]);
    assert_eq!(info.columns[0].kind, ColumnType::Number);
    assert_eq!(info.columns[1].kind, ColumnType::Text);

    assert_eq!(ids(&t.rows(0, 3).unwrap()), [0, 1, 2]);
    assert_eq!(t.rows(0, 2_000).unwrap().len(), 500, "pages are clamped");
    assert_eq!(ids(&t.rows(9_998, 5).unwrap()), [9_998, 9_999]);
    assert!(t.rows(ROWS, 1).unwrap().is_empty());
    assert_eq!(t.rows(97, 1).unwrap()[0][1], None);
    assert_eq!(t.rows(42, 1).unwrap()[0][1].as_deref(), Some("Needle"));
    assert_eq!(t.row_numbers(0, 3).unwrap(), [0, 1, 2]);

    t.sort(Some(0), false).unwrap();
    assert_eq!(t.info().sort, Some((0, false)));
    assert_eq!(ids(&t.rows(0, 3).unwrap()), [0, 1, 2]);
    assert_eq!(
        ids(&t.rows(10, 1).unwrap()),
        [10],
        "numbers sort as numbers"
    );
    t.sort(Some(0), true).unwrap();
    assert_eq!(ids(&t.rows(0, 2).unwrap()), [9_999, 9_998]);
    assert_eq!(t.row_numbers(0, 2).unwrap(), [9_999, 9_998]);
    let near = t.find("needle", None, false).unwrap();
    assert_eq!(near, Some((2_999, 1)));
    let far = t.find("NEEDLE", near, false).unwrap();
    assert_eq!(far, Some((9_957, 1)));
    assert_eq!(t.find("needle", far, false).unwrap(), None);
    assert_eq!(t.find("needle", None, true).unwrap(), far);

    t.sort(Some(1), false).unwrap();
    assert_eq!(ids(&t.rows(0, 1).unwrap()), [5]);
    assert_eq!(
        ids(&t.rows(ROWS - 1, 1).unwrap()),
        [9_991],
        "empty cells sort last"
    );

    t.sort(None, false).unwrap();
    let first = t.find("needle", None, false).unwrap();
    assert_eq!(first, Some((42, 1)));
    assert_eq!(t.find("needle", first, false).unwrap(), Some((7_000, 1)));
    assert_eq!(t.find("needle", None, true).unwrap(), Some((7_000, 1)));
    assert_eq!(t.find("9999", None, false).unwrap(), Some((9_999, 0)));

    t.filter(Some(filter(1, FilterOp::Equals, "NEEDLE")))
        .unwrap();
    settle(&t);
    assert_eq!(t.info().filtered, Some(2));
    assert_eq!(t.row_numbers(0, 10).unwrap(), [42, 7_000]);
    assert_eq!(ids(&t.rows(0, 10).unwrap()), [42, 7_000]);
    assert_eq!(t.find("needle", None, false).unwrap(), Some((0, 1)));
    assert_eq!(t.find("needle", Some((0, 1)), false).unwrap(), Some((1, 1)));
    assert_eq!(t.find("apple", None, false).unwrap(), None);
    t.sort(Some(0), true).unwrap();
    settle(&t);
    assert_eq!(t.row_numbers(0, 10).unwrap(), [7_000, 42]);

    t.filter(Some(filter(0, FilterOp::Lt, "5"))).unwrap();
    settle(&t);
    assert_eq!(t.info().filtered, Some(5));
    assert_eq!(ids(&t.rows(0, 10).unwrap()), [4, 3, 2, 1, 0]);
    assert_eq!(t.row_numbers(0, 10).unwrap(), [4, 3, 2, 1, 0]);

    t.filter(None).unwrap();
    settle(&t);
    assert_eq!(t.info().filtered, None);
    assert_eq!(t.info().rows, ROWS);
    assert_eq!(ids(&t.rows(0, 2).unwrap()), [9_999, 9_998]);
    assert_eq!(t.info().note.as_deref(), Some(NOTE));
}
