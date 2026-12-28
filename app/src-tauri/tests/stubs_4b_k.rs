use std::ffi::OsStr;
use std::path::Path;
use std::process::Output;
use std::sync::Arc;
use std::time::Instant;

use peroun_lib::viewer::NOT_AVAILABLE;
use peroun_lib::viewer::access::ViewerState;
use peroun_lib::viewer::isolated::{ReaderPool, ReaderSpec};
use peroun_lib::viewer::preview::{linux_command, linux_previewer, system_preview_with};

#[test]
fn lane_k_stubs_answer_not_available() {
    let tmp = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(tmp.path()).unwrap();
    let file = root.join("fake-preview.docx");
    std::fs::write(&file, b"fake document bytes").unwrap();
    let viewer = ViewerState::default();
    let (id, _granted) = viewer.admit_picked(&file).unwrap();
    let pool = ReaderPool::new(
        ReaderSpec {
            program: None,
            limits_env: None,
        },
        Arc::new(Instant::now),
    );
    assert_eq!(
        system_preview_with(&viewer, &pool, &id),
        Err(NOT_AVAILABLE.to_string())
    );
    assert_eq!(pool.live(), 0, "the stub starts no reader");

    let runs = std::cell::Cell::new(0);
    let run = |_program: &Path, _args: &[&str]| -> Option<Output> {
        runs.set(runs.get() + 1);
        None
    };
    assert_eq!(linux_previewer(OsStr::new("/fake/bin"), &run), None);
    assert_eq!(runs.get(), 0, "the stub runs nothing");
    assert_eq!(
        linux_command(
            Path::new("/fake/bin/gdbus"),
            Path::new("/fake/dir/alpha.docx")
        ),
        None
    );

    #[cfg(target_os = "linux")]
    {
        use peroun_lib::viewer::quicklook::{available, linux_gdbus, preview_command};
        assert!(!available(), "no previewer with the stub");
        assert_eq!(linux_gdbus(), None, "no check has run in a test");
        assert!(preview_command(Path::new("/fake/dir/alpha.docx")).is_none());
    }
}
