use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use peroun_lib::{AgentHost, SidecarSpec, StartRequest, valid_mcp_name};
use serde_json::{Value, json};

type Events = Arc<Mutex<Vec<(String, Value)>>>;

const WAIT: Duration = Duration::from_secs(10);
const REFUSED: &str = "not a valid server name";

fn find_node() -> PathBuf {
    let name = if cfg!(windows) { "node.exe" } else { "node" };
    let path = std::env::var_os("PATH").expect("PATH is not set; cannot locate node");
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|c| c.is_file())
        .expect("node not found on PATH; install Node.js to run these tests")
}

struct Open {
    host: AgentHost,
    events: Events,
    key: String,
    _work: tempfile::TempDir,
}

fn open(error: Option<&str>) -> Open {
    let events: Events = Arc::default();
    let sink = Arc::clone(&events);
    let env = error
        .map(|e| vec![("FAKE_MCP_ERROR".to_string(), e.to_string())])
        .unwrap_or_default();
    let spec = SidecarSpec {
        node: Some(find_node()),
        searched: vec![],
        script: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-sidecar.mjs"),
        env,
    };
    let host = AgentHost::new(spec, move |name, payload| {
        sink.lock().unwrap().push((name.to_string(), payload));
    })
    .with_request_timeout(Duration::from_secs(5));
    let work = tempfile::tempdir().unwrap();
    let req = StartRequest {
        cwd: work.path().to_string_lossy().into_owned(),
        resume_id: None,
        permission_mode: None,
        profile_id: None,
        agent_id: None,
    };
    let key = host
        .start(req, Path::new("/opt/tools/agent"), None)
        .unwrap();
    wait_ready(&host, &key);
    Open {
        host,
        events,
        key,
        _work: work,
    }
}

fn wait_for<T>(mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + WAIT;
    while Instant::now() < end {
        if let Some(v) = f() {
            return Some(v);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    None
}

fn wait_ready(host: &AgentHost, key: &str) {
    let ready = wait_for(|| {
        host.list()
            .iter()
            .any(|s| s.key == key && s.state == "ready")
            .then_some(())
    });
    assert!(ready.is_some(), "{key} never became ready");
}

fn received(events: &Events, key: &str) -> Vec<Value> {
    events
        .lock()
        .unwrap()
        .iter()
        .filter(|(name, p)| {
            name == "agent-event" && p["sessionKey"] == key && p["event"]["kind"] == "notice"
        })
        .filter_map(|(_, p)| {
            p["event"]["text"]
                .as_str()
                .and_then(|t| t.strip_prefix("mcp "))
                .map(|body| serde_json::from_str::<Value>(body).unwrap())
        })
        .collect()
}

fn wait_received(events: &Events, key: &str, count: usize) -> Vec<Value> {
    wait_for(|| {
        let got = received(events, key);
        (got.len() >= count).then_some(got)
    })
    .unwrap_or_else(|| {
        panic!(
            "the fake received {:?}, wanted {count} calls",
            received(events, key)
        )
    })
}

fn beta_error(status: &Value) -> String {
    let rows = status
        .as_array()
        .expect("mcp_status returns the servers array");
    assert_eq!(rows.len(), 2, "{status}");
    rows[1]["error"]
        .as_str()
        .expect("the failed row keeps an error")
        .to_string()
}

#[test]
fn mcp_commands_forward_to_sidecar() {
    let s = open(None);
    let status = s.host.mcp_status(&s.key).unwrap();
    assert_eq!(
        status,
        json!([
            {
                "name": "alpha",
                "status": "connected",
                "source": "user",
                "scope": "user",
                "error": null,
                "toolCount": 3,
                "serverVersion": "1.2.0",
            },
            {
                "name": "beta",
                "status": "failed",
                "source": "project",
                "scope": "project",
                "error": "Connection closed",
                "toolCount": 0,
                "serverVersion": null,
            },
        ])
    );
    s.host.mcp_reconnect(&s.key, "alpha").unwrap();
    s.host
        .mcp_toggle(&s.key, "plugin:demo:echo", false)
        .unwrap();
    let held = s.host.reload_plugins(&s.key, false).unwrap();
    assert_eq!(
        held,
        json!({ "held": true, "errorCount": 0, "mcpAdded": ["plugin:demo:echo"], "mcpRemoved": [] })
    );
    let forced = s.host.reload_plugins(&s.key, true).unwrap();
    assert_eq!(forced["held"], false);

    let calls = wait_received(&s.events, &s.key, 5);
    assert_eq!(calls.len(), 5, "{calls:?}");
    let methods: Vec<&str> = calls
        .iter()
        .map(|c| c["method"].as_str().unwrap())
        .collect();
    assert_eq!(
        methods,
        [
            "session/mcpStatus",
            "session/mcpReconnect",
            "session/mcpToggle",
            "session/reloadPlugins",
            "session/reloadPlugins",
        ]
    );
    assert_eq!(calls[0]["params"], json!({ "sessionKey": s.key }));
    assert_eq!(
        calls[1]["params"],
        json!({ "sessionKey": s.key, "name": "alpha" })
    );
    assert_eq!(
        calls[2]["params"],
        json!({ "sessionKey": s.key, "name": "plugin:demo:echo", "enabled": false })
    );
    assert_eq!(calls[3]["params"]["sessionKey"], s.key.as_str());
    assert_ne!(calls[3]["params"]["force"], true);
    assert_eq!(
        calls[4]["params"],
        json!({ "sessionKey": s.key, "force": true })
    );
    s.host.close(&s.key).unwrap();
}

#[test]
fn invalid_server_name_refused() {
    let long = "a".repeat(201);
    let bad = [
        "",
        long.as_str(),
        "a\u{202e}b",
        "a\nb",
        "a\u{7f}b",
        "a\u{85}b",
        "a\u{200b}b",
        "a\u{2066}b",
        "\u{feff}a",
    ];
    for name in bad {
        assert!(!valid_mcp_name(name), "{name:?} was accepted");
    }
    let longest = "a".repeat(200);
    for name in ["alpha", "plugin:demo:echo", "my server", longest.as_str()] {
        assert!(valid_mcp_name(name), "{name:?} was refused");
    }
    assert!(valid_mcp_name(&"é".repeat(200)));
    assert!(!valid_mcp_name(&"é".repeat(201)));

    let s = open(None);
    for name in bad {
        assert_eq!(
            s.host.mcp_reconnect(&s.key, name),
            Err(REFUSED.to_string()),
            "{name:?}"
        );
        assert_eq!(
            s.host.mcp_toggle(&s.key, name, false),
            Err(REFUSED.to_string()),
            "{name:?}"
        );
        assert_eq!(
            s.host.mcp_toggle(&s.key, name, true),
            Err(REFUSED.to_string()),
            "{name:?}"
        );
    }

    s.host.mcp_reconnect(&s.key, &longest).unwrap();
    let calls = wait_received(&s.events, &s.key, 1);
    assert_eq!(
        calls.len(),
        1,
        "the fake received a refused name: {calls:?}"
    );
    assert_eq!(calls[0]["method"], "session/mcpReconnect");
    assert_eq!(calls[0]["params"]["name"], longest.as_str());
    s.host.close(&s.key).unwrap();
}

#[test]
fn error_redacted() {
    let s = open(Some(
        "Failed https://u:p@h.invalid/?k=fake-token-1234 Bearer fake-token-1234",
    ));
    let status = s.host.mcp_status(&s.key).unwrap();
    let error = beta_error(&status);
    assert!(error.starts_with("Failed"), "{error}");
    let all = status.to_string();
    for fragment in [
        "fake-token-1234",
        "fake-token",
        "token-1234",
        "1234",
        "u:p@",
        "u:p",
    ] {
        assert!(!all.contains(fragment), "{fragment} survived in {all}");
    }
    assert_eq!(status[0]["error"], Value::Null);
    assert_eq!(status[0]["name"], "alpha");
    s.host.close(&s.key).unwrap();
}

#[test]
fn error_redacted_before_cut() {
    let prefix = "x".repeat(468);
    let raw = format!("{prefix} postgresql://admin:fake-pass-long-enough@h.invalid/db");
    assert_eq!(raw.find("postgresql://"), Some(469));
    let s = open(Some(&raw));
    let status = s.host.mcp_status(&s.key).unwrap();
    let error = beta_error(&status);
    assert!(error.starts_with(&prefix), "{error}");
    assert!(error.contains("postgresql://•••@"), "{error}");
    for fragment in ["fake", "admin", "pass", "-lo", "long-enough"] {
        assert!(!error.contains(fragment), "{fragment} survived in {error}");
    }
    assert!(error.len() <= 503, "{} bytes", error.len());
    assert!(!status.to_string().contains("fake"));
    s.host.close(&s.key).unwrap();
}
