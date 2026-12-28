use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use peroun_lib::viewer::access::{Origin, ViewerState};
use peroun_lib::viewer::dropped::open_dropped_with;
use peroun_lib::viewer::limits::{DROP_AGAIN, DROP_OPEN_MAX};
use peroun_lib::viewer::read::display_path;
use peroun_lib::{DROP_TTL, DropLog, ResolvedPaths};

const REFUSED: &str = "Peroun cannot open this file here";

fn base() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let real = fs::canonicalize(tmp.path()).unwrap();
    (tmp, real)
}

fn s(p: &Path) -> String {
    p.to_str().unwrap().to_string()
}

fn file(path: &Path, text: &str) -> PathBuf {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    path.to_path_buf()
}

fn no_links() -> ResolvedPaths {
    ResolvedPaths::new(8)
}

fn not_granted(state: &ViewerState, path: &Path) {
    match state.admit(&s(path), &no_links(), &[]) {
        Ok(_) => panic!("{} was granted", path.display()),
        Err(e) => assert_eq!(e, REFUSED),
    }
}

fn numbered(dir: &Path, prefix: &str, n: usize) -> Vec<PathBuf> {
    (0..n)
        .map(|i| file(&dir.join(format!("{prefix}-{i:02}.txt")), "fake text"))
        .collect()
}

#[test]
fn only_dropped_paths_open() {
    let (_tmp, base) = base();
    let dropped = file(&base.join("drop").join("a.txt"), "fake dropped");
    let other = file(&base.join("drop").join("b.txt"), "fake other");
    let state = ViewerState::default();
    let log = DropLog::default();
    let now = Instant::now();
    log.record(vec![dropped.clone()], now);

    let err = open_dropped_with(&state, &log, std::slice::from_ref(&other), now).unwrap_err();
    assert_eq!(err, DROP_AGAIN);
    not_granted(&state, &other);

    let got = open_dropped_with(&state, &log, std::slice::from_ref(&dropped), now).unwrap();
    assert_eq!(got.opened.len(), 1);
    assert_eq!((got.folders, got.refused, got.more), (0, 0, 0));
    let opened = &got.opened[0];
    assert_eq!(opened.path, display_path(&dropped));
    assert_eq!(opened.name, "a.txt");
    assert_eq!(state.origin(&opened.id), Some(Origin::Picked));
    not_granted(&state, &other);
}

#[test]
fn a_drop_is_claimed_once() {
    let (_tmp, base) = base();
    let a = file(&base.join("a.txt"), "fake a");
    let state = ViewerState::default();
    let log = DropLog::default();
    let now = Instant::now();
    log.record(vec![a.clone()], now);

    let first = open_dropped_with(&state, &log, std::slice::from_ref(&a), now).unwrap();
    assert_eq!(first.opened.len(), 1);
    let again = open_dropped_with(&state, &log, std::slice::from_ref(&a), now).unwrap_err();
    assert_eq!(again, DROP_AGAIN);
}

#[test]
fn drops_expire() {
    let (_tmp, base) = base();
    let late = file(&base.join("late.txt"), "fake late");
    let fresh = file(&base.join("fresh.txt"), "fake fresh");
    let state = ViewerState::default();
    let log = DropLog::default();
    let now = Instant::now();
    log.record(vec![late.clone()], now);

    let after = now + DROP_TTL + Duration::from_secs(1);
    let err = open_dropped_with(&state, &log, std::slice::from_ref(&late), after).unwrap_err();
    assert_eq!(err, DROP_AGAIN);
    not_granted(&state, &late);

    let log = DropLog::default();
    log.record(vec![fresh.clone()], now);
    let within = now + DROP_TTL - Duration::from_secs(1);
    let got = open_dropped_with(&state, &log, std::slice::from_ref(&fresh), within).unwrap();
    assert_eq!(got.opened.len(), 1);
}

#[test]
fn dropped_files_are_their_own_root() {
    let (_tmp, base) = base();
    let dir = base.join("notes");
    let md = file(&dir.join("a.md"), "# Fake notes\n\n![fake](b.png)\n");
    let neighbour = file(&dir.join("b.png"), "not really a png");
    file(&dir.join("c.md"), "# Fake c");
    let state = ViewerState::default();
    let log = DropLog::default();
    let now = Instant::now();
    log.record(vec![md.clone()], now);

    let got = open_dropped_with(&state, &log, std::slice::from_ref(&md), now).unwrap();
    let id = got.opened[0].id.clone();
    for rel in ["b.png", "./c.md"] {
        match state.admit_relative(&id, rel) {
            Ok(_) => panic!("{rel} beside a dropped file was granted"),
            Err(e) => assert_eq!(e, REFUSED, "{rel}"),
        }
    }
    not_granted(&state, &neighbour);
}

#[test]
fn folders_are_counted_not_opened() {
    let (_tmp, base) = base();
    let a = file(&base.join("a.txt"), "fake a");
    let folder = base.join("folder");
    file(&folder.join("inside.txt"), "fake inside");
    let missing = base.join("missing.txt");
    let state = ViewerState::default();
    let log = DropLog::default();
    let now = Instant::now();
    log.record(vec![a.clone(), folder.clone(), missing.clone()], now);

    let got = open_dropped_with(&state, &log, &[a.clone(), folder.clone(), missing], now).unwrap();
    assert_eq!(got.opened.len(), 1);
    assert_eq!(got.opened[0].path, display_path(&a));
    assert_eq!((got.folders, got.refused, got.more), (1, 1, 0));
    not_granted(&state, &folder.join("inside.txt"));

    let again = open_dropped_with(&state, &log, std::slice::from_ref(&folder), now).unwrap_err();
    assert_eq!(again, DROP_AGAIN);
}

#[test]
fn drop_cap_holds() {
    assert_eq!(DROP_OPEN_MAX, 10);
    let (_tmp, base) = base();
    let state = ViewerState::default();
    let log = DropLog::default();
    let now = Instant::now();

    let ten = numbered(&base.join("ten"), "ten", 10);
    log.record(ten.clone(), now);
    let got = open_dropped_with(&state, &log, &ten, now).unwrap();
    assert_eq!(got.more, 0);
    let paths: Vec<String> = got.opened.iter().map(|f| f.path.clone()).collect();
    let want: Vec<String> = ten.iter().map(|p| display_path(p)).collect();
    assert_eq!(paths, want);

    let eleven = numbered(&base.join("eleven"), "eleven", 11);
    log.record(eleven.clone(), now);
    let got = open_dropped_with(&state, &log, &eleven, now).unwrap();
    assert_eq!(got.opened.len(), 10);
    assert_eq!((got.folders, got.refused, got.more), (0, 0, 1));
    let paths: Vec<String> = got.opened.iter().map(|f| f.path.clone()).collect();
    let want: Vec<String> = eleven[..10].iter().map(|p| display_path(p)).collect();
    assert_eq!(paths, want);
    not_granted(&state, &eleven[10]);

    let last = open_dropped_with(&state, &log, &eleven[10..], now).unwrap();
    assert_eq!(last.opened.len(), 1);
    assert_eq!(last.opened[0].path, display_path(&eleven[10]));
}
