use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use peroun_lib::agent::host::SIDECAR_STOP_GRACE;
use peroun_lib::{AgentHost, SidecarSpec, StartRequest};
use serde_json::Value;

const MARGIN: Duration = Duration::from_secs(1);

type Events = Arc<Mutex<Vec<(String, Value)>>>;

fn find_node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join(if cfg!(windows) { "node.exe" } else { "node" }))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

fn host(script: &str, env: Vec<(String, String)>) -> (AgentHost, Events) {
    let events: Events = Arc::default();
    let sink = Arc::clone(&events);
    let spec = SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join(script),
        env,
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

fn start(host: &AgentHost, cwd: &Path) -> Result<String, String> {
    host.start(request(cwd), Path::new("/opt/tools/claude"), None)
}

fn wait_for<T>(mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        if let Some(v) = f() {
            return Some(v);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    None
}

fn report(events: &Events, key: &str) -> Value {
    let text = wait_for(|| {
        events.lock().unwrap().iter().find_map(|(_, p)| {
            (p["sessionKey"] == key && p["event"]["kind"] == "notice")
                .then(|| p["event"]["text"].as_str().unwrap().to_string())
        })
    })
    .expect("no report notice");
    serde_json::from_str(&text).unwrap()
}

#[test]
fn invalid_resume_id_and_cwd_are_rejected() {
    let work = tempfile::tempdir().unwrap();
    let (host, _events) = host("fake-sidecar.mjs", vec![]);
    for bad in ["--dangerous", "a b", "", "x;y"] {
        let mut req = request(work.path());
        req.resume_id = Some(bad.to_string());
        let err = host.start(req, Path::new("/x/claude"), None).unwrap_err();
        assert!(err.contains("invalid session id"), "{bad}: {err}");
    }
    let err = start(&host, Path::new("relative/dir")).unwrap_err();
    assert!(err.contains("working directory"), "{err}");
    let err = start(&host, &work.path().join("missing")).unwrap_err();
    assert!(err.contains("working directory"), "{err}");
    assert!(host.list().is_empty());

    let mut ok = request(work.path());
    ok.resume_id = Some("abc-123".to_string());
    assert_eq!(host.start(ok, Path::new("/x/claude"), None).unwrap(), "s-1");
}

#[test]
fn session_vars_are_stripped_and_path_is_passed() {
    let work = tempfile::tempdir().unwrap();
    let env = [
        ("CLAUDECODE", "1"),
        ("claude_code_entrypoint", "cli"),
        ("CLAUDE_CONFIG_DIR", "/keep/me"),
        ("CLAUDE_CODE_USE_VERTEX", "1"),
        ("PATH", "/login/one:/login/two"),
    ]
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .to_vec();
    let (host, events) = host("fake-sidecar-spawn.mjs", env);
    let key = start(&host, work.path()).unwrap();
    let seen = report(&events, &key);
    let vars = seen["env"].as_object().unwrap();
    // Windows matches variable names in any case, and a child inherits the name the parent's
    // environment already had (`Path`), not the case it was set under.
    let path = vars
        .iter()
        .find(|(k, _)| {
            if cfg!(windows) {
                k.eq_ignore_ascii_case("PATH")
            } else {
                k.as_str() == "PATH"
            }
        })
        .map(|(_, v)| v);
    assert_eq!(path.and_then(Value::as_str), Some("/login/one:/login/two"));
    assert_eq!(vars["CLAUDE_CONFIG_DIR"], "/keep/me");
    assert_eq!(vars["CLAUDE_CODE_USE_VERTEX"], "1");
    let leaked: Vec<_> = vars
        .keys()
        .filter(|k| peroun_paths::is_nested_session_var(std::ffi::OsStr::new(k)))
        .collect();
    assert!(leaked.is_empty(), "{leaked:?}");
}

#[cfg(unix)]
fn alive(pid: u64) -> bool {
    std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(unix)]
#[test]
fn shutdown_kills_the_whole_process_group() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host("fake-sidecar-spawn.mjs", vec![]);
    let key = start(&host, work.path()).unwrap();
    let pid = report(&events, &key)["grandchild"].as_u64().unwrap();
    assert!(alive(pid));
    host.shutdown();
    assert!(
        wait_for(|| (!alive(pid)).then_some(())).is_some(),
        "grandchild survived"
    );
}

#[cfg(unix)]
#[test]
fn crash_kills_orphaned_group_members() {
    let work = tempfile::tempdir().unwrap();
    let (host, events) = host("fake-sidecar-spawn.mjs", vec![]);
    let key = start(&host, work.path()).unwrap();
    let pid = report(&events, &key)["grandchild"].as_u64().unwrap();
    host.prompt(&key, "crash").unwrap();
    assert!(
        wait_for(|| (!alive(pid)).then_some(())).is_some(),
        "grandchild survived"
    );
}

#[cfg(unix)]
#[test]
fn shutdown_force_kills_a_sidecar_that_ignores_stdin_close() {
    use peroun_lib::agent::host::KILL_GRACE;

    let work = tempfile::tempdir().unwrap();
    let (host, events) = host("fake-sidecar-stubborn.mjs", vec![]);
    let key = start(&host, work.path()).unwrap();
    let seen = report(&events, &key);
    let (own, grandchild) = (
        seen["self"].as_u64().unwrap(),
        seen["grandchild"].as_u64().unwrap(),
    );
    assert!(alive(own) && alive(grandchild));

    let started = Instant::now();
    host.shutdown();
    let took = started.elapsed();
    assert!(
        took >= SIDECAR_STOP_GRACE - MARGIN,
        "no grace period: {took:?}"
    );
    assert!(
        took < SIDECAR_STOP_GRACE + KILL_GRACE + MARGIN,
        "shutdown too slow: {took:?}"
    );
    assert!(wait_for(|| (!alive(own) && !alive(grandchild)).then_some(())).is_some());
}

#[cfg(windows)]
fn alive(pid: u64) -> bool {
    let filter = format!("PID eq {pid}");
    std::process::Command::new("tasklist")
        .args(["/FI", &filter, "/NH"])
        .output()
        .is_ok_and(|o| {
            let pid = pid.to_string();
            String::from_utf8_lossy(&o.stdout)
                .split_whitespace()
                .any(|word| word == pid)
        })
}

// The stubborn fixture's grandchild is `sleep`, which Windows lacks; this one starts Node.
#[cfg(windows)]
#[test]
fn shutdown_force_kills_a_stubborn_sidecar_and_its_tree_on_windows() {
    let work = tempfile::tempdir().unwrap();
    let env = [("FAKE_STUBBORN", "1"), ("FAKE_GRANDCHILD", "1")]
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .to_vec();
    let (host, events) = host("fake-sidecar-echo.mjs", env);
    let key = start(&host, work.path()).unwrap();
    let seen = report(&events, &key);
    let (own, grandchild) = (
        seen["self"].as_u64().unwrap(),
        seen["grandchild"].as_u64().unwrap(),
    );
    assert!(alive(own) && alive(grandchild));

    let started = Instant::now();
    host.shutdown();
    let took = started.elapsed();
    assert!(
        took >= SIDECAR_STOP_GRACE - MARGIN,
        "no grace period: {took:?}"
    );
    assert!(wait_for(|| (!alive(own) && !alive(grandchild)).then_some(())).is_some());
}

#[test]
fn unbuilt_sidecar_says_how_to_build_it() {
    let (host, events) = host("no-such-sidecar.mjs", vec![]);
    let dir = tempfile::tempdir().unwrap();
    let err = start(&host, dir.path()).unwrap_err();
    assert_eq!(
        err,
        "Agent sidecar not built: run npm run --workspace sidecar build"
    );
    assert!(host.list().is_empty());
    assert!(events.lock().unwrap().is_empty());
}
