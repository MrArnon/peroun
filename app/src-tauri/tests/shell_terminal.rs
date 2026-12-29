use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use peroun_lib::shell::shell_spec;
use peroun_paths::{Env, Os, user_shell};
use tempfile::TempDir;

const NOT_KNOWN: &str = "Not a folder Peroun knows";

struct Folders {
    _root: TempDir,
    repo: PathBuf,
    home: PathBuf,
}

impl Folders {
    fn new() -> Folders {
        let root = tempfile::tempdir().unwrap();
        let repo = root.path().join("demo-repo");
        let home = root.path().join("fake-home");
        fs::create_dir_all(&repo).unwrap();
        fs::create_dir_all(&home).unwrap();
        Folders {
            _root: root,
            repo,
            home,
        }
    }

    fn env(&self) -> Env {
        let mut vars = HashMap::new();
        if cfg!(unix) {
            vars.insert("SHELL".to_string(), "/bin/sh".to_string());
        }
        vars.insert(
            "PEROUN_FAKE_PROFILE_TOKEN".to_string(),
            "fake-token-value".to_string(),
        );
        Env {
            os: host_os(),
            home: self.home.clone(),
            vars,
            path: Vec::new(),
        }
    }

    fn known(&self) -> Vec<PathBuf> {
        vec![self.repo.clone()]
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

fn canon(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap()
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

#[test]
fn spec_for_a_known_folder() {
    let f = Folders::new();
    let env = f.env();
    let (spec, title) = shell_spec(&env, Some(&text(&f.repo)), &f.known(), 100, 30).unwrap();
    assert_eq!(spec.cwd, canon(&f.repo));
    assert_eq!(title, "Terminal — demo-repo");
    assert_eq!((spec.cols, spec.rows), (100, 30));

    let expected = user_shell(&env, |p: &Path| p.is_file(), is_executable);
    assert_eq!(spec.program, expected.program);
    assert_eq!(spec.args, expected.args);
    if cfg!(unix) {
        assert_eq!(spec.program, PathBuf::from("/bin/sh"));
        assert!(spec.args.is_empty(), "{:?}", spec.args);
    }
}

#[test]
fn unknown_folder_is_refused() {
    let f = Folders::new();
    let other = tempfile::tempdir().unwrap();
    let err = shell_spec(&f.env(), Some(&text(other.path())), &f.known(), 80, 24).unwrap_err();
    assert_eq!(err, NOT_KNOWN);
}

#[test]
fn no_folder_means_home() {
    let f = Folders::new();
    let (spec, title) = shell_spec(&f.env(), None, &f.known(), 80, 24).unwrap();
    assert_eq!(canon(&spec.cwd), canon(&f.home));
    assert_eq!(title, "Terminal — fake-home");
}

#[test]
fn spec_adds_no_variables() {
    let f = Folders::new();
    let env = f.env();
    let repo = text(&f.repo);
    for cwd in [Some(repo.as_str()), None] {
        let (spec, _) = shell_spec(&env, cwd, &f.known(), 80, 24).unwrap();
        assert!(spec.env.is_empty(), "cwd {cwd:?}: {:?}", spec.env);
    }
}

#[cfg(unix)]
#[test]
fn shell_starts_in_the_folder() {
    use std::thread;
    use std::time::{Duration, Instant};

    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use peroun_lib::{PtyHub, Runs};

    let f = Folders::new();
    let out = tempfile::tempdir().unwrap();
    let marker = out.path().join("pwd.txt");
    let (spec, title) = shell_spec(&f.env(), Some(&text(&f.repo)), &f.known(), 80, 24).unwrap();

    let hub = PtyHub::default();
    let id = hub.open_command(spec, title, Runs::Shell).unwrap();
    hub.resize(&id, 80, 24).unwrap();
    let script = format!("pwd > '{}'\nexit\n", text(&marker));
    hub.write(&id, &STANDARD.encode(script)).unwrap();

    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let listed = hub.list();
        let info = listed
            .iter()
            .find(|i| i.id == id)
            .expect("shell terminal not listed");
        assert_eq!(info.title.as_deref(), Some("Terminal — demo-repo"));
        assert_eq!(info.session_id, "");
        if info.exited.is_some() {
            break;
        }
        assert!(Instant::now() < deadline, "shell never exited: {listed:?}");
        thread::sleep(Duration::from_millis(20));
    }

    let printed = fs::read_to_string(&marker).unwrap();
    let expected = text(&canon(&f.repo));
    assert!(
        printed.contains(&expected),
        "{printed:?} does not hold {expected:?}"
    );
    hub.close(&id);
}
