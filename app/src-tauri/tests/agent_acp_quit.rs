#![cfg(unix)]

use std::fs;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use peroun_agents::resolve::Launch;
use peroun_lib::{AgentHost, SidecarSpec, StartRequest};
use serde_json::{Value, json};

const AGENTS: usize = 4;
// Live processes whose start time is not the recorded one: each costs the host a check, and
// none is ended, so the host is still busy when a quit that does not wait returns.
const DECOYS: usize = 100;

fn find_node() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is not set");
    std::env::split_paths(&path)
        .map(|d| d.join("node"))
        .find(|c| c.is_file())
        .expect("node not found on PATH")
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

fn sleeper() -> Child {
    Command::new("sleep")
        .arg("300")
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .spawn()
        .unwrap()
}

fn wait_for(limit: Duration, mut f: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + limit;
    while Instant::now() < end {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    f()
}

#[test]
fn shutdown_returns_after_the_agent_trees_end() {
    let started = now_ms();
    let decoys: Vec<Child> = (0..DECOYS).map(|_| sleeper()).collect();
    // Taken after the decoys: spawning them on a loaded runner can outlast the start tolerance.
    let agents_started = now_ms();
    let mut agents: Vec<Child> = (0..AGENTS).map(|_| sleeper()).collect();
    let list: Vec<Value> = decoys
        .iter()
        .map(|c| json!({ "pid": c.id(), "startMs": started - 600_000 }))
        .chain(
            agents
                .iter()
                .map(|c| json!({ "pid": c.id(), "startMs": agents_started })),
        )
        .collect();
    let dir = tempfile::tempdir().unwrap();
    let work = fs::canonicalize(dir.path()).unwrap();
    let spec = SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-sidecar-acp-host.mjs"),
        env: vec![
            (
                "FAKE_LOG".to_string(),
                work.join("log.jsonl").to_string_lossy().into_owned(),
            ),
            ("FAKE_PROCESSES".to_string(), Value::Array(list).to_string()),
            ("FAKE_REPORT_AT_START".to_string(), "1".to_string()),
        ],
    };
    let host = AgentHost::new(spec, |_, _| {});
    let req: StartRequest =
        serde_json::from_value(json!({ "cwd": work.to_string_lossy(), "agentId": "custom-1" }))
            .unwrap();
    let launch = Launch {
        agent_id: "custom-1".to_string(),
        name: "Fake agent".to_string(),
        program: PathBuf::from("/bin/sh"),
        args: vec![],
    };
    host.start_agent(req, &launch).unwrap();
    let recorded = wait_for(Duration::from_secs(10), || {
        host.agent_pids().len() == AGENTS + DECOYS
    });
    assert!(recorded, "the pids were never recorded");

    host.shutdown();
    // The slack covers only the kernel's delivery of the kill, which a loaded runner can delay;
    // agents that were never signalled would not end at all.
    let gone = wait_for(Duration::from_secs(3), || {
        agents.iter_mut().all(|c| c.try_wait().unwrap().is_some())
    });
    for mut child in agents.into_iter().chain(decoys) {
        let _ = child.kill();
        let _ = child.wait();
    }
    assert!(gone, "shutdown returned before the agent trees were ended");
}
