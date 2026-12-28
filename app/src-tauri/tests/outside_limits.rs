use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use peroun_lib::outside::paths_from_args;
#[cfg(unix)]
use peroun_lib::outside::{OutsideLog, open_outside_with};
#[cfg(unix)]
use peroun_lib::viewer::access::ViewerState;

fn base() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let real = fs::canonicalize(tmp.path()).unwrap();
    let text = real.to_string_lossy().into_owned();
    let plain = text.strip_prefix(r"\\?\").map_or(real, PathBuf::from);
    (tmp, plain)
}

#[cfg(unix)]
fn record(log: &OutsideLog, args: &[OsString], cwd: &std::path::Path) -> Vec<PathBuf> {
    log.record(paths_from_args(args, cwd));
    log.take().0
}

// The limit holds for the path as resolved against the launch folder, not the argument alone.
#[cfg(windows)]
#[test]
fn a_relative_argument_counts_the_launch_folder() {
    use peroun_lib::outside::OUTSIDE_PATH_MAX;

    let (_tmp, base) = base();
    let mut launch = base.clone();
    while launch.as_os_str().len() < OUTSIDE_PATH_MAX - 200 {
        launch.push("d".repeat(150));
    }
    fs::create_dir_all(&launch).unwrap();
    let room = OUTSIDE_PATH_MAX - launch.as_os_str().len() - 1;
    let kept = format!("{}.txt", "k".repeat(room - 4));
    let over = format!("{}.txt", "o".repeat(room - 3));
    for name in [&kept, &over] {
        fs::write(launch.join(name), "fake text").unwrap();
    }
    assert_eq!(launch.join(&kept).as_os_str().len(), OUTSIDE_PATH_MAX);
    let got = paths_from_args(&[OsString::from(&over), OsString::from(&kept)], &launch);
    let names: Vec<_> = got.paths.iter().filter_map(|p| p.file_name()).collect();
    assert_eq!(names, vec![std::ffi::OsStr::new(&kept)]);
}

#[cfg(unix)]
#[test]
fn a_name_that_is_not_utf8_opens_from_its_text() {
    use std::os::unix::ffi::OsStrExt;

    let (_tmp, base) = base();
    let odd = base.join(std::ffi::OsStr::from_bytes(b"fake-\xff\xfe.txt"));
    if fs::write(&odd, "fake odd").is_err() {
        eprintln!("this file system refuses names that are not UTF-8");
        return;
    }
    let log = OutsideLog::default();
    let taken = record(&log, &[odd.clone().into_os_string()], &base);
    assert_eq!(taken.len(), 1);
    let text = taken[0].to_string_lossy().into_owned();
    let state = ViewerState::default();
    let opened = open_outside_with(&state, &log, &text).unwrap();
    assert_eq!(opened.name, odd.file_name().unwrap().to_string_lossy());
    assert!(open_outside_with(&state, &log, &text).is_err());
}
