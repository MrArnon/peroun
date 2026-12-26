use std::path::Path;

use peroun_tables::{Table, TableError};

const WORDS: [&str; 7] = [
    "apple", "Banana", "cherry", "MANGO", "plum", "orange", "kiwi",
];

fn word(i: u64) -> String {
    WORDS[(i * 3 % 7) as usize].to_string()
}

fn number(i: u64) -> i64 {
    (i * 37 % 61) as i64
}

#[cfg(feature = "parquet")]
fn parquet(dir: &Path, rows: u64, per_group: u64) -> Table {
    use std::fs::File;
    use std::sync::Arc;

    use parquet::basic::Compression;
    use parquet::data_type::{ByteArray, ByteArrayType, Int64Type};
    use parquet::file::properties::WriterProperties;
    use parquet::file::writer::SerializedFileWriter;
    use parquet::schema::parser::parse_message_type;

    let path = dir.join("grouped.parquet");
    let schema = "message t { REQUIRED INT64 n; REQUIRED BYTE_ARRAY w (UTF8); }";
    let schema = Arc::new(parse_message_type(schema).unwrap());
    let props = Arc::new(
        WriterProperties::builder()
            .set_compression(Compression::SNAPPY)
            .build(),
    );
    let mut writer =
        SerializedFileWriter::new(File::create(&path).unwrap(), schema, props).unwrap();
    let mut start = 0;
    while start < rows {
        let end = (start + per_group).min(rows);
        let nums: Vec<i64> = (start..end).map(number).collect();
        let words: Vec<ByteArray> = (start..end)
            .map(|i| ByteArray::from(word(i).as_str()))
            .collect();
        let mut rg = writer.next_row_group().unwrap();
        let mut cw = rg.next_column().unwrap().unwrap();
        cw.typed::<Int64Type>()
            .write_batch(&nums, None, None)
            .unwrap();
        cw.close().unwrap();
        let mut cw = rg.next_column().unwrap().unwrap();
        cw.typed::<ByteArrayType>()
            .write_batch(&words, None, None)
            .unwrap();
        cw.close().unwrap();
        rg.close().unwrap();
        start = end;
    }
    writer.close().unwrap();
    Table::open(&path).unwrap()
}

fn csv(dir: &Path, rows: u64) -> Table {
    let path = dir.join("rows.csv");
    let mut body = String::from("n,w\n");
    for i in 0..rows {
        body.push_str(&format!("{},{}\n", number(i), word(i)));
    }
    std::fs::write(&path, body).unwrap();
    let table = Table::open(&path).unwrap();
    table.wait_counted();
    table
}

/// Every cell in the shown order, read page by page.
fn shown(table: &mut Table) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    loop {
        let page = table.rows(out.len() as u64, 500).unwrap();
        if page.is_empty() {
            return out;
        }
        out.extend(
            page.into_iter()
                .map(|r| r.into_iter().map(Option::unwrap_or_default).collect()),
        );
    }
}

fn expected(
    cells: &[Vec<String>],
    query: &str,
    from: Option<(u64, usize)>,
    back: bool,
) -> Option<(u64, usize)> {
    let all = cells
        .iter()
        .enumerate()
        .flat_map(|(r, row)| (0..row.len()).map(move |c| (r as u64, c)));
    let hit = |&(r, c): &(u64, usize)| cells[r as usize][c].to_lowercase().contains(query);
    let mut eligible: Vec<(u64, usize)> = all
        .filter(|&cell| match from {
            None => true,
            Some(f) if back => cell < f,
            Some(f) => cell > f,
        })
        .filter(hit)
        .collect();
    if back {
        eligible.pop()
    } else {
        eligible.first().copied()
    }
}

fn check_all(table: &mut Table, queries: &[&str]) {
    let cells = shown(table);
    let mut starts = vec![None, Some((cells.len() as u64 + 5, 0))];
    for r in 0..cells.len() as u64 {
        starts.extend([Some((r, 0)), Some((r, 1))]);
    }
    for query in queries {
        for &from in &starts {
            for back in [false, true] {
                assert_eq!(
                    table.find(query, from, back).unwrap(),
                    expected(&cells, query, from, back),
                    "query {query:?} from {from:?} backwards {back}"
                );
            }
        }
    }
}

#[cfg(feature = "parquet")]
#[test]
fn find_over_parquet_row_groups() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = parquet(dir.path(), 70, 16);
    check_all(&mut table, &["an", "1", "plum", "zzz"]);
}

#[test]
fn find_over_sorted_parquet_and_csv() {
    let dir = tempfile::tempdir().unwrap();
    let mut tables = vec![csv(dir.path(), 70)];
    #[cfg(feature = "parquet")]
    tables.push(parquet(dir.path(), 70, 16));
    for table in &mut tables {
        for (column, descending) in [(0, false), (1, true)] {
            table.sort(Some(column), descending).unwrap();
            check_all(table, &["an", "1", "kiwi"]);
        }
    }
}

#[test]
fn a_column_past_the_end_is_refused_and_keeps_the_sort() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = csv(dir.path(), 10);
    table.sort(Some(1), false).unwrap();
    assert_eq!(table.sort(Some(2), false), Err(TableError::Unsupported));
    assert_eq!(table.info().sort, Some((1, false)));
}

#[test]
fn a_refused_sheet_keeps_the_sort() {
    let dir = tempfile::tempdir().unwrap();
    let mut table = csv(dir.path(), 10);
    table.sort(Some(0), true).unwrap();
    assert_eq!(table.select_sheet(1), Err(TableError::Unsupported));
    assert_eq!(table.info().sort, Some((0, true)));
    table.select_sheet(0).unwrap();
    assert_eq!(table.info().sort, None);
}

/// A sorted CSV of `rows` rows with two needles, one near the start of the shown order.
fn far_matches(rows: u64) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("far.csv");
    let mut body = String::from("n,w\n");
    for i in 0..rows {
        let w = if i == 10 || i == rows - 500 {
            "Needle"
        } else {
            "x"
        };
        body.push_str(&format!("{i},{w}\n"));
    }
    std::fs::write(&path, body).unwrap();
    let mut table = Table::open(&path).unwrap();
    table.wait_counted();
    table.sort(Some(0), true).unwrap();
    let (near, far) = (Some((499, 1)), Some((rows - 11, 1)));
    assert_eq!(table.find("needle", None, false).unwrap(), near);
    assert_eq!(table.find("needle", Some((0, 0)), false).unwrap(), near);
    assert_eq!(table.find("needle", near, false).unwrap(), far);
    assert_eq!(table.find("needle", far, false).unwrap(), None);
    assert_eq!(table.find("needle", None, true).unwrap(), far);
    assert_eq!(table.find("needle", far, true).unwrap(), near);
    assert_eq!(table.find("needle", near, true).unwrap(), None);
}

#[test]
fn find_on_a_sorted_csv_reaches_far_matches() {
    far_matches(5_000);
}

#[test]
fn find_on_a_large_sorted_csv_reads_near_rows_first() {
    far_matches(260_000);
}
