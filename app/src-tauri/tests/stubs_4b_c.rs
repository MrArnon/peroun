use std::collections::HashMap;
use std::fs;

use peroun_git::hunks::{ChangeRef, RevertError, changes, revert_text};
use peroun_git::{DiffLine, FileDiff, Hunk};
use peroun_lib::config::types::{CodeChange, ConfigDeps, ConfigState, Consent, Written};
use peroun_lib::viewer::NOT_AVAILABLE;
use peroun_lib::viewer::access::ViewerState;
use peroun_lib::viewer::hunks::change_revert_with;
use peroun_paths::{Env, Os};

fn quiet(_: &Written) {}

struct No;

impl Consent for No {
    fn confirm_code(&self, _changes: &[CodeChange]) -> bool {
        false
    }
    fn confirm_secret(&self, _names: &[String]) -> bool {
        false
    }
    fn confirm_run(&self, _command: &str) -> bool {
        false
    }
}

fn line(op: char, text: &str, old_no: Option<u32>, new_no: Option<u32>) -> DiffLine {
    DiffLine {
        op,
        text: text.to_string(),
        old_no,
        new_no,
    }
}

fn hunk() -> Hunk {
    Hunk {
        old_start: 1,
        old_lines: 3,
        new_start: 1,
        new_lines: 3,
        header: "@@ -1,3 +1,3 @@".to_string(),
        lines: vec![
            line(' ', "fake one", Some(1), Some(1)),
            line('-', "fake two", Some(2), None),
            line('+', "fake TWO", None, Some(2)),
            line(' ', "fake three", Some(3), Some(3)),
        ],
    }
}

fn host_os() -> Os {
    if cfg!(target_os = "macos") {
        Os::Macos
    } else if cfg!(windows) {
        Os::Windows
    } else {
        Os::Linux
    }
}

#[test]
fn lane_c_stubs_answer_not_available() {
    let hunk = hunk();
    assert!(changes(&hunk).is_empty(), "the stub lists no change");
    let change = ChangeRef {
        old_start: 2,
        new_start: 2,
        fingerprint: "0".repeat(64),
    };
    assert!(matches!(
        revert_text("fake one\nfake TWO\nfake three\n", &hunk, &change),
        Err(RevertError::Moved)
    ));

    let tmp = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(tmp.path()).unwrap();
    let work = root.join("fake-repo");
    fs::create_dir_all(&work).unwrap();
    fs::write(work.join("notes.txt"), "fake one\nfake TWO\nfake three\n").unwrap();
    let app = root.join("app-data");
    fs::create_dir_all(&app).unwrap();
    let env = Env {
        os: host_os(),
        home: root.join("fake-home"),
        vars: HashMap::new(),
        path: Vec::new(),
    };
    let state = ConfigState::new(app.join("config-backups"), app.join("agent-config.json"));
    let viewer = ViewerState::default();
    let known = vec![work.clone()];
    let deps = ConfigDeps {
        env: &env,
        known: &known,
        state: &state,
        viewer: &viewer,
        consent: &No,
        live: &[],
        announce: &quiet,
        now_ms: 1_800_000_000_000,
    };
    let diff = |_cwd: &str, _path: &str| -> Result<FileDiff, String> { Err("fake diff".into()) };
    let cwd = work.to_string_lossy().into_owned();
    match change_revert_with(&deps, "fake-id-1", &cwd, &change, &"0".repeat(64), &diff) {
        Err(e) => assert_eq!(e, NOT_AVAILABLE),
        Ok(outcome) => panic!("the stub reverted: {:?}", serde_json::to_value(outcome)),
    }
    assert_eq!(
        fs::read_to_string(work.join("notes.txt")).unwrap(),
        "fake one\nfake TWO\nfake three\n",
        "nothing is written"
    );
}
