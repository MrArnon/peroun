#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use peroun_tables::{Table, TableError};

fn canonical(dir: &tempfile::TempDir) -> PathBuf {
    dir.path().canonicalize().unwrap()
}

fn csv(path: &Path) {
    let rows: String = (0..2_000).map(|n| format!("fake,{n}\n")).collect();
    std::fs::write(path, format!("name,n\n{rows}")).unwrap();
}

fn fifo_in_place_of(path: &Path) {
    std::fs::remove_file(path).unwrap();
    let made = std::process::Command::new("mkfifo")
        .arg(path)
        .status()
        .unwrap();
    assert!(made.success());
}

/// Runs `f` on a thread and answers what it answered, failing if it does not end within 10 s.
fn soon<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    let (send, receive) = mpsc::channel();
    thread::spawn(move || send.send(f()).unwrap());
    receive
        .recv_timeout(Duration::from_secs(10))
        .expect("the read waited on the file")
}

#[test]
fn a_csv_moved_outside_its_root_is_not_read_again() {
    let (dir, outside) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (root, path) = (canonical(&dir), canonical(&dir).join("rows.csv"));
    csv(&path);
    let mut table = Table::open_in(&path, &root).unwrap();
    table.wait_counted();
    assert_eq!(table.rows(1_000, 1).unwrap().len(), 1);

    let elsewhere = canonical(&outside).join("other.csv");
    csv(&elsewhere);
    std::fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &path).unwrap();
    assert_eq!(table.rows(1_500, 1), Err(TableError::Unreadable));
    assert!(Table::open_in(&path, &root).is_err());
}

#[test]
fn a_csv_swapped_for_a_fifo_does_not_block_a_read() {
    let dir = tempfile::tempdir().unwrap();
    let (root, path) = (canonical(&dir), canonical(&dir).join("rows.csv"));
    csv(&path);
    let mut table = Table::open_in(&path, &root).unwrap();
    table.wait_counted();
    fifo_in_place_of(&path);
    let read = soon(move || table.rows(1_500, 1));
    assert_eq!(read, Err(TableError::Unreadable));
}

#[test]
fn a_fifo_never_blocks_an_open() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["fifo.csv", "fifo.xlsx", "fifo.parquet", "fifo.bin"] {
        let path = canonical(&dir).join(name);
        std::fs::write(&path, b"fake").unwrap();
        fifo_in_place_of(&path);
        let opened = soon(move || Table::open(&path).map(drop));
        assert!(opened.is_err(), "{name}");
    }
}

#[cfg(feature = "parquet")]
#[test]
fn a_parquet_table_reads_the_file_it_opened() {
    use std::fs::File;
    use std::sync::Arc;

    use parquet::data_type::Int32Type;
    use parquet::file::properties::WriterProperties;
    use parquet::file::writer::SerializedFileWriter;
    use parquet::schema::parser::parse_message_type;

    let dir = tempfile::tempdir().unwrap();
    let (root, path) = (canonical(&dir), canonical(&dir).join("n.parquet"));
    let schema = Arc::new(parse_message_type("message t { REQUIRED INT32 n; }").unwrap());
    let props = Arc::new(WriterProperties::builder().build());
    let mut writer =
        SerializedFileWriter::new(File::create(&path).unwrap(), schema, props).unwrap();
    for n in 0..2 {
        let mut group = writer.next_row_group().unwrap();
        let mut column = group.next_column().unwrap().unwrap();
        column
            .typed::<Int32Type>()
            .write_batch(&[n], None, None)
            .unwrap();
        column.close().unwrap();
        group.close().unwrap();
    }
    writer.close().unwrap();

    let mut table = Table::open_in(&path, &root).unwrap();
    fifo_in_place_of(&path);
    let rows = soon(move || table.rows(0, 2));
    assert_eq!(rows.unwrap().len(), 2);
}
