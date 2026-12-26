// Items of the agents crate are imported by module glob, so where each one lives stays free.
#![allow(unused_imports)]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use peroun_agents::resolve::*;
use peroun_agents::settings::*;
use peroun_index::{Indexer, ListQuery, Store};
use peroun_lib::agents::types::{AgentList, HistoryReport};
use peroun_lib::{AgentHost, SidecarSpec, StartRequest};
use serde_json::{Value, json};

fn find_node() -> PathBuf {
    let name = if cfg!(windows) { "node.exe" } else { "node" };
    let path = std::env::var_os("PATH").expect("PATH is not set; cannot locate node");
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
        .expect("node not found on PATH; install Node.js to run these tests")
}

fn info() -> AgentInfo {
    AgentInfo {
        id: "fake-agent".to_string(),
        name: "fake-agent --fake-acp".to_string(),
        command: "fake-agent --fake-acp".to_string(),
        found: Some("/opt/fake/bin/fake-agent".to_string()),
        chosen: None,
        hint: Some("fake-installer".to_string()),
        licence: Some("Apache-2.0".to_string()),
        custom: false,
        consented: true,
    }
}

fn info_json() -> Value {
    json!({
        "id": "fake-agent",
        "name": "fake-agent --fake-acp",
        "command": "fake-agent --fake-acp",
        "found": "/opt/fake/bin/fake-agent",
        "chosen": null,
        "hint": "fake-installer",
        "licence": "Apache-2.0",
        "custom": false,
        "consented": true,
    })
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

fn session_row_json() -> Value {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("-fake-work").join("fake-row-1.jsonl");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let line = json!({"type":"user","sessionId":"fake-row-1","timestamp":"2026-01-01T10:00:00Z",
        "cwd":"/fake/work","message":{"role":"user","content":"fake question"}});
    std::fs::write(&file, format!("{line}\n")).unwrap();
    let mut ix = Indexer::new(Store::open_in_memory().unwrap(), dir.path().to_path_buf());
    ix.sync_all().unwrap();
    let query = ListQuery {
        repo: None,
        limit: 10,
        offset: 0,
        agent: None,
    };
    let rows = ix.store().list(&query).unwrap();
    assert_eq!(rows.len(), 1);
    serde_json::to_value(&rows[0]).unwrap()
}

fn live_session_json() -> Value {
    let spec = SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-sidecar.mjs"),
        env: vec![],
    };
    let host = AgentHost::new(spec, |_, _| {}).with_request_timeout(Duration::from_secs(5));
    let work = tempfile::tempdir().unwrap();
    let req = StartRequest {
        cwd: work.path().to_string_lossy().into_owned(),
        resume_id: None,
        permission_mode: None,
        profile_id: None,
        agent_id: None,
    };
    let key = host
        .start(req, Path::new("/opt/tools/fake-claude"), None)
        .unwrap();
    let live = wait_for(|| host.list().into_iter().find(|s| s.key == key)).unwrap();
    assert_eq!(live.agent_id, None);
    let value = serde_json::to_value(&live).unwrap();
    host.shutdown();
    value
}

#[test]
fn agent_types_serialise_in_camel_case() {
    assert_eq!(serde_json::to_value(info()).unwrap(), info_json());
    let list = AgentList {
        agents: vec![info()],
        notice: Some("Fake settings were reset".to_string()),
    };
    assert_eq!(
        serde_json::to_value(&list).unwrap(),
        json!({ "agents": [info_json()], "notice": "Fake settings were reset" })
    );
    let empty = AgentList {
        agents: vec![],
        notice: None,
    };
    assert_eq!(
        serde_json::to_value(&empty).unwrap(),
        json!({ "agents": [], "notice": null })
    );
    let report = HistoryReport {
        supported: true,
        count: 3,
        truncated: false,
        dropped: 1,
    };
    assert_eq!(
        serde_json::to_value(&report).unwrap(),
        json!({ "supported": true, "count": 3, "truncated": false, "dropped": 1 })
    );

    let live = live_session_json();
    assert!(live.get("agentId").is_some(), "{live}");
    assert_eq!(live["agentId"], Value::Null);
    assert!(live.get("agent_id").is_none(), "{live}");

    let row = session_row_json();
    assert_eq!(row["agent"], "claude-code", "{row}");
    assert_eq!(row["agentSessionId"], "fake-row-1", "{row}");
    assert_eq!(row["listed"], false, "{row}");
    assert!(row.get("agent_session_id").is_none(), "{row}");

    let query: ListQuery =
        serde_json::from_value(json!({ "repo": null, "limit": 5, "offset": 0 })).unwrap();
    assert_eq!(query.agent, None);
    let query: ListQuery = serde_json::from_value(
        json!({ "repo": null, "limit": 5, "offset": 0, "agent": "fake-agent" }),
    )
    .unwrap();
    assert_eq!(query.agent.as_deref(), Some("fake-agent"));
    let query: ListQuery =
        serde_json::from_value(json!({ "repo": null, "limit": 5, "offset": 0, "agent": null }))
            .unwrap();
    assert_eq!(query.agent, None);
}
