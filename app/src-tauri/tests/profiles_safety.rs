use std::fs;
use std::path::Path;

use peroun_lib::{Models, Profile, ProfileKind, ProfileStore, settings_for};
use peroun_secrets::MemoryStore;
use serde_json::Value;

fn gateway(id: &str) -> Profile {
    Profile {
        id: id.into(),
        name: "Gateway".into(),
        kind: ProfileKind::Gateway {
            base_url: "https://gateway.example.test".into(),
        },
        models: None,
        has_secret: false,
    }
}

fn store(dir: &Path) -> ProfileStore {
    ProfileStore::new(&dir.join("profiles.json"), Box::new(MemoryStore::new()))
}

fn helper(dir: &Path) -> std::path::PathBuf {
    let h = dir.join("peroun-key");
    fs::write(&h, "").unwrap();
    h
}

const BAD_IDS: [&str; 6] = ["x; touch pwned", "a b", "$(x)", "`x`", "a\"b", ""];

#[test]
fn save_rejects_injection_ids() {
    let dir = tempfile::tempdir().unwrap();
    let s = store(dir.path());
    for id in BAD_IDS {
        assert!(s.save(gateway(id), Some("k".into())).is_err(), "{id:?}");
    }
    assert_eq!(s.list().unwrap().len(), 1);
}

#[test]
fn start_rejects_injection_ids_and_tampered_files() {
    let dir = tempfile::tempdir().unwrap();
    let s = store(dir.path());
    let h = helper(dir.path());
    for id in BAD_IDS {
        assert!(s.settings_for_start(id, &h).is_err(), "{id:?}");
    }
    let tampered = serde_json::to_string(&[gateway("x; touch pwned"), gateway("ok1")]).unwrap();
    fs::write(dir.path().join("profiles.json"), tampered).unwrap();
    let ids: Vec<String> = s.list().unwrap().into_iter().map(|p| p.id).collect();
    assert_eq!(ids, ["inherit", "ok1"]);
}

#[test]
fn gateway_url_must_be_https_or_loopback() {
    let dir = tempfile::tempdir().unwrap();
    let s = store(dir.path());
    let mut p = gateway("g1");
    p.kind = ProfileKind::Gateway {
        base_url: "http://gateway.example.test".into(),
    };
    assert!(s.save(p.clone(), None).is_err());
    p.kind = ProfileKind::Gateway {
        base_url: "http://localhost:8080/v1".into(),
    };
    s.save(p, None).unwrap();
}

#[cfg(unix)]
#[test]
fn helper_path_with_shell_characters_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let s = store(dir.path());
    s.save(gateway("g1"), Some("k".into())).unwrap();
    for name in ["a$(x)", "a`x`", "a\"b"] {
        let sub = dir.path().join(name);
        fs::create_dir(&sub).unwrap();
        let h = helper(&sub);
        let err = s.settings_for_start("g1", &h).unwrap_err();
        assert!(err.contains("cannot run safely"), "{name}: {err}");
    }
}

#[test]
fn missing_helper_is_refused_and_good_path_gets_blank_credentials() {
    let dir = tempfile::tempdir().unwrap();
    let s = store(dir.path());
    s.save(gateway("g1"), Some("k".into())).unwrap();
    let err = s
        .settings_for_start("g1", &dir.path().join("nope"))
        .unwrap_err();
    assert!(err.contains("not found"), "{err}");

    let h = helper(dir.path());
    let settings = s.settings_for_start("g1", &h).unwrap().unwrap();
    assert_eq!(settings["env"]["ANTHROPIC_API_KEY"], "");
    assert_eq!(settings["env"]["ANTHROPIC_CUSTOM_HEADERS"], "");
    assert_eq!(settings["env"]["ANTHROPIC_AUTH_TOKEN"], "");
    assert!(
        settings["apiKeyHelper"]
            .as_str()
            .unwrap()
            .ends_with("\" g1")
    );
}

#[test]
fn debug_output_hides_secrets() {
    let dir = tempfile::tempdir().unwrap();
    let s = ProfileStore::new(&dir.path().join("p.json"), Box::new(MemoryStore::new()));
    s.save(gateway("g1"), Some("sk-test-not-real".into()))
        .unwrap();
    assert!(!format!("{s:?}").contains("sk-test-not-real"));
}

#[cfg(unix)]
#[test]
fn unix_helper_path_rejects_backslash_and_controls_but_allows_quoted_safe_characters() {
    let dir = tempfile::tempdir().unwrap();
    let s = store(dir.path());
    s.save(gateway("g1"), Some("k".into())).unwrap();
    for name in ["a\\b", "a\u{1}b", "a\nb"] {
        let sub = dir.path().join(name);
        fs::create_dir(&sub).unwrap();
        let err = s.settings_for_start("g1", &helper(&sub)).unwrap_err();
        assert!(err.contains("cannot run safely"), "{name:?}: {err}");
    }
    for name in ["Peroun (dev)", "O'Neil", "a b", "a;b", "a%b"] {
        let sub = dir.path().join(name);
        fs::create_dir(&sub).unwrap();
        s.settings_for_start("g1", &helper(&sub)).unwrap();
    }
}

#[test]
fn gateway_urls_are_parsed_not_prefix_matched() {
    let dir = tempfile::tempdir().unwrap();
    let s = store(dir.path());
    let with = |url: &str| {
        let mut p = gateway("g1");
        p.kind = ProfileKind::Gateway {
            base_url: url.into(),
        };
        p
    };
    for bad in [
        "http://localhost:80@evil.example",
        "http://127.0.0.1@x.example",
        "https://user:pw@host.example",
        "http://example.com",
        "https://ok.example/v1?token=1",
        "https://ok.example/v1#frag",
        "https://",
        "ftp://ok.example",
        "not a url",
    ] {
        assert!(s.save(with(bad), None).is_err(), "{bad}");
    }
    for ok in [
        "https://ok.example/v1",
        "http://localhost:8080/v1",
        "http://127.0.0.1:9",
        "http://[::1]:3000",
    ] {
        s.save(with(ok), None).unwrap();
    }
}

#[test]
fn start_rechecks_the_gateway_url() {
    let dir = tempfile::tempdir().unwrap();
    let s = store(dir.path());
    let mut p = gateway("g1");
    p.kind = ProfileKind::Gateway {
        base_url: "http://evil.example".into(),
    };
    fs::write(
        dir.path().join("profiles.json"),
        serde_json::to_string(&[p]).unwrap(),
    )
    .unwrap();
    let h = helper(dir.path());
    assert!(s.settings_for_start("g1", &h).is_err());
}

#[test]
fn delete_rejects_bad_ids() {
    let dir = tempfile::tempdir().unwrap();
    assert!(store(dir.path()).delete("x; touch pwned").is_err());
}

const CREDENTIALS: [&str; 8] = [
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_CUSTOM_HEADERS",
    "CLAUDE_CODE_OAUTH_TOKEN",
    "AWS_BEARER_TOKEN_BEDROCK",
    "ANTHROPIC_FOUNDRY_API_KEY",
    "ANTHROPIC_FOUNDRY_AUTH_TOKEN",
    "ANTHROPIC_AWS_API_KEY",
];

const SWITCHES: [&str; 7] = [
    "CLAUDE_CODE_USE_BEDROCK",
    "CLAUDE_CODE_USE_VERTEX",
    "CLAUDE_CODE_USE_FOUNDRY",
    "CLAUDE_CODE_USE_ANTHROPIC_AWS",
    "CLAUDE_CODE_USE_ANTHROPIC_GOOGLE_CLOUD",
    "CLAUDE_CODE_USE_MANTLE",
    "CLAUDE_CODE_USE_GATEWAY",
];

fn start_settings(kind: ProfileKind, secret: Option<&str>) -> Value {
    let dir = tempfile::tempdir().unwrap();
    let s = store(dir.path());
    let mut p = gateway("p1");
    p.kind = kind;
    p.models = Some(Models {
        opus: Some("o".into()),
        sonnet: None,
        haiku: None,
    });
    s.save(p, secret.map(String::from)).unwrap();
    s.settings_for_start("p1", &helper(dir.path()))
        .unwrap()
        .unwrap()
}

fn blank(settings: &Value, name: &str) -> bool {
    settings["env"][name] == ""
}

#[test]
fn helper_kinds_blank_every_other_credential_and_provider() {
    let kinds = [
        ProfileKind::AnthropicApiKey,
        ProfileKind::Gateway {
            base_url: "https://gateway.example.test".into(),
        },
    ];
    for kind in kinds {
        let s = start_settings(kind, Some("k"));
        for name in CREDENTIALS.iter().chain(SWITCHES.iter()) {
            assert!(blank(&s, name), "{name}");
        }
        assert_ne!(s["env"]["ANTHROPIC_BASE_URL"], "");
        assert_eq!(s["customHeadersHelper"], "");
        assert!(s["apiKeyHelper"].as_str().unwrap().ends_with("\" p1"));
        assert_eq!(s["env"]["ANTHROPIC_DEFAULT_OPUS_MODEL"], "o");
    }
}

#[test]
fn bedrock_keeps_only_its_own_switch_and_bearer_token() {
    let s = start_settings(
        ProfileKind::Bedrock {
            region: "us-east-1".into(),
            aws_profile: Some("work".into()),
        },
        None,
    );
    assert_eq!(s["env"]["CLAUDE_CODE_USE_BEDROCK"], "1");
    assert!(s["env"].get("AWS_BEARER_TOKEN_BEDROCK").is_none());
    assert_eq!(s["env"]["AWS_PROFILE"], "work");
    for name in CREDENTIALS
        .iter()
        .filter(|n| **n != "AWS_BEARER_TOKEN_BEDROCK")
    {
        assert!(blank(&s, name), "{name}");
    }
    for name in SWITCHES.iter().filter(|n| **n != "CLAUDE_CODE_USE_BEDROCK") {
        assert!(blank(&s, name), "{name}");
    }
    assert!(blank(&s, "ANTHROPIC_BASE_URL"));
    assert_eq!(s["apiKeyHelper"], "");
    assert_eq!(s["customHeadersHelper"], "");
}

#[test]
fn vertex_keeps_only_its_own_switch() {
    let s = start_settings(
        ProfileKind::Vertex {
            project_id: "proj".into(),
            region: "us-east5".into(),
        },
        None,
    );
    assert_eq!(s["env"]["CLAUDE_CODE_USE_VERTEX"], "1");
    assert_eq!(s["env"]["ANTHROPIC_VERTEX_PROJECT_ID"], "proj");
    for name in CREDENTIALS.iter() {
        assert!(blank(&s, name), "{name}");
    }
    for name in SWITCHES.iter().filter(|n| **n != "CLAUDE_CODE_USE_VERTEX") {
        assert!(blank(&s, name), "{name}");
    }
    assert!(blank(&s, "ANTHROPIC_BASE_URL"));
    assert_eq!(s["apiKeyHelper"], "");
    assert_eq!(s["customHeadersHelper"], "");
}

#[test]
fn isolation_leaves_settings_for_and_inherit_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let s = store(dir.path());
    let h = helper(dir.path());
    assert_eq!(s.settings_for_start("inherit", &h).unwrap(), None);
    let p = gateway("g1");
    let plain = settings_for(&p, &h).unwrap();
    assert!(plain.get("customHeadersHelper").is_none());
    assert!(plain["env"].get("ANTHROPIC_API_KEY").is_none());
}
