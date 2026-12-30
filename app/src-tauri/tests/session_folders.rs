use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use peroun_lib::session_folders::{FolderState, SESSION_FOLDERS_MAX, session_folders_state_with};

// A local absolute path for the running system, from a POSIX-style one.
fn abs(posix: &str) -> String {
    if cfg!(windows) {
        format!("C:{}", posix.replace('/', "\\"))
    } else {
        posix.to_string()
    }
}

struct Recorder {
    seen: RefCell<Vec<PathBuf>>,
    present: Vec<String>,
}

impl Recorder {
    fn new(present: &[String]) -> Self {
        Self {
            seen: RefCell::new(Vec::new()),
            present: present.to_vec(),
        }
    }

    fn exists(&self, p: &Path) -> bool {
        self.seen.borrow_mut().push(p.to_path_buf());
        let text = p.to_string_lossy();
        self.present
            .iter()
            .any(|prefix| text.starts_with(prefix.as_str()))
    }

    fn asked(&self, cwd: &str) -> bool {
        let wanted = Path::new(cwd);
        self.seen
            .borrow()
            .iter()
            .any(|p| p == wanted || p.to_string_lossy() == cwd)
    }

    fn calls(&self) -> usize {
        self.seen.borrow().len()
    }
}

fn states(
    cwds: &[String],
    known: &[String],
    temp: &[String],
    rec: &Recorder,
) -> HashMap<String, FolderState> {
    let known: Vec<PathBuf> = known.iter().map(PathBuf::from).collect();
    let temp: Vec<PathBuf> = temp.iter().map(PathBuf::from).collect();
    let exists = |p: &Path| rec.exists(p);
    session_folders_state_with(cwds.iter().cloned(), &known, &temp, &exists)
}

#[test]
fn folder_states_are_known_temporary_gone_or_elsewhere() {
    let known = [abs("/fake-work/alpha"), abs("/fake-tmp/project")];
    let temp = [abs("/fake-tmp")];
    let rec = Recorder::new(&[abs("/fake-other"), abs("/fake-work/alpha-two")]);
    let expected = [
        (abs("/fake-work/alpha"), FolderState::Known),
        (abs("/fake-work/alpha/web"), FolderState::Known),
        (abs("/fake-work/alpha/"), FolderState::Known),
        (abs("/fake-work/alpha/./web"), FolderState::Known),
        (abs("/fake-tmp/project/src"), FolderState::Known),
        (abs("/fake-tmp"), FolderState::Temporary),
        (abs("/fake-tmp/scratch"), FolderState::Temporary),
        (abs("/fake-tmp/scratch/deeper"), FolderState::Temporary),
        (abs("/fake-work/alpha-two"), FolderState::Elsewhere),
        (abs("/fake-other/web"), FolderState::Elsewhere),
        (abs("/fake-gone/old"), FolderState::Gone),
    ];
    let cwds: Vec<String> = expected.iter().map(|(c, _)| c.clone()).collect();

    let got = states(&cwds, &known, &temp, &rec);

    assert_eq!(got.len(), expected.len(), "{got:?}");
    for (cwd, state) in &expected {
        assert_eq!(got.get(cwd), Some(state), "{cwd}");
    }
    for (cwd, state) in &expected {
        if matches!(state, FolderState::Known | FolderState::Temporary) {
            assert!(
                !rec.asked(cwd),
                "a known or temporary folder was checked: {cwd}"
            );
        }
    }
    for cwd in [abs("/fake-gone/old"), abs("/fake-other/web")] {
        assert!(rec.asked(&cwd), "a local folder was not checked: {cwd}");
    }
}

fn gone_folders(n: usize) -> Vec<String> {
    (0..n)
        .map(|i| abs(&format!("/fake-gone/folder-{i:05}")))
        .collect()
}

fn count(got: &HashMap<String, FolderState>, state: &FolderState) -> usize {
    got.values().filter(|s| *s == state).count()
}

#[test]
fn folder_states_are_capped() {
    assert_eq!(SESSION_FOLDERS_MAX, 2_000);

    let at_cap = gone_folders(2_000);
    let rec = Recorder::new(&[]);
    let got = states(&at_cap, &[], &[], &rec);
    assert_eq!(got.len(), 2_000);
    assert_eq!(count(&got, &FolderState::Gone), 2_000);
    assert!(rec.calls() <= 2_000, "{} checks", rec.calls());

    let past_cap = gone_folders(2_001);
    let rec = Recorder::new(&[]);
    let got = states(&past_cap, &[], &[], &rec);
    assert_eq!(got.len(), 2_001);
    assert_eq!(count(&got, &FolderState::Gone), 2_000);
    assert_eq!(count(&got, &FolderState::Elsewhere), 1);
    assert!(rec.calls() <= 2_000, "{} checks", rec.calls());
}

#[test]
fn remote_folders_are_never_touched() {
    let remote = [
        "//fake-server/share/project".to_string(),
        r"\\fake-server\share\project".to_string(),
        r"\\?\UNC\fake-server\share\project".to_string(),
        r"\\.\fake-device\project".to_string(),
        "/net/fake-host/project".to_string(),
    ];
    let local = abs("/fake-local/project");
    let mut cwds = remote.to_vec();
    cwds.push(local.clone());
    let rec = Recorder::new(&[]);

    let got = states(&cwds, &[], &[], &rec);

    for cwd in &remote {
        assert_eq!(got.get(cwd), Some(&FolderState::Elsewhere), "{cwd}");
        assert!(!rec.asked(cwd), "a remote folder was checked: {cwd}");
    }
    for p in rec.seen.borrow().iter() {
        let text = p.to_string_lossy();
        assert!(
            !text.contains("fake-server")
                && !text.contains("fake-device")
                && !text.contains("fake-host"),
            "a remote folder was checked: {text}"
        );
    }
    assert_eq!(got.get(&local), Some(&FolderState::Gone));
    assert!(rec.asked(&local), "the local folder was not checked");
}

#[cfg(windows)]
#[test]
fn temporary_roots_match_without_case_on_windows() {
    let temp = [
        r"C:\Users\fake-user\AppData\Local\Temp".to_string(),
        r"D:\Fake-Temp".to_string(),
    ];
    let cases = [
        r"c:\users\FAKE-USER\appdata\local\temp\scratch".to_string(),
        r"C:\USERS\fake-user\APPDATA\LOCAL\TEMP".to_string(),
        r"d:\fake-temp\peroun-e2e-fake".to_string(),
    ];
    let rec = Recorder::new(&[]);

    let got = states(&cases, &[], &temp, &rec);

    for cwd in &cases {
        assert_eq!(got.get(cwd), Some(&FolderState::Temporary), "{cwd}");
    }
    assert_eq!(rec.calls(), 0, "a temporary folder was checked");
}

#[test]
fn dots_are_read_before_matching_and_a_folder_is_answered_once() {
    let known = [abs("/fake-work/alpha")];
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut expected = vec![
        (abs("/fake-work/beta/../alpha/web"), FolderState::Known),
        (abs("/../fake-work/alpha/./api"), FolderState::Known),
        (abs("/fake-work/alpha/../beta"), FolderState::Gone),
        (abs("/fake-work/alpha/web/../../beta"), FolderState::Gone),
    ];
    #[cfg(windows)]
    expected.push((
        r"\\?\C:\fake-work\alpha\docs".to_string(),
        FolderState::Known,
    ));
    let mut cwds: Vec<String> = expected.iter().map(|(c, _)| c.clone()).collect();
    cwds.push(expected[2].0.clone());
    let rec = Recorder::new(&[]);

    let got = states(&cwds, &known, &[], &rec);

    assert_eq!(got.len(), expected.len(), "{got:?}");
    for (cwd, state) in &expected {
        assert_eq!(got.get(cwd), Some(state), "{cwd}");
    }
    assert_eq!(rec.calls(), 2, "each gone folder is checked once");
}
