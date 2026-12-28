use std::time::{Duration, Instant};

use peroun_tables::{Column, ColumnCondition, ColumnType, FilterOp, Row, Table, TableFilter};

fn table() -> Table {
    let columns = vec![Column {
        name: "n".to_string(),
        kind: ColumnType::Number,
    }];
    let rows: Vec<Row> = (0..20_u64).map(|i| vec![Some(i.to_string())]).collect();
    Table::from_rows(columns, rows, None)
}

fn under_ten() -> TableFilter {
    TableFilter {
        any: None,
        columns: vec![ColumnCondition {
            column: 0,
            op: FilterOp::Lt,
            value: Some("10".to_string()),
            value2: None,
        }],
    }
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

#[test]
fn clearing_a_sort_ignores_the_sort_limit() {
    let mut table = table();
    table.filter(Some(under_ten())).unwrap();
    settle(&table);
    table.sort_with_limit(Some(0), true, 100).unwrap();
    table.sort_with_limit(None, false, 0).unwrap();
    assert_eq!(table.info().sort, None);
    assert_eq!(table.row_numbers(0, 3).unwrap(), vec![0, 1, 2]);
}

#[test]
fn a_refused_sheet_keeps_the_filter() {
    let mut table = table();
    table.filter(Some(under_ten())).unwrap();
    settle(&table);
    assert!(table.select_sheet(1).is_err());
    settle(&table);
    assert_eq!(table.info().filtered, Some(10));
    assert_eq!(table.rows(0, 50).unwrap().len(), 10);
}
