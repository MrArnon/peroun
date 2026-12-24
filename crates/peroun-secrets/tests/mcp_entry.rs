use std::collections::{BTreeMap, HashSet};

use peroun_secrets::{
    McpSecrets, MemoryStore, SecretStore, delete_mcp, is_mcp_entry_id, load_mcp, new_mcp_entry_id,
    save_mcp, valid_profile_id,
};

const SECRET: &str = "fake-token-1234";

fn secrets() -> McpSecrets {
    McpSecrets {
        env: BTreeMap::from([("FAKE_SECRET".to_string(), SECRET.to_string())]),
        headers: BTreeMap::from([("Authorization".to_string(), format!("Bearer {SECRET}"))]),
    }
}

fn assert_no_fragment(haystack: &str, secret: &str) {
    let chars: Vec<char> = secret.chars().collect();
    for window in chars.windows(4) {
        let fragment: String = window.iter().collect();
        assert!(
            !haystack.contains(&fragment),
            "{fragment:?} survived in {haystack:?}"
        );
    }
}

#[test]
fn entry_round_trip() {
    let store = MemoryStore::new();
    store.set("profile1", "sk-test-0000").unwrap();
    let id = new_mcp_entry_id();
    let saved = secrets();

    save_mcp(&store, &id, &saved).unwrap();
    assert_eq!(load_mcp(&store, &id).unwrap(), Some(saved.clone()));

    let raw = store
        .get(&id)
        .unwrap()
        .expect("one entry under the entry id");
    let stored: McpSecrets = serde_json::from_str(&raw).unwrap();
    assert_eq!(stored, saved);

    let other = McpSecrets {
        env: BTreeMap::new(),
        headers: BTreeMap::from([("X-Api-Key".to_string(), "sk-test-1111".to_string())]),
    };
    save_mcp(&store, &id, &other).unwrap();
    assert_eq!(load_mcp(&store, &id).unwrap(), Some(other));

    delete_mcp(&store, &id).unwrap();
    assert_eq!(load_mcp(&store, &id).unwrap(), None);
    assert_eq!(store.get(&id).unwrap(), None);
    delete_mcp(&store, &id).unwrap();
    assert_eq!(load_mcp(&store, &new_mcp_entry_id()).unwrap(), None);

    assert_eq!(
        store.get("profile1").unwrap().as_deref(),
        Some("sk-test-0000")
    );

    assert!(McpSecrets::default().is_empty());
    assert!(!saved.is_empty());
    let env_only = McpSecrets {
        env: saved.env.clone(),
        headers: BTreeMap::new(),
    };
    assert!(!env_only.is_empty());
    let headers_only = McpSecrets {
        env: BTreeMap::new(),
        headers: saved.headers.clone(),
    };
    assert!(!headers_only.is_empty());
}

#[test]
fn entry_ids_are_unique_and_valid() {
    let ids: Vec<String> = (0..1000).map(|_| new_mcp_entry_id()).collect();
    let distinct: HashSet<&String> = ids.iter().collect();
    assert_eq!(distinct.len(), ids.len());
    for id in &ids {
        assert_eq!(id.len(), 28, "{id}");
        let digits = id.strip_prefix("mcp-").expect("starts with mcp-");
        assert!(
            digits
                .chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)),
            "{id}"
        );
        assert!(is_mcp_entry_id(id), "{id}");
        assert!(valid_profile_id(id), "{id}");
    }

    assert!(is_mcp_entry_id("mcp-0123456789abcdef01234567"));
    for bad in [
        "profile1",
        "inherit",
        "",
        "mcp-",
        "mcp-0123456789abcdef0123456",
        "mcp-0123456789abcdef012345678",
        "mcp-0123456789ABCDEF01234567",
        "mcp-0123456789abcdef0123456g",
        "MCP-0123456789abcdef01234567",
        "mcp_0123456789abcdef01234567",
        " mcp-0123456789abcdef01234567",
        "mcp-0123456789abcdef01234567 ",
        "mcp-0123456789abcdef01234567\n",
        "mcp-0123456789abcdef01234567; touch pwned",
        "x/mcp-0123456789abcdef01234567",
    ] {
        assert!(!is_mcp_entry_id(bad), "{bad:?}");
    }

    let store = MemoryStore::new();
    store.set("profile1", "sk-test-0000").unwrap();
    let err = save_mcp(&store, "profile1", &secrets()).unwrap_err();
    assert!(err.contains("not an MCP entry"), "{err}");
    assert_no_fragment(&err, SECRET);
    let err = load_mcp(&store, "profile1").unwrap_err();
    assert!(err.contains("not an MCP entry"), "{err}");
    assert!(!err.contains("sk-test"), "{err}");
    let err = delete_mcp(&store, "profile1").unwrap_err();
    assert!(err.contains("not an MCP entry"), "{err}");
    assert_eq!(
        store.get("profile1").unwrap().as_deref(),
        Some("sk-test-0000")
    );

    for bad in ["", "x; touch pwned", "mcp-0123456789ABCDEF01234567"] {
        let err = save_mcp(&store, bad, &secrets()).unwrap_err();
        assert!(err.contains("not an MCP entry"), "{bad:?}: {err}");
        assert_eq!(store.get(bad).unwrap(), None, "{bad:?}");
    }
}

#[test]
fn debug_shows_names_only() {
    let s = secrets();
    let plain = format!("{s:?}");
    assert_eq!(
        plain,
        r#"McpSecrets { env: ["FAKE_SECRET"], headers: ["Authorization"] }"#
    );
    let pretty = format!("{s:#?}");
    for out in [&plain, &pretty] {
        assert!(out.contains("FAKE_SECRET"), "{out}");
        assert!(out.contains("Authorization"), "{out}");
        assert!(!out.contains(SECRET), "{out}");
        assert!(!out.contains("Bearer"), "{out}");
        assert_no_fragment(out, SECRET);
    }
    assert_eq!(
        format!("{:?}", McpSecrets::default()),
        "McpSecrets { env: [], headers: [] }"
    );
}
