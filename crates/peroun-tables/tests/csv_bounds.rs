use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use peroun_tables::{Table, TableError};

const BOUNDED_CHILD: &str = "PEROUN_TABLES_CSV_BOUNDED_CHILD";
const FILE_TOO_LARGE: &str = "This file is too large to show here";

fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

fn short_rows(count: usize) -> String {
    (0..count).map(|i| format!("{i},{}\n", i * 2)).collect()
}

// On Linux the body runs in a child limited to 1 GiB of address space.
fn bounded(name: &str, body: fn()) {
    let started = Instant::now();
    if cfg!(target_os = "linux") && std::env::var_os(BOUNDED_CHILD).is_none() {
        let out = Command::new("sh")
            .arg("-c")
            .arg(r#"ulimit -v 1048576 && exec "$0" "$1" --exact --nocapture --test-threads=1"#)
            .arg(std::env::current_exe().unwrap())
            .arg(name)
            .env(BOUNDED_CHILD, "1")
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            out.status.success(),
            "{name} failed under the limit:\n{stdout}\n{stderr}"
        );
        assert!(
            stdout.contains("1 passed"),
            "{name} did not run:\n{stdout}\n{stderr}"
        );
    } else {
        body();
    }
    let elapsed = started.elapsed();
    assert!(elapsed < Duration::from_secs(10), "{name} took {elapsed:?}");
}

#[test]
fn a_line_of_a_million_commas_is_refused() {
    bounded("a_line_of_a_million_commas_is_refused", || {
        let dir = tempfile::tempdir().unwrap();
        let mut text = ",".repeat(1_000_000);
        text.push('\n');
        text.push_str(&short_rows(300));
        let path = write(dir.path(), "wide.csv", text.as_bytes());
        match Table::open(&path) {
            Err(TableError::TooLarge(message)) => assert_eq!(message, FILE_TOO_LARGE),
            Err(other) => panic!("expected TooLarge, got {other:?}"),
            Ok(_) => panic!("the file opened"),
        }
    });
}

#[test]
fn wide_rows_inside_the_column_bound_page_whole() {
    bounded("wide_rows_inside_the_column_bound_page_whole", || {
        let dir = tempfile::tempdir().unwrap();
        let wide = format!("x{}\n", ",".repeat(16_000));
        let text = wide.repeat(400);
        let path = write(dir.path(), "wide.csv", text.as_bytes());
        let mut table = Table::open(&path).unwrap();
        table.wait_counted();
        assert_eq!(table.info().columns.len(), 16_001);
        assert_eq!(table.info().rows, 400);
        let mut seen = 0;
        while seen < 400 {
            let page = table.rows(seen, 500).unwrap();
            assert!(!page.is_empty(), "no rows at {seen}");
            for row in &page {
                assert_eq!(row.len(), 16_001);
                assert_eq!(row[0].as_deref(), Some("x"));
            }
            seen += page.len() as u64;
        }
        assert_eq!(seen, 400);
        assert!(table.rows(400, 10).unwrap().is_empty());
    });
}

#[test]
fn a_count_stopped_by_a_bad_row_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let mut text = short_rows(1000);
    text.push_str(&",".repeat(20_000));
    text.push('\n');
    let path = write(dir.path(), "late.csv", text.as_bytes());
    let mut table = Table::open(&path).unwrap();
    table.wait_counted();
    let info = table.info();
    assert!(!info.counting);
    assert_eq!(info.rows, 1000);
    assert!(
        info.note
            .as_deref()
            .is_some_and(|note| note.contains("Counting stopped")),
        "note: {:?}",
        info.note
    );
    assert_eq!(table.rows(999, 1).unwrap().len(), 1);
    assert_eq!(
        table.rows(1000, 10),
        Err(TableError::TooLarge(FILE_TOO_LARGE))
    );
}
