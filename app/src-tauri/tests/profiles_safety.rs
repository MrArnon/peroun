use std::fs;
use std::path::Path;

use peroun_lib::{Profile, ProfileKind, ProfileStore};
use peroun_secrets::MemoryStore;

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

#[test]
fn helper_path_with_shell_characters_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let s = store(dir.path());
    s.save(gateway("g1"), Some("k".into())).unwrap();
    for name in ["a$(x)", "a`x`", "a\"b", "a;b", "a%b", "a'b"] {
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
