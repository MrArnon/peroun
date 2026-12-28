#![cfg(all(unix, feature = "parquet"))]

use std::fs::{self, File};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

use nix::sys::resource::{Resource, getrlimit, setrlimit};
use peroun_tables::Table;

fn wide() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/viewers-4b/tables/wide.parquet")
}

/// The descriptors this process holds, the listing's own left out.
fn descriptors() -> Vec<i32> {
    let dir = if Path::new("/proc/self/fd").is_dir() {
        "/proc/self/fd"
    } else {
        "/dev/fd"
    };
    let mut listed: Vec<i32> = fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok())
        .collect();
    listed.sort_unstable();
    let probe = File::open("/dev/null").unwrap();
    let free = probe.as_raw_fd();
    drop(probe);
    listed.retain(|fd| *fd != free);
    listed
}

#[test]
fn parquet_reads_never_duplicate_the_handle() {
    let mut table = Table::open(&wide()).expect("the wide fixture opens");
    let info = table.info();
    assert_eq!(info.columns.len(), 40);
    assert_eq!(info.rows, 1600);

    let held = descriptors();
    let highest = *held.last().unwrap();
    let mut fillers = Vec::new();
    loop {
        let filler = File::open("/dev/null").unwrap();
        if filler.as_raw_fd() > highest {
            break;
        }
        fillers.push(filler);
    }
    let after_open = descriptors();

    let (soft, hard) = getrlimit(Resource::RLIMIT_NOFILE).unwrap();
    setrlimit(Resource::RLIMIT_NOFILE, (highest + 1) as u64, hard).unwrap();
    let mut read = Vec::new();
    let mut failed = None;
    for offset in [0u64, 400, 800, 1200, 1500] {
        match table.rows(offset, 400) {
            Ok(rows) => read.push((offset, rows.len())),
            Err(e) => {
                failed = Some((offset, e));
                break;
            }
        }
    }
    let sorted = table.sort(Some(39), true);
    let paged = table.rows(0, 400).map(|rows| rows.len());
    setrlimit(Resource::RLIMIT_NOFILE, soft, hard).unwrap();

    assert_eq!(failed, None, "a page needed a new descriptor");
    assert!(read.iter().all(|(_, n)| *n > 0), "{read:?}");
    assert_eq!(sorted, Ok(()), "sorting needed a new descriptor");
    assert!(paged.as_ref().is_ok_and(|n| *n > 0), "{paged:?}");
    assert_eq!(
        descriptors(),
        after_open,
        "the count is where it was after open"
    );
    drop(fillers);
}
