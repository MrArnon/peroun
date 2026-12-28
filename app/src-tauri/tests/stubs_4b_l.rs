use std::time::Instant;

use peroun_lib::DropLog;
use peroun_lib::viewer::NOT_AVAILABLE;
use peroun_lib::viewer::access::ViewerState;
use peroun_lib::viewer::dropped::open_dropped_with;

#[test]
fn lane_l_stubs_answer_not_available() {
    let tmp = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(tmp.path()).unwrap();
    let file = root.join("fake-dropped.txt");
    std::fs::write(&file, "fake dropped text\n").unwrap();
    let viewer = ViewerState::default();
    let drops = DropLog::default();
    let now = Instant::now();

    let answer = open_dropped_with(&viewer, &drops, std::slice::from_ref(&file), now);
    assert_eq!(answer.err().as_deref(), Some(NOT_AVAILABLE));

    drops.record(vec![file.clone()], now);
    let answer = open_dropped_with(&viewer, &drops, std::slice::from_ref(&file), now);
    assert_eq!(answer.err().as_deref(), Some(NOT_AVAILABLE));
    drops
        .claim(std::slice::from_ref(&file), now)
        .expect("the stub claims nothing");
}
