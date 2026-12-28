use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use peroun_tables::{
    ColumnCondition, ColumnType, FILTER_MAX_ROWS, FILTER_REFUSED, FILTER_TOO_MANY,
    FILTER_VALUE_MAX, FILTERS_MAX, FilterOp as F, SORT_MAX_ROWS, Table, TableError, TableFilter,
};

const SETTLE: Duration = Duration::from_secs(60);
const NONE: [u64; 0] = [];

fn write(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, body).unwrap();
    path
}

fn csv(dir: &Path, name: &str, body: &str) -> Table {
    let path = write(dir, name, body);
    let table = match Table::open(&path) {
        Ok(t) => t,
        Err(e) => panic!("{name} did not open: {e:?}"),
    };
    table.wait_counted();
    table
}

fn cond(column: usize, op: F, value: Option<&str>, value2: Option<&str>) -> ColumnCondition {
    ColumnCondition {
        column,
        op,
        value: value.map(str::to_string),
        value2: value2.map(str::to_string),
    }
}

fn by(conditions: Vec<ColumnCondition>) -> TableFilter {
    TableFilter {
        any: None,
        columns: conditions,
    }
}

fn one(column: usize, op: F, value: Option<&str>) -> TableFilter {
    by(vec![cond(column, op, value, None)])
}

fn any(text: &str) -> TableFilter {
    TableFilter {
        any: Some(text.to_string()),
        columns: Vec::new(),
    }
}

fn settle(table: &Table) {
    let started = Instant::now();
    while table.info().filtering {
        assert!(started.elapsed() < SETTLE, "the filter did not end");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn numbers(table: &mut Table) -> Vec<u64> {
    let mut out = Vec::new();
    loop {
        let page = table.row_numbers(out.len() as u64, 500).unwrap();
        if page.is_empty() {
            return out;
        }
        out.extend(page);
    }
}

fn cells(table: &mut Table, column: usize) -> Vec<String> {
    let mut out = Vec::new();
    loop {
        let page = table.rows(out.len() as u64, 500).unwrap();
        if page.is_empty() {
            return out;
        }
        out.extend(
            page.into_iter()
                .map(|r| r[column].clone().unwrap_or_default()),
        );
    }
}

/// The file's row numbers the filter keeps, in shown order, once the pass ends.
#[track_caller]
fn matches(table: &mut Table, filter: TableFilter) -> Vec<u64> {
    if let Err(e) = table.filter(Some(filter)) {
        panic!("the filter was refused: {e:?}");
    }
    settle(table);
    let found = numbers(table);
    assert_eq!(table.info().filtered, Some(found.len() as u64));
    found
}

#[track_caller]
fn refused(table: &mut Table, filter: TableFilter) {
    assert_eq!(
        table.filter(Some(filter)),
        Err(TableError::TooLarge(FILTER_REFUSED))
    );
}

const TYPED: &str = "name,n,day,ok,mix\n\
    Alpha,9,2026-01-09,true,1\n\
    beta,10,2026-01-10,FALSE,abc\n\
    Gamma Ray,-2.5,2025-12-31,True,\n\
    ,100,2026-02-01,false,2026-01-01\n\
    alphabet,,,true,x9\n\
    delta,1e1,2026-01-10,,Alpha\n";

fn typed(dir: &Path) -> Table {
    let table = csv(dir, "typed.csv", TYPED);
    let info = table.info();
    assert!(info.header);
    assert_eq!(info.rows, 6);
    let kinds: Vec<ColumnType> = info.columns.iter().map(|c| c.kind).collect();
    assert_eq!(
        kinds,
        [
            ColumnType::Text,
            ColumnType::Number,
            ColumnType::Date,
            ColumnType::Bool,
            ColumnType::Mixed
        ]
    );
    assert_eq!(info.filtered, None);
    assert!(!info.filtering);
    table
}

#[test]
fn every_operator_by_column_type() {
    let dir = tempfile::tempdir().unwrap();
    let mut t = typed(dir.path());

    assert_eq!(matches(&mut t, one(0, F::Contains, Some("ALPHA"))), [0, 4]);
    assert_eq!(matches(&mut t, one(0, F::Contains, Some("ray"))), [2]);
    assert_eq!(
        matches(&mut t, one(0, F::NotContains, Some("alpha"))),
        [1, 2, 3, 5],
        "an empty cell does not contain the text"
    );
    assert_eq!(matches(&mut t, one(0, F::Equals, Some("alpha"))), [0]);
    assert_eq!(
        matches(&mut t, one(0, F::NotEquals, Some("ALPHA"))),
        [1, 2, 3, 4, 5]
    );
    assert_eq!(
        matches(&mut t, one(0, F::StartsWith, Some(&"gamma"[..3]))),
        [2]
    );
    assert_eq!(matches(&mut t, one(0, F::StartsWith, Some("ray"))), NONE);
    assert_eq!(matches(&mut t, one(0, F::Empty, None)), [3]);
    assert_eq!(matches(&mut t, one(0, F::NotEmpty, None)), [0, 1, 2, 4, 5]);

    assert_eq!(matches(&mut t, one(1, F::Contains, Some("1"))), [1, 3, 5]);
    assert_eq!(matches(&mut t, one(1, F::Eq, Some("10"))), [1, 5]);
    assert_eq!(
        matches(&mut t, one(1, F::Ne, Some("10"))),
        [0, 2, 3],
        "an empty cell is not a number"
    );
    assert_eq!(matches(&mut t, one(1, F::Lt, Some("10"))), [0, 2]);
    assert_eq!(matches(&mut t, one(1, F::Le, Some("10"))), [0, 1, 2, 5]);
    assert_eq!(matches(&mut t, one(1, F::Gt, Some("10"))), [3]);
    assert_eq!(matches(&mut t, one(1, F::Ge, Some("10"))), [1, 3, 5]);
    assert_eq!(
        matches(&mut t, by(vec![cond(1, F::Between, Some("9"), Some("10"))])),
        [0, 1, 5]
    );
    assert_eq!(matches(&mut t, one(1, F::Empty, None)), [4]);
    assert_eq!(matches(&mut t, one(1, F::NotEmpty, None)), [0, 1, 2, 3, 5]);

    assert_eq!(
        matches(&mut t, one(2, F::StartsWith, Some("2026-01"))),
        [0, 1, 5]
    );
    assert_eq!(matches(&mut t, one(2, F::Eq, Some("2026-01-10"))), [1, 5]);
    assert_eq!(
        matches(&mut t, one(2, F::Ne, Some("2026-01-10"))),
        [0, 2, 3]
    );
    assert_eq!(matches(&mut t, one(2, F::Lt, Some("2026-01-10"))), [0, 2]);
    assert_eq!(
        matches(&mut t, one(2, F::Le, Some("2026-01-10"))),
        [0, 1, 2, 5]
    );
    assert_eq!(matches(&mut t, one(2, F::Gt, Some("2026-01-10"))), [3]);
    assert_eq!(
        matches(&mut t, one(2, F::Ge, Some("2026-01-10"))),
        [1, 3, 5]
    );
    assert_eq!(
        matches(
            &mut t,
            by(vec![cond(
                2,
                F::Between,
                Some("2025-12-31"),
                Some("2026-01-09")
            )])
        ),
        [0, 2],
        "both ends are included"
    );
    assert_eq!(
        matches(
            &mut t,
            by(vec![cond(
                2,
                F::Between,
                Some("2026-01-01"),
                Some("2026-01-10")
            )])
        ),
        [0, 1, 5]
    );
    assert_eq!(matches(&mut t, one(2, F::Empty, None)), [4]);

    assert_eq!(matches(&mut t, one(3, F::Equals, Some("TRUE"))), [0, 2, 4]);
    assert_eq!(
        matches(&mut t, one(3, F::NotEquals, Some("true"))),
        [1, 3, 5]
    );
    assert_eq!(matches(&mut t, one(3, F::Contains, Some("fal"))), [1, 3]);
    assert_eq!(matches(&mut t, one(3, F::Empty, None)), [5]);

    assert_eq!(matches(&mut t, one(4, F::Contains, Some("A"))), [1, 5]);
    assert_eq!(matches(&mut t, one(4, F::Equals, Some("1"))), [0]);
    assert_eq!(matches(&mut t, one(4, F::StartsWith, Some("X"))), [4]);
    assert_eq!(matches(&mut t, one(4, F::Empty, None)), [2]);
    assert_eq!(matches(&mut t, one(4, F::NotEmpty, None)), [0, 1, 3, 4, 5]);

    for column in [0, 4] {
        for op in [F::Eq, F::Ne, F::Lt, F::Le, F::Gt, F::Ge] {
            refused(&mut t, one(column, op, Some("1")));
        }
    }
    refused(&mut t, by(vec![cond(0, F::Between, Some("1"), Some("2"))]));
    refused(&mut t, by(vec![cond(4, F::Between, Some("1"), Some("2"))]));
}

/// 202 rows: a value that is not a number or a date sits past the 200 rows the types are read
/// from, so the columns stay `Number` and `Date`.
fn values(dir: &Path) -> Table {
    let mut body = String::from("n,d\n9,2026-01-09\n10,2026-01-10\n100,2026-01-11\n");
    for _ in 3..200 {
        body.push_str("50,2026-06-01\n");
    }
    body.push_str("n/a,n/a\n8,2026-01-08\n");
    let table = csv(dir, "values.csv", &body);
    let info = table.info();
    assert_eq!(info.rows, 202);
    assert_eq!(info.columns[0].kind, ColumnType::Number);
    assert_eq!(info.columns[1].kind, ColumnType::Date);
    table
}

#[test]
fn numbers_and_dates_compare_as_values() {
    let dir = tempfile::tempdir().unwrap();
    let mut t = values(dir.path());

    assert_eq!(
        matches(&mut t, one(0, F::Lt, Some("10"))),
        [0, 201],
        "9 < 10 and 8 < 10; n/a never matches"
    );
    assert_eq!(matches(&mut t, one(0, F::Ge, Some("100"))), [2]);
    assert_eq!(matches(&mut t, one(0, F::Ne, Some("50"))), [0, 1, 2, 201]);
    assert_eq!(matches(&mut t, one(0, F::Eq, Some("10.0"))), [1]);
    assert_eq!(matches(&mut t, one(0, F::Contains, Some("n/a"))), [200]);

    assert_eq!(matches(&mut t, one(1, F::Lt, Some("2026-01-10"))), [0, 201]);
    assert_eq!(
        matches(&mut t, one(1, F::Gt, Some("2026-01-10"))).len(),
        198
    );
    assert_eq!(
        matches(&mut t, one(1, F::Ne, Some("2026-06-01"))),
        [0, 1, 2, 201]
    );
}

#[test]
fn conditions_combine_with_and() {
    let dir = tempfile::tempdir().unwrap();
    let mut t = typed(dir.path());

    let both = by(vec![
        cond(0, F::Contains, Some("a"), None),
        cond(1, F::Ge, Some("10"), None),
    ]);
    assert_eq!(matches(&mut t, both), [1, 5]);

    let three = by(vec![
        cond(0, F::Contains, Some("a"), None),
        cond(1, F::Ge, Some("10"), None),
        cond(3, F::Equals, Some("false"), None),
    ]);
    assert_eq!(matches(&mut t, three), [1]);

    let mut with_any = by(vec![cond(1, F::Ge, Some("10"), None)]);
    with_any.any = Some("DELTA".to_string());
    assert_eq!(matches(&mut t, with_any), [5]);

    let same_column = by(vec![
        cond(1, F::Gt, Some("0"), None),
        cond(1, F::Lt, Some("50"), None),
    ]);
    assert_eq!(matches(&mut t, same_column), [0, 1, 5]);

    t.filter(None).unwrap();
    settle(&t);
    assert_eq!(t.info().filtered, None, "None clears the filter");
    assert_eq!(numbers(&mut t), [0, 1, 2, 3, 4, 5]);

    assert_eq!(matches(&mut t, one(1, F::Gt, Some("10"))), [3]);
    t.filter(Some(by(Vec::new()))).unwrap();
    settle(&t);
    assert_eq!(t.info().filtered, None, "an empty filter clears it");
    assert_eq!(numbers(&mut t), [0, 1, 2, 3, 4, 5]);
}

#[test]
fn any_cell_text_matches_any_column() {
    let dir = tempfile::tempdir().unwrap();
    let mut t = csv(
        dir.path(),
        "words.csv",
        "word,place,code\nStraße,north,k1\nStrasse,SOUTH,k2\nplain,Äpfel,k3\nother,east,STRASSE\n",
    );
    assert!(t.info().header);

    assert_eq!(
        matches(&mut t, any("strasse")),
        [1, 3],
        "simple case folding keeps ß apart from ss"
    );
    assert_eq!(matches(&mut t, any("SS")), [1, 3]);
    assert_eq!(matches(&mut t, any("ß")), [0]);
    assert_eq!(matches(&mut t, any("STRAßE")), [0]);
    assert_eq!(matches(&mut t, any("äPFEL")), [2]);
    assert_eq!(matches(&mut t, any("south")), [1]);
    assert_eq!(matches(&mut t, any("K")), [0, 1, 2]);
    assert_eq!(matches(&mut t, any("zzz")), NONE);
    assert_eq!(t.info().filtered, Some(0));
}

#[test]
fn filter_limits_hold_at_n_and_n_plus_one() {
    assert_eq!(FILTERS_MAX, 16);
    assert_eq!(FILTER_VALUE_MAX, 1024);
    assert_eq!(FILTER_REFUSED, "This filter cannot be used");
    assert_eq!(
        TableError::TooLarge(FILTER_REFUSED).message(),
        FILTER_REFUSED
    );

    let dir = tempfile::tempdir().unwrap();
    let mut t = typed(dir.path());
    let many = |n: usize| {
        by((0..n)
            .map(|_| cond(0, F::Contains, Some("a"), None))
            .collect())
    };

    assert_eq!(matches(&mut t, many(FILTERS_MAX)), [0, 1, 2, 4, 5]);
    refused(&mut t, many(FILTERS_MAX + 1));

    let at = "a".repeat(FILTER_VALUE_MAX);
    let over = "a".repeat(FILTER_VALUE_MAX + 1);
    assert_eq!(matches(&mut t, one(0, F::Contains, Some(&at))), NONE);
    refused(&mut t, one(0, F::Contains, Some(&over)));

    let wide_at = "é".repeat(FILTER_VALUE_MAX / 2);
    let wide_over = format!("{wide_at}a");
    assert_eq!(wide_at.len(), FILTER_VALUE_MAX);
    assert_eq!(matches(&mut t, one(0, F::Equals, Some(&wide_at))), NONE);
    refused(&mut t, one(0, F::Equals, Some(&wide_over)));

    let digits_at = format!("{}1000", "0".repeat(FILTER_VALUE_MAX - 4));
    let digits_over = format!("0{digits_at}");
    assert_eq!(digits_at.len(), FILTER_VALUE_MAX);
    assert_eq!(
        matches(
            &mut t,
            by(vec![cond(1, F::Between, Some("0"), Some(&digits_at))])
        ),
        [0, 1, 3, 5]
    );
    refused(
        &mut t,
        by(vec![cond(1, F::Between, Some("0"), Some(&digits_over))]),
    );

    assert_eq!(matches(&mut t, any(&at)), NONE);
    refused(&mut t, any(&over));

    refused(&mut t, one(5, F::Contains, Some("a")));
    refused(&mut t, one(usize::MAX, F::Empty, None));
    refused(&mut t, one(1, F::Between, Some("1")));
    refused(&mut t, one(0, F::Empty, Some("a")));
    refused(&mut t, one(0, F::NotEmpty, Some("a")));
    t.filter(None).unwrap();
    refused(&mut t, one(5, F::Contains, Some("a")));
    assert_eq!(t.info().filtered, None, "a refused filter starts no pass");
    assert!(!t.info().filtering);
}

fn counted(n: usize) -> String {
    let mut body = String::from("v\n");
    for i in (0..n).rev() {
        body.push_str(&format!("{i}\n"));
    }
    body
}

#[test]
fn too_many_rows_to_filter() {
    assert_eq!(FILTER_MAX_ROWS, SORT_MAX_ROWS);
    assert_eq!(FILTER_MAX_ROWS, 5_000_000);
    assert_eq!(FILTER_TOO_MANY, "Too many rows to filter");

    let dir = tempfile::tempdir().unwrap();
    let mut eleven = csv(dir.path(), "eleven.csv", &counted(11));
    assert_eq!(eleven.info().rows, 11);
    let err = eleven
        .filter_with_limit(Some(one(0, F::Lt, Some("5"))), 10)
        .unwrap_err();
    assert_eq!(err, TableError::TooLarge(FILTER_TOO_MANY));
    assert_eq!(err.message(), "Too many rows to filter");
    assert_eq!(eleven.info().filtered, None);

    let mut ten = csv(dir.path(), "ten.csv", &counted(10));
    ten.filter_with_limit(Some(one(0, F::Lt, Some("5"))), 10)
        .unwrap();
    settle(&ten);
    assert_eq!(ten.info().filtered, Some(5));
    assert_eq!(cells(&mut ten, 0), ["4", "3", "2", "1", "0"]);
    assert_eq!(numbers(&mut ten), [5, 6, 7, 8, 9]);
}

const KEPT: &str = "n,w\n5,keep\n3,drop\n4,keep\n1,keep\n2,drop\n";

fn kept() -> TableFilter {
    one(1, F::Equals, Some("KEEP"))
}

#[test]
fn sort_and_find_stay_inside_the_filter() {
    let dir = tempfile::tempdir().unwrap();
    let mut t = csv(dir.path(), "kept.csv", KEPT);

    assert_eq!(matches(&mut t, kept()), [0, 2, 3]);
    assert_eq!(cells(&mut t, 0), ["5", "4", "1"]);
    assert_eq!(
        t.find("3", None, false).unwrap(),
        None,
        "row 1 is filtered out"
    );
    assert_eq!(t.find("drop", None, false).unwrap(), None);
    assert_eq!(t.find("4", None, false).unwrap(), Some((1, 0)));
    assert_eq!(t.find("1", None, true).unwrap(), Some((2, 0)));

    t.sort(Some(0), false).unwrap();
    settle(&t);
    assert_eq!(t.info().sort, Some((0, false)));
    assert_eq!(t.info().filtered, Some(3), "a sort keeps the filter");
    assert_eq!(cells(&mut t, 0), ["1", "4", "5"]);
    assert_eq!(numbers(&mut t), [3, 2, 0]);

    let first = t.find("keep", None, false).unwrap();
    assert_eq!(first, Some((0, 1)));
    let second = t.find("keep", first, false).unwrap();
    assert_eq!(second, Some((1, 1)));
    let third = t.find("keep", second, false).unwrap();
    assert_eq!(third, Some((2, 1)));
    assert_eq!(t.find("keep", third, false).unwrap(), None);
    let last = t.find("KEEP", None, true).unwrap();
    assert_eq!(last, Some((2, 1)));
    assert_eq!(t.find("KEEP", last, true).unwrap(), Some((1, 1)));
    assert_eq!(t.find("KEEP", Some((1, 1)), true).unwrap(), Some((0, 1)));
    assert_eq!(t.find("KEEP", Some((0, 1)), true).unwrap(), None);
    assert_eq!(t.find("5", None, false).unwrap(), Some((2, 0)));
    assert_eq!(
        t.find("2", None, true).unwrap(),
        None,
        "row 4 is filtered out"
    );
    assert_eq!(t.find("o", Some((0, 1)), false).unwrap(), None);

    t.sort(Some(0), true).unwrap();
    settle(&t);
    assert_eq!(cells(&mut t, 0), ["5", "4", "1"]);
    assert_eq!(t.find("1", None, false).unwrap(), Some((2, 0)));
    assert_eq!(t.find("4", Some((2, 0)), true).unwrap(), Some((1, 0)));

    let mut sorted_first = csv(dir.path(), "sorted.csv", KEPT);
    sorted_first.sort(Some(0), false).unwrap();
    assert_eq!(matches(&mut sorted_first, kept()), [3, 2, 0]);
    assert_eq!(cells(&mut sorted_first, 0), ["1", "4", "5"]);
    assert_eq!(
        sorted_first.find("keep", Some((0, 1)), false).unwrap(),
        Some((1, 1))
    );

    sorted_first.filter(None).unwrap();
    settle(&sorted_first);
    assert_eq!(
        sorted_first.info().sort,
        Some((0, false)),
        "a clear keeps the sort"
    );
    assert_eq!(cells(&mut sorted_first, 0), ["1", "2", "3", "4", "5"]);
    assert_eq!(
        sorted_first.find("drop", None, false).unwrap(),
        Some((1, 1))
    );
}

#[test]
fn row_numbers_stay_the_files() {
    let dir = tempfile::tempdir().unwrap();
    let mut body = String::from("i,kind\n");
    for i in 0..1_000 {
        let kind = if i % 3 == 0 { "three" } else { "other" };
        body.push_str(&format!("{i},{kind}\n"));
    }
    let mut t = csv(dir.path(), "rows.csv", &body);

    let found = matches(&mut t, one(1, F::Equals, Some("three")));
    let expected: Vec<u64> = (0..1_000).filter(|i| i % 3 == 0).collect();
    assert_eq!(found, expected);
    let shown: Vec<u64> = cells(&mut t, 0)
        .iter()
        .map(|c| c.parse().unwrap())
        .collect();
    assert_eq!(shown, found, "each row's number is its row in the file");
    assert_eq!(t.row_numbers(5, 3).unwrap(), [15, 18, 21]);
    assert_eq!(t.row_numbers(334, 3).unwrap(), Vec::<u64>::new());

    t.sort(Some(0), true).unwrap();
    settle(&t);
    let sorted = numbers(&mut t);
    let reversed: Vec<u64> = expected.iter().rev().copied().collect();
    assert_eq!(sorted, reversed);
    let shown: Vec<u64> = cells(&mut t, 0)
        .iter()
        .map(|c| c.parse().unwrap())
        .collect();
    assert_eq!(shown, sorted);
    assert_eq!(t.row_numbers(0, 2).unwrap(), [999, 996]);
    let page = t.rows(1, 2).unwrap();
    assert_eq!(page[0][0].as_deref(), Some("996"));
    assert_eq!(page[1][0].as_deref(), Some("993"));
}

const BIG_ROWS: u64 = 1_000_000;

fn tag(i: u64) -> &'static str {
    match i % 1_000 {
        7 => "hit",
        500 => "other",
        _ => "miss",
    }
}

/// A 1,000,000-row CSV: 1,000 rows tagged `hit` (row 7 of each thousand), 1,000 `other`.
fn big(dir: &Path) -> PathBuf {
    let path = dir.join("big.csv");
    let mut out = BufWriter::new(File::create(&path).unwrap());
    out.write_all(b"id,tag,pad\n").unwrap();
    for i in 0..BIG_ROWS {
        writeln!(out, "{i},{},fake-padding-{i:08}", tag(i)).unwrap();
    }
    out.flush().unwrap();
    path
}

fn tagged(name: &str) -> TableFilter {
    one(1, F::Equals, Some(name))
}

#[track_caller]
fn all_tagged(page: &[Vec<Option<String>>], name: &str) {
    for row in page {
        assert_eq!(row[1].as_deref(), Some(name), "{row:?}");
    }
}

#[test]
fn filters_run_while_counting() {
    let dir = tempfile::tempdir().unwrap();
    let path = big(dir.path());
    let started = Instant::now();
    let mut t = Table::open(&path).unwrap();
    assert!(t.info().counting);
    t.filter(Some(tagged("hit"))).unwrap();
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "filter returns at once"
    );
    assert!(t.info().filtering);

    let mut seen: Vec<u64> = Vec::new();
    loop {
        assert!(started.elapsed() < SETTLE, "the filter did not end in time");
        let info = t.info();
        if let Some(found) = info.filtered {
            assert!(seen.last().is_none_or(|&last| found >= last), "rising");
            if seen.last() != Some(&found) {
                seen.push(found);
            }
        }
        if info.filtering {
            all_tagged(&t.rows(0, 10).unwrap(), "hit");
        } else if !info.counting {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(seen.len() >= 2, "the count rose while filtering: {seen:?}");

    let info = t.info();
    assert_eq!(info.rows, BIG_ROWS);
    assert_eq!(info.filtered, Some(1_000));
    let found = numbers(&mut t);
    let expected: Vec<u64> = (0..BIG_ROWS).filter(|&i| tag(i) == "hit").collect();
    assert_eq!(found, expected);
    let last = t.rows(999, 5).unwrap();
    assert_eq!(last.len(), 1);
    assert_eq!(last[0][0].as_deref(), Some("999007"));
}

#[test]
fn a_new_filter_stops_the_running_one() {
    let dir = tempfile::tempdir().unwrap();
    let path = big(dir.path());
    let started = Instant::now();
    let mut t = Table::open(&path).unwrap();
    t.wait_counted();

    t.filter(Some(tagged("hit"))).unwrap();
    t.filter(Some(tagged("other"))).unwrap();
    loop {
        assert!(started.elapsed() < SETTLE, "the filter did not end in time");
        let filtering = t.info().filtering;
        all_tagged(&t.rows(0, 50).unwrap(), "other");
        if !filtering {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(t.info().filtered, Some(1_000));
    let found = numbers(&mut t);
    assert_eq!(found.len(), 1_000);
    assert!(found.iter().all(|&i| tag(i) == "other"));
    assert_eq!(found[0], 500);

    t.filter(Some(tagged("hit"))).unwrap();
    t.filter(None).unwrap();
    settle(&t);
    assert_eq!(t.info().filtered, None, "a clear stops the pass too");
    assert_eq!(t.row_numbers(0, 3).unwrap(), [0, 1, 2]);
    let page = t.rows(7, 1).unwrap();
    assert_eq!(page[0][0].as_deref(), Some("7"));
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(
        t.info().filtered,
        None,
        "the stopped pass sets nothing later"
    );
    assert!(!t.info().filtering);
}

fn workbook(dir: &Path) -> PathBuf {
    use rust_xlsxwriter::Workbook;

    let path = dir.join("two.xlsx");
    let mut book = Workbook::new();
    let first = book.add_worksheet();
    first.set_name("First").unwrap();
    first.write_string(0, 0, "word").unwrap();
    for (row, word) in ["fig", "pear", "plum"].iter().enumerate() {
        first.write_string(row as u32 + 1, 0, *word).unwrap();
    }
    let second = book.add_worksheet();
    second.set_name("Second").unwrap();
    second.write_string(0, 0, "word").unwrap();
    for (row, word) in ["kiwi", "lime", "pear"].iter().enumerate() {
        second.write_string(row as u32 + 1, 0, *word).unwrap();
    }
    book.save(&path).unwrap();
    path
}

#[test]
fn sheet_and_header_reset_the_filter() {
    let dir = tempfile::tempdir().unwrap();

    let mut t = csv(dir.path(), "kept.csv", KEPT);
    assert_eq!(matches(&mut t, kept()), [0, 2, 3]);
    t.set_header(false).unwrap();
    t.wait_counted();
    settle(&t);
    assert_eq!(t.info().filtered, None, "a header choice clears the filter");
    assert_eq!(
        cells(&mut t, 1),
        ["w", "keep", "drop", "keep", "keep", "drop"]
    );
    assert_eq!(numbers(&mut t), [0, 1, 2, 3, 4, 5]);

    assert_eq!(matches(&mut t, one(1, F::Equals, Some("drop"))), [2, 5]);
    t.set_header(true).unwrap();
    t.wait_counted();
    settle(&t);
    assert_eq!(t.info().filtered, None);
    assert_eq!(cells(&mut t, 1), ["keep", "drop", "keep", "keep", "drop"]);

    assert_eq!(matches(&mut t, kept()), [0, 2, 3]);
    t.select_sheet(0).unwrap();
    settle(&t);
    assert_eq!(
        t.info().filtered,
        None,
        "selecting a sheet clears the filter"
    );
    assert_eq!(numbers(&mut t), [0, 1, 2, 3, 4]);

    let mut book = Table::open(&workbook(dir.path())).unwrap();
    book.wait_counted();
    assert_eq!(book.info().sheets, ["First", "Second"]);
    assert_eq!(matches(&mut book, one(0, F::StartsWith, Some("p"))), [1, 2]);
    book.select_sheet(1).unwrap();
    book.wait_counted();
    settle(&book);
    assert_eq!(book.info().sheet, 1);
    assert_eq!(book.info().filtered, None);
    assert_eq!(cells(&mut book, 0), ["kiwi", "lime", "pear"]);
    assert_eq!(matches(&mut book, one(0, F::StartsWith, Some("p"))), [2]);
}
