use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use peroun_agents::resolve::{Launch, Resolved, resolve};
use peroun_agents::settings::{AgentSettings, canonical};
use peroun_lib::agents::settings as cmd;
use peroun_lib::agents::{AgentConsent, AgentsState};

struct Fake {
    pick: Option<PathBuf>,
    started: Mutex<Vec<(PathBuf, PathBuf)>>,
    wait: std::time::Duration,
}

impl Fake {
    fn new(pick: Option<PathBuf>) -> Self {
        Fake {
            pick,
            started: Mutex::new(Vec::new()),
            wait: std::time::Duration::ZERO,
        }
    }

    fn started(&self) -> Vec<(PathBuf, PathBuf)> {
        self.started.lock().unwrap().clone()
    }
}

impl AgentConsent for Fake {
    fn ask_start(&self, _command: &str, program: &Path, launch: &Path) -> bool {
        self.started
            .lock()
            .unwrap()
            .push((program.to_path_buf(), launch.to_path_buf()));
        std::thread::sleep(self.wait);
        true
    }

    fn ask_add(&self, _command_line: &str, _editing: bool, _secret_warning: bool) -> bool {
        true
    }

    fn pick_program(&self) -> Option<PathBuf> {
        self.pick.clone()
    }
}

fn root() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let root = canonical(tmp.path()).unwrap();
    (tmp, root)
}

fn program(dir: &Path, name: &str) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    let path = dir.join(if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    });
    fs::write(&path, b"#!/bin/sh\nexit 0\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    path
}

fn state(folder: &Path) -> AgentsState {
    AgentsState {
        folder: folder.to_path_buf(),
        settings: Mutex::new(AgentSettings::default()),
        notice: Mutex::new(None),
    }
}

fn launch_of(resolved: Resolved) -> Launch {
    match resolved {
        Resolved::Ready(launch) | Resolved::NeedsConsent(launch) => launch,
        other => panic!("not a launch: {other:?}"),
    }
}

#[cfg(unix)]
#[test]
fn picked_links_are_kept_as_picked_and_consent_follows_their_target() {
    let (_tmp, root) = root();
    let config = root.join("config");
    let first = program(&root.join("cellar/1.0"), "fake-acp");
    let link = root.join("bin/fake-acp");
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&first, &link).unwrap();
    let st = state(&config);
    let none = std::ffi::OsStr::new("");

    let fake = Fake::new(Some(link.clone()));
    let kept = cmd::pick_program(&st, &fake, "gemini").unwrap();
    assert_eq!(kept, Some(link.to_string_lossy().into_owned()));
    let info = cmd::add_custom(&st, &fake, "Fake".into(), vec![], none, None)
        .unwrap()
        .unwrap();
    {
        let s = st.settings.lock().unwrap();
        assert_eq!(s.chosen.get("gemini"), Some(&link));
        assert_eq!(s.custom[0].program, link);
    }
    let launch = launch_of(resolve(&st.settings.lock().unwrap(), &info.id, none, None));
    assert_eq!(launch.program, link);
    cmd::ensure_consent(&st, &launch, &fake).unwrap();
    assert_eq!(fake.started(), vec![(first.clone(), link.clone())]);

    // An upgrade removes the old target and points the link at the new one.
    let second = program(&root.join("cellar/2.0"), "fake-acp");
    fs::remove_file(&link).unwrap();
    fs::remove_file(&first).unwrap();
    std::os::unix::fs::symlink(&second, &link).unwrap();
    let s = st.settings.lock().unwrap().clone();
    assert!(
        matches!(resolve(&s, &info.id, none, None), Resolved::NeedsConsent(l) if l.program == link)
    );
    let row = launch_of(resolve(&s, "gemini", none, None));
    assert_eq!(row.program, link);
}
