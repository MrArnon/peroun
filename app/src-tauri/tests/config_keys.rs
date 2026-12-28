mod config_common;

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use config_common::*;
use peroun_lib::config::backups::Backups;
use peroun_lib::config::types::{ConfigDeps, KeyStore, NoKeys, ProfileKeys, Written};
use peroun_lib::{Profile, ProfileKind, ProfileStore};
use peroun_secrets::MemoryStore;

const KEY: &str = "sk-fake-not-real-0000";
const MCP_ENTRY: &str = "mcp-0123456789abcdef01234567";

fn profile(id: &str) -> Profile {
    Profile {
        id: id.into(),
        name: "Fake moved key".into(),
        kind: ProfileKind::AnthropicApiKey,
        models: None,
        default_model: None,
        has_secret: false,
    }
}

fn store_in(dir: &Path) -> ProfileStore {
    ProfileStore::new(&dir.join("profiles.json"), Box::new(MemoryStore::new()))
}

fn listed(store: &ProfileStore) -> Vec<String> {
    store.list().unwrap().into_iter().map(|p| p.id).collect()
}

fn quiet(_: &Written) {}

#[test]
fn config_deps_carry_a_key_store() {
    let w = World::new();
    let store = store_in(&w.base);
    let keys = ProfileKeys { profiles: &store };
    let deps = ConfigDeps {
        env: &w.env,
        known: &w.known,
        state: &w.state,
        viewer: &w.viewer,
        consent: &w.consent,
        live: &[],
        announce: &quiet,
        now_ms: w.now.load(Ordering::SeqCst),
        keys: &keys,
    };
    deps.keys.save_key(profile("p-fake-1"), KEY).unwrap();
    assert_eq!(deps.keys.read_key("p-fake-1"), Ok(Some(KEY.to_string())));
    assert!(listed(&store).contains(&"p-fake-1".to_string()));

    let none = ConfigDeps {
        keys: &NoKeys,
        ..deps
    };
    assert!(none.keys.read_key("p-fake-1").is_err());
}

#[test]
fn key_store_round_trips_through_profiles() {
    let tmp = tempfile::tempdir().unwrap();
    let store = store_in(tmp.path());
    let keys = ProfileKeys { profiles: &store };
    let text = |p: &Path| fs::read_to_string(p).unwrap_or_default();

    keys.save_key(profile("p-fake-1"), KEY).unwrap();
    assert!(listed(&store).contains(&"p-fake-1".to_string()));
    assert_eq!(keys.read_key("p-fake-1"), Ok(Some(KEY.to_string())));
    assert!(
        !text(&tmp.path().join("profiles.json")).contains(KEY),
        "the key stays out of the profiles file"
    );
    assert_eq!(keys.read_key("p-fake-unknown"), Ok(None));
    assert!(keys.read_key(MCP_ENTRY).is_err(), "not a profile key id");
    assert!(keys.read_key("").is_err());

    keys.forget("p-fake-1").unwrap();
    assert!(!listed(&store).contains(&"p-fake-1".to_string()));
    assert_eq!(keys.read_key("p-fake-1"), Ok(None));

    let other = tempfile::tempdir().unwrap();
    let separate = store_in(other.path());
    ProfileKeys {
        profiles: &separate,
    }
    .save_key(profile("p-fake-2"), KEY)
    .unwrap();
    assert_eq!(keys.read_key("p-fake-2"), Ok(None), "one store per wrapper");

    for result in [
        NoKeys.save_key(profile("p-fake-3"), KEY),
        NoKeys.read_key("p-fake-3").map(|_| ()),
        NoKeys.forget("p-fake-3"),
    ] {
        assert_eq!(result, Err("Not available".to_string()));
    }
    assert!(!listed(&store).contains(&"p-fake-3".to_string()));
}

// Every file under `dir` with its bytes.
fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(at) = todo.pop() {
        let Ok(entries) = fs::read_dir(&at) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                todo.push(path);
            } else {
                out.insert(path.clone(), fs::read(&path).unwrap());
            }
        }
    }
    out
}

#[cfg(unix)]
fn folder_modes(files: &BTreeMap<PathBuf, Vec<u8>>) -> BTreeMap<PathBuf, u32> {
    use std::os::unix::fs::PermissionsExt;
    files
        .keys()
        .filter_map(|p| p.parent())
        .map(|p| {
            let mode = fs::metadata(p).unwrap().permissions().mode() & 0o777;
            (p.to_path_buf(), mode)
        })
        .collect()
}

fn ids(backups: &Backups, path: &Path) -> Vec<String> {
    backups.list(path).into_iter().map(|b| b.id).collect()
}

#[test]
fn backups_replace_in_place() {
    let tmp = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(tmp.path()).unwrap();
    let dir = base.join("backups");
    let backups = Backups::new(dir.clone());
    let file = base.join("config").join("settings.json");
    let versions = [
        "{ \"env\": { \"ANTHROPIC_API_KEY\": \"sk-fake-one\" } }\n",
        "{ \"model\": \"fake-two\" }\n",
        "{ \"model\": \"fake-three\" }\n",
    ];
    for (i, text) in versions.iter().enumerate() {
        put(&file, text);
        backups.before(&file, 1_000 + size(i)).unwrap();
    }
    let before = ids(&backups, &file);
    assert_eq!(before.len(), 3, "{before:?}");
    let oldest = before[2].clone();
    assert_eq!(
        backups.read(&file, &oldest).unwrap(),
        versions[0].as_bytes()
    );

    #[cfg(unix)]
    let modes = folder_modes(&snapshot(&dir));
    let cleaned = b"{ \"env\": {} }\n";
    backups.replace(&file, &oldest, cleaned).unwrap();
    assert_eq!(backups.read(&file, &oldest).unwrap(), cleaned);
    assert_eq!(ids(&backups, &file), before, "ids and order are kept");
    assert_eq!(
        backups.read(&file, &before[0]).unwrap(),
        versions[2].as_bytes()
    );
    assert_eq!(
        backups.read(&file, &before[1]).unwrap(),
        versions[1].as_bytes()
    );
    let all = snapshot(&dir);
    assert!(
        all.values()
            .all(|b| !String::from_utf8_lossy(b).contains("sk-fake-one")),
        "the old bytes are gone"
    );
    assert_eq!(read(&file), versions[2], "the file itself is untouched");

    #[cfg(unix)]
    assert_eq!(folder_modes(&all), modes, "folder permissions are kept");

    let kept = snapshot(&dir);
    for bad in [
        "1-fake-unknown",
        "",
        "../settings.json",
        "a/b",
        "..",
        &format!("{oldest}/x"),
    ] {
        let err = backups.replace(&file, bad, b"fake").unwrap_err();
        assert_eq!(err.kind(), ErrorKind::NotFound, "{bad:?}");
        assert_eq!(snapshot(&dir), kept, "{bad:?} wrote nothing");
    }
    let other = base.join("config").join("other.json");
    let err = backups.replace(&other, &oldest, b"fake").unwrap_err();
    assert_eq!(err.kind(), ErrorKind::NotFound);
    assert_eq!(snapshot(&dir), kept);
    assert!(!other.exists());
}
