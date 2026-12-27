#![cfg(windows)]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use peroun_lib::{AgentHost, SidecarSpec, StartRequest};
use peroun_winproc::{Started, started};

const LIMIT: Duration = Duration::from_secs(30);
const POLL: Duration = Duration::from_millis(100);

fn find_node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join("node.exe"))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

fn host(pid_file: &Path, exit_after_spawn: bool) -> AgentHost {
    let mut env = vec![(
        "FAKE_PID_FILE".to_string(),
        pid_file.to_string_lossy().into_owned(),
    )];
    if exit_after_spawn {
        env.push(("FAKE_EXIT_AFTER_SPAWN".to_string(), "1".to_string()));
    }
    let spec = SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-sidecar-tree.mjs"),
        env,
    };
    AgentHost::new(spec, |_, _| {}).with_request_timeout(Duration::from_secs(20))
}

fn start(host: &AgentHost, cwd: &Path) -> Result<String, String> {
    let req = StartRequest {
        cwd: cwd.to_string_lossy().into_owned(),
        resume_id: None,
        permission_mode: None,
        profile_id: None,
        agent_id: None,
    };
    host.start(req, Path::new("/opt/tools/claude"), None)
}

fn read_pid(file: &Path) -> Option<u32> {
    let end = Instant::now() + LIMIT;
    loop {
        if let Some(pid) = fs::read_to_string(file)
            .ok()
            .and_then(|s| s.trim().parse().ok())
        {
            return Some(pid);
        }
        if Instant::now() >= end {
            return None;
        }
        std::thread::sleep(POLL);
    }
}

/// The sleeper, ended by `taskkill` if a test leaves it alive.
struct Sleeper {
    pid: u32,
    first: Started,
}

impl Sleeper {
    fn read(file: &Path) -> Sleeper {
        let pid = read_pid(file).expect("the sleeper never wrote its pid");
        Sleeper {
            pid,
            first: started(pid),
        }
    }

    // A pid that now names a process started at another time was reused after the sleeper ended.
    fn is_gone(&self) -> bool {
        match (started(self.pid), self.first) {
            (Started::Gone, _) => true,
            (Started::At(now), Started::At(then)) => now != then,
            _ => false,
        }
    }

    fn gone_within(&self, limit: Duration) -> bool {
        let end = Instant::now() + limit;
        while Instant::now() < end {
            if self.is_gone() {
                return true;
            }
            std::thread::sleep(POLL);
        }
        self.is_gone()
    }
}

impl Drop for Sleeper {
    fn drop(&mut self) {
        if matches!(self.first, Started::At(_)) && !self.is_gone() {
            let _ = std::process::Command::new("taskkill.exe")
                .args(["/PID", &self.pid.to_string(), "/F"])
                .output();
        }
    }
}

#[test]
fn quit_ends_what_the_sidecar_started() {
    let work = tempfile::tempdir().unwrap();
    let pid_file = work.path().join("sleeper.pid");
    let host = host(&pid_file, false);
    start(&host, work.path()).unwrap();

    let sleeper = Sleeper::read(&pid_file);
    assert!(
        matches!(sleeper.first, Started::At(_)),
        "the sleeper {} is not running: {:?}",
        sleeper.pid,
        sleeper.first
    );

    host.shutdown();
    assert!(
        sleeper.gone_within(LIMIT),
        "the sleeper {} outlived the quit",
        sleeper.pid
    );
}

#[test]
fn a_sidecar_that_exits_takes_its_children() {
    let work = tempfile::tempdir().unwrap();
    let pid_file = work.path().join("sleeper.pid");
    let host = host(&pid_file, true);
    // The sidecar may exit before it answers the start, so only its tree is checked.
    let _ = start(&host, work.path());

    let sleeper = Sleeper::read(&pid_file);
    assert_ne!(
        sleeper.first,
        Started::Unknown,
        "the sleeper {} could not be read",
        sleeper.pid
    );
    assert!(
        sleeper.gone_within(LIMIT),
        "the sleeper {} outlived its sidecar",
        sleeper.pid
    );
    host.shutdown();
}
