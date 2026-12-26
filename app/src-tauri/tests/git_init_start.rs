use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use peroun_lib::{
    AgentHost, AgentStartRequest, GitInitGuard, SidecarSpec, StartRequest, git_init_notice,
};
use peroun_paths::{Env, Os};
use serde_json::{Value, json};

type Events = Arc<Mutex<Vec<(String, Value)>>>;

fn find_node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join(if cfg!(windows) { "node.exe" } else { "node" }))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

fn host() -> (AgentHost, Events) {
    let events: Events = Arc::default();
    let sink = Arc::clone(&events);
    let spec = SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fake-sidecar.mjs"),
        env: vec![],
    };
    let host = AgentHost::new(spec, move |n, p| {
        sink.lock().unwrap().push((n.to_string(), p))
    })
    .with_request_timeout(Duration::from_secs(5));
    (host, events)
}

fn request(cwd: &Path) -> StartRequest {
    StartRequest {
        cwd: cwd.to_string_lossy().into_owned(),
        resume_id: None,
        permission_mode: None,
        profile_id: None,
        agent_id: None,
    }
}

#[test]
fn start_request_defaults_init_git_to_off() {
    let old: AgentStartRequest = serde_json::from_value(json!({ "cwd": "/work/a" })).unwrap();
    assert!(!old.init_git);
    assert_eq!(old.start.cwd, "/work/a");
    let new: AgentStartRequest = serde_json::from_value(json!({
        "cwd": "/work/a", "permissionMode": "plan", "initGit": true
    }))
    .unwrap();
    assert!(new.init_git);
    assert_eq!(new.start.permission_mode.as_deref(), Some("plan"));
}

#[test]
fn turned_off_leaves_the_folder_alone() {
    let tmp = tempfile::tempdir().unwrap();
    let cwd = tmp.path().to_string_lossy().into_owned();
    assert_eq!(git_init_notice(&cwd, false), None);
    assert!(!tmp.path().join(".git").exists());
}

#[test]
fn temporary_folders_and_roots_are_refused_silently() {
    let tmp = tempfile::tempdir().unwrap();
    let inner = tmp.path().join("plain");
    std::fs::create_dir(&inner).unwrap();

    assert_eq!(git_init_notice(&inner.to_string_lossy(), true), None);
    assert!(!inner.join(".git").exists());
    let root = if cfg!(windows) { "C:\\" } else { "/" };
    assert_eq!(git_init_notice(root, true), None);
}

fn env_with(os: Os, home: PathBuf, vars: &[(&str, &str)]) -> Env {
    Env {
        os,
        home,
        vars: vars
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect::<HashMap<_, _>>(),
        path: vec![],
    }
}

#[cfg(unix)]
#[test]
fn guard_refuses_home_its_ancestors_and_system_folders_but_not_projects() {
    let tmp = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let home = tmp.path().join("home");
    let project = home.join("Projects").join("x");
    std::fs::create_dir_all(&project).unwrap();
    let guard = GitInitGuard::for_env(&env_with(Os::Linux, home.clone(), &[]));

    assert!(guard.refused.contains(&home));
    assert_eq!(guard.homes, vec![home.clone()]);
    let text = |p: &Path| p.to_string_lossy().into_owned();
    assert!(guard.refuses(&text(&home)));
    assert!(guard.refuses(&text(tmp.path())));
    assert!(!guard.refuses(&text(&project)));
    for system in ["/", "/usr", "/usr/bin", "/etc", "/bin"] {
        assert!(guard.refuses(system), "{system}");
    }
}

#[test]
fn work_under_the_real_home_is_still_allowed() {
    let env = Env::current();
    let guard = GitInitGuard::for_env(&env);
    let manifest = std::fs::canonicalize(env!("CARGO_MANIFEST_DIR")).unwrap();
    let home = std::fs::canonicalize(&env.home).unwrap_or(env.home.clone());
    if manifest.starts_with(&home) && manifest != home {
        assert!(!guard.refuses(&manifest.to_string_lossy()));
    }
    assert!(guard.refuses(&env.home.to_string_lossy()));
}

#[test]
fn windows_system_folders_come_from_the_environment() {
    let env = env_with(
        Os::Windows,
        PathBuf::from(r"C:\Users\me"),
        &[
            ("windir", r"C:\Windows"),
            ("ProgramFiles", r"C:\Program Files"),
            ("ProgramData", ""),
        ],
    );
    let guard = GitInitGuard::for_env(&env);
    assert_eq!(
        guard.system,
        vec![
            PathBuf::from(r"C:\Windows"),
            PathBuf::from(r"C:\Program Files"),
            PathBuf::from(r"C:\Windows\Temp"),
        ]
    );
    assert!(guard.refused.contains(&PathBuf::from(r"C:\Users\me")));
}

#[test]
fn a_folder_inside_a_work_tree_gets_no_notice() {
    let inside = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    assert_eq!(git_init_notice(&inside.to_string_lossy(), true), None);
}

#[test]
fn the_notice_is_the_first_event_of_the_session() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host();
    let key = host
        .start_with(
            request(work.path()),
            Path::new("/opt/tools/claude"),
            None,
            || Some("Created a git repository in /work/a".to_string()),
        )
        .unwrap();

    let first = &host.history(&key).unwrap()[0];
    assert_eq!(first["event"]["kind"], "notice");
    assert_eq!(
        first["event"]["text"],
        "Created a git repository in /work/a"
    );
    let emitted = events.lock().unwrap().iter().any(|(name, p)| {
        name == "agent-event"
            && p["sessionKey"] == key.as_str()
            && p["event"]["text"] == "Created a git repository in /work/a"
    });
    assert!(emitted);
    host.shutdown();
}

#[test]
fn an_invalid_request_never_runs_the_preparation() {
    let work = tempfile::tempdir().unwrap();
    let (host, _events) = host();
    let mut req = request(work.path());
    req.permission_mode = Some("bypassPermissions".to_string());
    let ran = std::cell::Cell::new(false);
    let result = host.start_with(req, Path::new("/opt/tools/claude"), None, || {
        ran.set(true);
        None
    });
    assert!(result.is_err());
    assert!(!ran.get());
    host.shutdown();
}
