use std::fs;
use std::path::Path;

use peroun_lib::{AccountSignIn, Profile, ProfileKind, ProfileStore};
use peroun_secrets::MemoryStore;
use serde_json::{Value, json};

const REFUSED: &str = "This kind of connection is not available yet";

fn store_in(dir: &Path) -> ProfileStore {
    ProfileStore::new(&dir.join("profiles.json"), Box::new(MemoryStore::new()))
}

fn profile(id: &str, kind: ProfileKind) -> Profile {
    Profile {
        id: id.into(),
        name: "Fake connection".into(),
        kind,
        models: None,
        default_model: None,
        has_secret: false,
    }
}

fn gateway() -> ProfileKind {
    ProfileKind::Gateway {
        base_url: "https://gateway.example.invalid/v1".into(),
    }
}

// The saved entry of `id`, wherever the file keeps its list.
fn entry_mut<'a>(file: &'a mut Value, id: &str) -> &'a mut Value {
    let list = match file {
        Value::Array(_) => file,
        Value::Object(map) => map
            .values_mut()
            .find(|v| {
                v.as_array()
                    .is_some_and(|a| a.iter().any(|e| e["id"] == id))
            })
            .expect("the file keeps a list of connections"),
        _ => panic!("an unexpected profiles file"),
    };
    list.as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|e| e["id"] == id)
        .expect("the saved connection is in the file")
}

#[test]
fn account_kind_is_refused_until_its_lane() {
    let tmp = tempfile::tempdir().unwrap();
    let store = store_in(tmp.path());
    for sign_in in [AccountSignIn::Subscription, AccountSignIn::Organization] {
        let kind = ProfileKind::Account { sign_in };
        assert_eq!(
            store
                .save(profile("acct-fake-1", kind), None)
                .err()
                .as_deref(),
            Some(REFUSED)
        );
    }
    assert!(store.list().unwrap().iter().all(|p| p.id != "acct-fake-1"));

    store.save(profile("acct-fake-1", gateway()), None).unwrap();
    let path = tmp.path().join("profiles.json");
    let mut file: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    let entry = entry_mut(&mut file, "acct-fake-1");
    let account = json!({ "type": "account", "signIn": "organization" });
    if entry.get("kind").is_some_and(Value::is_object) {
        entry["kind"] = account;
    } else {
        let map = entry.as_object_mut().unwrap();
        assert!(
            map.contains_key("type"),
            "the kind is tagged by type: {map:?}"
        );
        map.remove("baseUrl");
        map.extend(account.as_object().unwrap().clone());
    }
    fs::write(&path, serde_json::to_string(&file).unwrap()).unwrap();

    let listed = store_in(tmp.path()).list().unwrap();
    let account = listed
        .iter()
        .find(|p| p.id == "acct-fake-1")
        .expect("a saved account connection is decoded and listed");
    assert_eq!(
        account.kind,
        ProfileKind::Account {
            sign_in: AccountSignIn::Organization
        }
    );
}

#[test]
fn account_stubs_answer_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let store = store_in(tmp.path());
    store.save(profile("g-fake-1", gateway()), None).unwrap();
    for id in ["inherit", "g-fake-1", "acct-fake-unknown"] {
        assert_eq!(store.config_dir_for(id), None, "{id}");
    }
    assert!(store.account_roots().is_empty());

    let account =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/agents/account.rs"))
            .unwrap();
    assert!(account.contains("notChecked") || account.contains("NotChecked"));
    assert!(account.contains("NOT_AVAILABLE") || account.contains("Not available yet"));
}
