use std::collections::BTreeMap;
use std::fs;
use std::process::Command;

use peroun_secrets::{
    McpSecrets, MemoryStore, SecretStore, delete_mcp, is_profile_key_id, load_mcp, save_mcp,
};

const ENTRY: &str = "mcp-0123456789abcdef01234567";
const SECRET: &str = "fake-token-1234";

#[test]
fn profile_key_ids_leave_out_the_mcp_namespace() {
    for ok in ["inherit", "p-1", "gateway_2", "mcp", "mcpx-1", "my-mcp-1"] {
        assert!(is_profile_key_id(ok), "{ok}");
    }
    for bad in [
        ENTRY,
        "mcp-",
        "mcp-x",
        "MCP-0123456789abcdef01234567",
        "Mcp-a",
        "",
        "a b",
    ] {
        assert!(!is_profile_key_id(bad), "{bad}");
    }
}

#[test]
fn peroun_key_never_prints_an_mcp_entry() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("store.json");
    let saved = serde_json::json!({ "env": { "A": SECRET } }).to_string();
    let store = serde_json::json!({ ENTRY: saved, "MCP-0123456789abcdef01234567": saved });
    fs::write(&file, store.to_string()).unwrap();
    for id in [ENTRY, "MCP-0123456789abcdef01234567"] {
        let out = Command::new(env!("CARGO_BIN_EXE_peroun-key"))
            .arg(id)
            .env("PEROUN_KEY_TEST_STORE", &file)
            .output()
            .unwrap();
        assert!(!out.status.success(), "{id}");
        assert!(out.stdout.is_empty(), "{id}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            !stderr.trim().is_empty() && !stderr.contains(SECRET),
            "{stderr}"
        );
    }
}

#[test]
fn mcp_functions_never_touch_a_profile_key() {
    let store = MemoryStore::new();
    store.set("profile1", "sk-test-0000").unwrap();
    let secrets = McpSecrets {
        env: BTreeMap::from([("A".to_string(), SECRET.to_string())]),
        headers: BTreeMap::new(),
    };
    for id in [
        "profile1",
        "inherit",
        "MCP-0123456789abcdef01234567",
        "mcp-x",
    ] {
        assert_eq!(
            save_mcp(&store, id, &secrets),
            Err("not an MCP entry".into())
        );
        assert_eq!(load_mcp(&store, id), Err("not an MCP entry".into()));
        assert_eq!(delete_mcp(&store, id), Err("not an MCP entry".into()));
    }
    assert_eq!(
        store.get("profile1").unwrap().as_deref(),
        Some("sk-test-0000")
    );
}

#[test]
fn unsendable_values_are_spotted() {
    let mut secrets = McpSecrets::default();
    assert!(secrets.is_sendable());
    secrets.env.insert("A".into(), SECRET.into());
    secrets
        .headers
        .insert("Authorization".into(), format!("Bearer {SECRET}"));
    assert!(secrets.is_sendable());
    for (name, value) in [("A", "x\0y"), ("A=B", "x"), ("", "x")] {
        let mut bad = secrets.clone();
        bad.env.insert(name.into(), value.into());
        assert!(!bad.is_sendable(), "{name:?}");
    }
    for (name, value) in [("X", "a\r\nb"), ("X", "a\0"), ("X:Y", "a"), ("", "a")] {
        let mut bad = secrets.clone();
        bad.headers.insert(name.into(), value.into());
        assert!(!bad.is_sendable(), "{name:?}");
    }
}

#[test]
fn helper_refuses_saved_values_it_cannot_send() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("store.json");
    let saved = serde_json::json!({
        "env": { "A": "x" },
        "headers": { "Authorization": format!("Bearer {SECRET}\r\nX-Injected: 1") },
    })
    .to_string();
    fs::write(&file, serde_json::json!({ ENTRY: saved }).to_string()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_peroun-mcp-env"))
        .args(["headers", ENTRY])
        .env("PEROUN_KEY_TEST_STORE", &file)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&out.stderr).trim(),
        "could not read the keychain"
    );
}
