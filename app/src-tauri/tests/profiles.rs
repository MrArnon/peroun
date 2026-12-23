use std::fs;
use std::path::{Path, PathBuf};

use peroun_lib::{Models, Profile, ProfileKind, ProfileStore, settings_for};
use peroun_secrets::MemoryStore;
use serde_json::json;

fn profile(id: &str, name: &str, kind: ProfileKind) -> Profile {
    Profile {
        id: id.into(),
        name: name.into(),
        kind,
        models: None,
        default_model: None,
        has_secret: false,
    }
}

fn helper() -> PathBuf {
    PathBuf::from("/opt/peroun/peroun-key")
}

fn store_in(dir: &Path) -> ProfileStore {
    ProfileStore::new(&dir.join("profiles.json"), Box::new(MemoryStore::new()))
}

#[test]
fn settings_inherit_is_none() {
    let p = profile("inherit", "Inherit", ProfileKind::Inherit);
    assert_eq!(settings_for(&p, &helper()), None);
}

#[test]
fn settings_api_key_and_gateway_use_helper() {
    let api = profile("k1", "Direct", ProfileKind::AnthropicApiKey);
    assert_eq!(
        settings_for(&api, &helper()),
        Some(json!({
            "env": { "ANTHROPIC_BASE_URL": "https://api.anthropic.com" },
            "apiKeyHelper": "\"/opt/peroun/peroun-key\" k1",
        }))
    );
    let gw = profile(
        "g1",
        "Work gateway",
        ProfileKind::Gateway {
            base_url: "https://gateway.example.test/v1".into(),
        },
    );
    assert_eq!(
        settings_for(&gw, &helper()),
        Some(json!({
            "env": { "ANTHROPIC_BASE_URL": "https://gateway.example.test/v1" },
            "apiKeyHelper": "\"/opt/peroun/peroun-key\" g1",
        }))
    );
}

#[test]
fn settings_bedrock_env() {
    let with_profile = profile(
        "b1",
        "Bedrock",
        ProfileKind::Bedrock {
            region: "us-east-1".into(),
            aws_profile: Some("dev".into()),
        },
    );
    assert_eq!(
        settings_for(&with_profile, &helper()),
        Some(json!({
            "env": {
                "CLAUDE_CODE_USE_BEDROCK": "1",
                "AWS_REGION": "us-east-1",
                "AWS_PROFILE": "dev",
            }
        }))
    );
    let without = profile(
        "b2",
        "Bedrock plain",
        ProfileKind::Bedrock {
            region: "eu-west-1".into(),
            aws_profile: None,
        },
    );
    assert_eq!(
        settings_for(&without, &helper()),
        Some(json!({
            "env": { "CLAUDE_CODE_USE_BEDROCK": "1", "AWS_REGION": "eu-west-1" }
        }))
    );
}

#[test]
fn settings_vertex_env() {
    let p = profile(
        "v1",
        "Vertex",
        ProfileKind::Vertex {
            project_id: "demo-project".into(),
            region: "us-east5".into(),
        },
    );
    assert_eq!(
        settings_for(&p, &helper()),
        Some(json!({
            "env": {
                "CLAUDE_CODE_USE_VERTEX": "1",
                "CLOUD_ML_REGION": "us-east5",
                "ANTHROPIC_VERTEX_PROJECT_ID": "demo-project",
            }
        }))
    );
}

#[test]
fn models_set_default_model_env() {
    let mut p = profile("k1", "Direct", ProfileKind::AnthropicApiKey);
    p.models = Some(Models {
        opus: Some("opus-test".into()),
        sonnet: Some("sonnet-test".into()),
        haiku: Some("haiku-test".into()),
    });
    let s = settings_for(&p, &helper()).unwrap();
    assert_eq!(s["env"]["ANTHROPIC_DEFAULT_OPUS_MODEL"], "opus-test");
    assert_eq!(s["env"]["ANTHROPIC_DEFAULT_SONNET_MODEL"], "sonnet-test");
    assert_eq!(s["env"]["ANTHROPIC_DEFAULT_HAIKU_MODEL"], "haiku-test");

    p.models = Some(Models {
        opus: None,
        sonnet: Some("sonnet-test".into()),
        haiku: None,
    });
    let s = settings_for(&p, &helper()).unwrap();
    assert_eq!(s["env"]["ANTHROPIC_DEFAULT_SONNET_MODEL"], "sonnet-test");
    assert!(s["env"].get("ANTHROPIC_DEFAULT_OPUS_MODEL").is_none());
    assert!(s["env"].get("ANTHROPIC_DEFAULT_HAIKU_MODEL").is_none());
}

#[test]
fn helper_path_is_quoted() {
    let p = profile(
        "g1",
        "Gateway",
        ProfileKind::Gateway {
            base_url: "https://gateway.example.test".into(),
        },
    );
    let s = settings_for(&p, Path::new("/tmp/with space/peroun-key")).unwrap();
    assert_eq!(s["apiKeyHelper"], "\"/tmp/with space/peroun-key\" g1");
}

#[test]
fn profiles_file_has_no_secrets() {
    let dir = tempfile::tempdir().unwrap();
    let store = store_in(dir.path());
    let p = profile(
        "g1",
        "Gateway",
        ProfileKind::Gateway {
            base_url: "https://gateway.example.test".into(),
        },
    );
    store.save(p, Some("sk-test-not-real".into())).unwrap();
    let text = fs::read_to_string(dir.path().join("profiles.json")).unwrap();
    assert!(text.contains("g1"));
    assert!(!text.contains("sk-test-not-real"));
}

#[cfg(unix)]
#[test]
fn profiles_file_mode_0600() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let store = store_in(dir.path());
    store
        .save(profile("k1", "Direct", ProfileKind::AnthropicApiKey), None)
        .unwrap();
    let mode = fs::metadata(dir.path().join("profiles.json"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn inherit_cannot_be_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let store = store_in(dir.path());
    assert!(store.delete("inherit").is_err());
    let list = store.list().unwrap();
    assert_eq!(list[0].id, "inherit");
    assert_eq!(list[0].kind, ProfileKind::Inherit);
}

#[test]
fn missing_secret_start_error_names_profile() {
    let dir = tempfile::tempdir().unwrap();
    let store = store_in(dir.path());
    store
        .save(
            profile(
                "g1",
                "Work gateway",
                ProfileKind::Gateway {
                    base_url: "https://gateway.example.test".into(),
                },
            ),
            None,
        )
        .unwrap();
    assert_eq!(
        store.require_secret("g1").unwrap_err(),
        "Profile Work gateway has no key saved"
    );

    store
        .save(
            profile(
                "g1",
                "Work gateway",
                ProfileKind::Gateway {
                    base_url: "https://gateway.example.test".into(),
                },
            ),
            Some("sk-test-not-real".into()),
        )
        .unwrap();
    store.require_secret("g1").unwrap();

    store
        .save(
            profile(
                "b1",
                "Bedrock",
                ProfileKind::Bedrock {
                    region: "us-east-1".into(),
                    aws_profile: None,
                },
            ),
            None,
        )
        .unwrap();
    store.require_secret("b1").unwrap();
    store.require_secret("inherit").unwrap();
}
