use std::fs;
use std::path::{Path, PathBuf};

use peroun_lib::{Models, Profile, ProfileKind, ProfileStore, settings_for};
use peroun_secrets::MemoryStore;

fn helper() -> PathBuf {
    PathBuf::from("/opt/peroun/peroun-key")
}

fn store_in(dir: &Path) -> ProfileStore {
    ProfileStore::new(&dir.join("profiles.json"), Box::new(MemoryStore::new()))
}

fn gateway(default_model: Option<&str>, models: Option<Models>) -> Profile {
    Profile {
        id: "g1".into(),
        name: "Work gateway".into(),
        kind: ProfileKind::Gateway {
            base_url: "https://gateway.example.test/v1".into(),
        },
        models,
        default_model: default_model.map(String::from),
        has_secret: false,
    }
}

#[test]
fn default_model_is_emitted_as_the_model_setting() {
    let s = settings_for(&gateway(Some("model-test-1"), None), &helper()).unwrap();
    assert_eq!(s["model"], "model-test-1");
}

#[test]
fn no_default_model_emits_no_model_setting() {
    let s = settings_for(&gateway(None, None), &helper()).unwrap();
    assert!(s.get("model").is_none());
}

#[test]
fn default_model_round_trips_through_the_store() {
    let dir = tempfile::tempdir().unwrap();
    let store = store_in(dir.path());
    store
        .save(
            gateway(Some("model-test-1"), None),
            Some("sk-test-not-real".into()),
        )
        .unwrap();
    let list = store.list().unwrap();
    let saved = list.iter().find(|p| p.id == "g1").unwrap();
    assert_eq!(saved.default_model.as_deref(), Some("model-test-1"));
    let text = fs::read_to_string(dir.path().join("profiles.json")).unwrap();
    assert!(!text.contains("sk-test-not-real"));
}

#[test]
fn old_profiles_keep_tiers() {
    let dir = tempfile::tempdir().unwrap();
    let store = store_in(dir.path());
    let tiers = Models {
        opus: Some("opus-test".into()),
        sonnet: Some("sonnet-test".into()),
        haiku: Some("haiku-test".into()),
    };
    let mut value = serde_json::to_value([gateway(None, Some(tiers))]).unwrap();
    for entry in value.as_array_mut().unwrap() {
        let obj = entry.as_object_mut().unwrap();
        obj.retain(|k, _| !k.to_lowercase().replace('_', "").contains("defaultmodel"));
    }
    fs::write(
        dir.path().join("profiles.json"),
        serde_json::to_string(&value).unwrap(),
    )
    .unwrap();

    let list = store.list().unwrap();
    let old = list.iter().find(|p| p.id == "g1").unwrap();
    assert_eq!(old.default_model, None);
    let models = old.models.as_ref().unwrap();
    assert_eq!(models.opus.as_deref(), Some("opus-test"));
    assert_eq!(models.sonnet.as_deref(), Some("sonnet-test"));
    assert_eq!(models.haiku.as_deref(), Some("haiku-test"));

    let s = settings_for(old, &helper()).unwrap();
    assert_eq!(s["env"]["ANTHROPIC_DEFAULT_OPUS_MODEL"], "opus-test");
    assert_eq!(s["env"]["ANTHROPIC_DEFAULT_SONNET_MODEL"], "sonnet-test");
    assert_eq!(s["env"]["ANTHROPIC_DEFAULT_HAIKU_MODEL"], "haiku-test");
    assert!(s.get("model").is_none());
}
