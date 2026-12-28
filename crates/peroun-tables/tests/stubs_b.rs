use peroun_tables::{
    Column, ColumnCondition, ColumnType, FilterOp, Table, TableError, TableFilter,
};

fn filter() -> TableFilter {
    TableFilter {
        any: Some("fake".into()),
        columns: vec![ColumnCondition {
            column: 0,
            op: FilterOp::Contains,
            value: Some("fig".into()),
            value2: None,
        }],
    }
}

#[test]
fn lane_b_stubs_answer_not_available() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fake-rows.csv");
    std::fs::write(&path, "name,amount\nfig,3\npear,1\nplum,2\n").unwrap();
    let mut table = Table::open(&path).unwrap();
    table.wait_counted();
    assert_eq!(table.filter(Some(filter())), Err(TableError::Unsupported));
    assert_eq!(
        table.filter_with_limit(Some(filter()), 10),
        Err(TableError::Unsupported)
    );

    let columns = vec![
        Column {
            name: "fake_a".into(),
            kind: ColumnType::Text,
        },
        Column {
            name: "fake_b".into(),
            kind: ColumnType::Number,
        },
    ];
    let rows = vec![vec![Some("x".into()), Some("1".into())]];
    let mut empty = Table::from_rows(columns, rows, Some("fake note".into()));
    assert_eq!(empty.info().rows, 0, "the stub serves no rows");
    if let Ok(rows) = empty.rows(0, 10) {
        assert!(rows.is_empty(), "{rows:?}");
    }
}
