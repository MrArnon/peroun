use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use peroun_lib::open_with::{Chooser, OpenWithOutcome, open_with_pick_with};
use peroun_lib::outside::{Found, OutsideLog, open_outside_with, paths_from_args, paths_from_urls};
use peroun_lib::viewer::access::ViewerState;

const NOT_AVAILABLE: &str = "Not available yet";

#[test]
fn outside_stubs_record_nothing() {
    let log = OutsideLog::default();
    let found = Found {
        paths: vec![PathBuf::from("/fake/outside/a.txt")],
        folders: 1,
    };
    assert_eq!(log.record(found), 0);
    assert_eq!(log.take(), (Vec::new(), 0));
    assert!(!log.claim(Path::new("/fake/outside/a.txt")));

    let args = [
        OsString::from("/fake/outside/a.txt"),
        OsString::from("b.txt"),
    ];
    let from_args = paths_from_args(&args, Path::new("/fake/outside"));
    assert!(from_args.paths.is_empty());
    assert_eq!(from_args.folders, 0);
    let urls = [url::Url::parse("file:///fake/outside/a.txt").unwrap()];
    let from_urls = paths_from_urls(&urls);
    assert!(from_urls.paths.is_empty());
    assert_eq!(from_urls.folders, 0);

    let viewer = ViewerState::default();
    assert_eq!(
        open_outside_with(&viewer, &log, "/fake/outside/a.txt").err(),
        Some(NOT_AVAILABLE.to_string())
    );
}

struct FakeChooser {
    asked: AtomicUsize,
}

impl Chooser for FakeChooser {
    fn pick_and_open(&self, _file: &Path) -> Result<OpenWithOutcome, String> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        Ok(OpenWithOutcome::Opened)
    }
}

#[test]
fn open_with_stub_answers_not_available() {
    let chooser = FakeChooser {
        asked: AtomicUsize::new(0),
    };
    let viewer = ViewerState::default();
    for id in ["fake-viewer-id", ""] {
        assert_eq!(
            open_with_pick_with(&chooser, &viewer, id).err(),
            Some(NOT_AVAILABLE.to_string()),
            "{id:?}"
        );
    }
    assert_eq!(
        chooser.asked.load(Ordering::SeqCst),
        0,
        "the stub asks no chooser"
    );
}
