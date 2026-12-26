use std::path::Path;

use peroun_tables::{Table, TableError};

fn csv(dir: &Path, name: &str, body: &str) -> Table {
    let path = dir.join(name);
    std::fs::write(&path, body).unwrap();
    let t = match Table::open(&path) {
        Ok(t) => t,
        Err(e) => panic!("{name} did not open: {e:?}"),
    };
    t.wait_counted();
    t
}

#[cfg(feature = "parquet")]
fn parquet(dir: &Path, name: &str, nums: &[i64], words: &[Option<&str>]) -> Table {
    use std::fs::File;
    use std::sync::Arc;

    use parquet::basic::Compression;
    use parquet::data_type::{ByteArray, ByteArrayType, Int64Type};
    use parquet::file::properties::WriterProperties;
    use parquet::file::writer::SerializedFileWriter;
    use parquet::schema::parser::parse_message_type;

    let path = dir.join(name);
    let schema = "message t { REQUIRED INT64 n; OPTIONAL BYTE_ARRAY w (UTF8); }";
    let schema = Arc::new(parse_message_type(schema).unwrap());
    let props = Arc::new(
        WriterProperties::builder()
            .set_compression(Compression::SNAPPY)
            .build(),
    );
    let mut writer =
        SerializedFileWriter::new(File::create(&path).unwrap(), schema, props).unwrap();
    let mut rg = writer.next_row_group().unwrap();
    let mut cw = rg.next_column().unwrap().unwrap();
    cw.typed::<Int64Type>()
        .write_batch(nums, None, None)
        .unwrap();
    cw.close().unwrap();
    let mut cw = rg.next_column().unwrap().unwrap();
    let values: Vec<ByteArray> = words
        .iter()
        .flatten()
        .map(|w| ByteArray::from(*w))
        .collect();
    let def: Vec<i16> = words.iter().map(|w| i16::from(w.is_some())).collect();
    cw.typed::<ByteArrayType>()
        .write_batch(&values, Some(&def), None)
        .unwrap();
    cw.close().unwrap();
    rg.close().unwrap();
    writer.close().unwrap();
    match Table::open(&path) {
        Ok(t) => t,
        Err(e) => panic!("{name} did not open: {e:?}"),
    }
}

fn column(t: &mut Table, c: usize) -> Vec<String> {
    let rows = t.rows(0, 500).unwrap();
    rows.into_iter()
        .map(|r| r[c].clone().unwrap_or_default())
        .collect()
}

#[test]
fn sort_numbers_dates_and_text() {
    let dir = tempfile::tempdir().unwrap();
    let mut t = csv(
        dir.path(),
        "mixed.csv",
        "n,d,t\n10,2024-03-01,b\n9,2023-12-31,A\n100,2024-01-15,a\n",
    );
    assert!(t.info().header);

    t.sort(Some(0), false).unwrap();
    assert_eq!(t.info().sort, Some((0, false)));
    assert_eq!(column(&mut t, 0), ["9", "10", "100"]);
    t.sort(Some(0), true).unwrap();
    assert_eq!(t.info().sort, Some((0, true)));
    assert_eq!(column(&mut t, 0), ["100", "10", "9"]);

    t.sort(Some(1), false).unwrap();
    assert_eq!(
        column(&mut t, 1),
        ["2023-12-31", "2024-01-15", "2024-03-01"]
    );
    t.sort(Some(1), true).unwrap();
    assert_eq!(
        column(&mut t, 1),
        ["2024-03-01", "2024-01-15", "2023-12-31"]
    );

    t.sort(Some(2), false).unwrap();
    assert_eq!(column(&mut t, 2), ["A", "a", "b"], "case-folded and stable");
    assert_eq!(column(&mut t, 0), ["9", "100", "10"], "whole rows move");
    t.sort(Some(2), true).unwrap();
    assert_eq!(
        column(&mut t, 2),
        ["b", "A", "a"],
        "ties keep the file's order"
    );

    #[cfg(feature = "parquet")]
    {
        let mut p = parquet(
            dir.path(),
            "mixed.parquet",
            &[10, 9, 100],
            &[Some("b"), Some("A"), Some("a")],
        );
        p.sort(Some(0), false).unwrap();
        assert_eq!(column(&mut p, 0), ["9", "10", "100"]);
        p.sort(Some(0), true).unwrap();
        assert_eq!(column(&mut p, 0), ["100", "10", "9"]);
        p.sort(Some(1), false).unwrap();
        assert_eq!(column(&mut p, 1), ["A", "a", "b"]);
    }
}

#[test]
fn empty_cells_sort_last() {
    let dir = tempfile::tempdir().unwrap();
    let mut t = csv(
        dir.path(),
        "gaps.csv",
        "k,s,id\n3,pear,r0\n,,r1\n1,apple,r2\n,,r3\n2,fig,r4\n",
    );
    t.sort(Some(0), false).unwrap();
    assert_eq!(column(&mut t, 2), ["r2", "r4", "r0", "r1", "r3"]);
    t.sort(Some(0), true).unwrap();
    assert_eq!(column(&mut t, 2), ["r0", "r4", "r2", "r1", "r3"]);
    t.sort(Some(1), false).unwrap();
    assert_eq!(column(&mut t, 2), ["r2", "r4", "r0", "r1", "r3"]);
    t.sort(Some(1), true).unwrap();
    assert_eq!(column(&mut t, 2), ["r0", "r4", "r2", "r1", "r3"]);

    #[cfg(feature = "parquet")]
    {
        let mut p = parquet(
            dir.path(),
            "gaps.parquet",
            &[0, 1, 2],
            &[None, Some("b"), Some("a")],
        );
        p.sort(Some(1), false).unwrap();
        assert_eq!(column(&mut p, 0), ["2", "1", "0"]);
        p.sort(Some(1), true).unwrap();
        assert_eq!(column(&mut p, 0), ["1", "2", "0"]);
    }
}

fn numbers(n: usize) -> String {
    let mut body = String::from("v\n");
    for i in (0..n).rev() {
        body.push_str(&format!("{i}\n"));
    }
    body
}

#[test]
fn sort_is_bounded() {
    let dir = tempfile::tempdir().unwrap();
    let mut eleven = csv(dir.path(), "eleven.csv", &numbers(11));
    assert_eq!(eleven.info().rows, 11);
    let err = eleven.sort_with_limit(Some(0), false, 10).unwrap_err();
    assert_eq!(err, TableError::TooManyToSort);
    assert_eq!(err.message(), "Too many rows to sort");
    assert_eq!(eleven.info().sort, None);

    let mut ten = csv(dir.path(), "ten.csv", &numbers(10));
    ten.sort_with_limit(Some(0), false, 10).unwrap();
    assert_eq!(ten.info().sort, Some((0, false)));
    assert_eq!(
        column(&mut ten, 0),
        ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"]
    );
}

#[test]
fn sort_back_to_file_order() {
    let dir = tempfile::tempdir().unwrap();
    let mut t = csv(dir.path(), "order.csv", "n,w\n2,two\n3,three\n1,one\n");
    assert_eq!(t.info().sort, None);
    t.sort(Some(0), false).unwrap();
    assert_eq!(column(&mut t, 1), ["one", "two", "three"]);
    t.sort(None, false).unwrap();
    assert_eq!(t.info().sort, None);
    assert_eq!(column(&mut t, 1), ["two", "three", "one"]);

    t.sort(Some(0), true).unwrap();
    t.set_header(false).unwrap();
    assert_eq!(t.info().sort, None, "a new header choice clears the sort");
    assert_eq!(column(&mut t, 1), ["w", "two", "three", "one"]);
}

const FRUIT: &str = "Äpfel,one\nplum,two\npear,kein äpfel\nÄPFELBAUM,three\n";

fn fruit(dir: &Path) -> Table {
    let mut t = csv(dir, "fruit.csv", FRUIT);
    t.set_header(false).unwrap();
    assert_eq!(t.info().rows, 4);
    t
}

#[test]
fn find_forwards_and_backwards() {
    let dir = tempfile::tempdir().unwrap();
    let mut t = fruit(dir.path());

    let first = t.find("ÄPF", None, false).unwrap();
    assert_eq!(first, Some((0, 0)), "the first cell is included");
    let second = t.find("ÄPF", first, false).unwrap();
    assert_eq!(second, Some((2, 1)));
    let third = t.find("ÄPF", second, false).unwrap();
    assert_eq!(third, Some((3, 0)));

    let last = t.find("äpf", None, true).unwrap();
    assert_eq!(last, Some((3, 0)), "the last cell is included");
    let back = t.find("äpf", last, true).unwrap();
    assert_eq!(back, Some((2, 1)));
    assert_eq!(t.find("äpf", back, true).unwrap(), Some((0, 0)));

    assert_eq!(t.find("PLUM", None, false).unwrap(), Some((1, 0)));
    assert_eq!(t.find("o", Some((0, 0)), false).unwrap(), Some((0, 1)));
    assert_eq!(
        t.find("o", Some((1, 1)), true).unwrap(),
        Some((0, 1)),
        "starts before `from`"
    );

    #[cfg(feature = "parquet")]
    {
        let mut p = parquet(
            dir.path(),
            "words.parquet",
            &[7, 8, 9],
            &[Some("Ärger"), None, Some("kein ärger")],
        );
        let hit = p.find("ÄRGER", None, false).unwrap();
        assert_eq!(hit, Some((0, 1)));
        assert_eq!(p.find("ÄRGER", hit, false).unwrap(), Some((2, 1)));
        assert_eq!(p.find("8", None, false).unwrap(), Some((1, 0)));
    }
}

#[test]
fn find_does_not_wrap() {
    let dir = tempfile::tempdir().unwrap();
    let mut t = fruit(dir.path());
    assert_eq!(t.find("äpf", Some((3, 0)), false).unwrap(), None);
    assert_eq!(t.find("äpf", Some((0, 0)), true).unwrap(), None);
    assert_eq!(t.find("three", Some((3, 1)), false).unwrap(), None);
    assert_eq!(t.find("", None, false).unwrap(), None);
    assert_eq!(t.find("", None, true).unwrap(), None);
    assert_eq!(t.find("", Some((1, 0)), false).unwrap(), None);
    assert_eq!(t.find("no such text", None, false).unwrap(), None);
}
