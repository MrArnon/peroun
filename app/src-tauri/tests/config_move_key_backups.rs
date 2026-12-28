mod config_common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use config_common::*;
use peroun_lib::ProfileStore;
use peroun_lib::config::move_key::move_key_with;
use peroun_lib::config::types::{ConfigDeps, ProfileKeys, TEXT_KEY_BACKUPS_LEFT, Written};
use peroun_lib::config::write;
use peroun_secrets::MemoryStore;
use serde_json::{Value, json};

const KEY: &str = "FAKE_KEY_moved-0000-not-real";
const OTHER: &str = "FAKE_KEY_other-0000-not-real";
const API: &str = "ANTHROPIC_API_KEY";

fn settings(value: &str, flag: &str) -> String {
    format!(
        "{{\n  \"model\": \"fake-model\",\n  \"env\": {{\n    \"{API}\": \"{value}\",\n    \"FAKE_FLAG\": \"{flag}\"\n  }}\n}}\n"
    )
}

struct Rig {
    w: World,
    profiles: ProfileStore,
}

impl Rig {
    fn new() -> Rig {
        let w = World::new();
        let file = w.base.join("data").join("profiles.json");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let profiles = ProfileStore::new(&file, Box::new(MemoryStore::new()));
        Rig { w, profiles }
    }

    fn user(&self) -> PathBuf {
        self.w.settings_of("user")
    }

    fn run<R>(&self, f: impl FnOnce(&ConfigDeps<'_>) -> R) -> R {
        let keys = ProfileKeys {
            profiles: &self.profiles,
        };
        let announce = |_: &Written| {};
        let deps = ConfigDeps {
            env: &self.w.env,
            known: &self.w.known,
            state: &self.w.state,
            viewer: &self.w.viewer,
            consent: &self.w.consent,
            live: &[],
            announce: &announce,
            now_ms: self.w.now.load(Ordering::SeqCst),
            keys: &keys,
        };
        f(&deps)
    }

    fn back_up(&self, text: &str, ms: u64) {
        put(&self.user(), text);
        self.w.state.backups.before(&self.user(), ms).unwrap();
    }

    fn put_backup(&self, bytes: &[u8], ms: u64) {
        self.back_up("{}\n", ms);
        let id = self.w.backups_of(&self.user())[0]["id"]
            .as_str()
            .unwrap()
            .to_string();
        self.w
            .state
            .backups
            .replace(&self.user(), &id, bytes)
            .unwrap();
    }

    fn move_and_save(&self) -> Value {
        let item = self.w.user_settings_id();
        let preview = self
            .run(|d| move_key_with(d, &item, API, "Fake moved key"))
            .map(|p| serde_json::to_value(p).unwrap())
            .unwrap();
        let id = held_id(&preview);
        let saved = self.run(|d| write::save_with(d, &id)).unwrap();
        serde_json::to_value(saved).unwrap()
    }

    fn backup_texts(&self) -> Vec<String> {
        let user = self.user();
        self.w
            .backups_of(&user)
            .iter()
            .map(|b| {
                let id = b["id"].as_str().unwrap();
                String::from_utf8(self.w.state.backups.read(&user, id).unwrap()).unwrap()
            })
            .collect()
    }
}

fn files_under(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files_under(&path, out);
        } else {
            out.push(path);
        }
    }
}

fn the_line(count: &str) -> String {
    let open = TEXT_KEY_BACKUPS_LEFT.find('{').unwrap();
    let close = TEXT_KEY_BACKUPS_LEFT.find('}').unwrap();
    format!(
        "{}{count}{}",
        &TEXT_KEY_BACKUPS_LEFT[..open],
        &TEXT_KEY_BACKUPS_LEFT[close + 1..]
    )
}

#[test]
fn the_value_comes_from_the_backup_of_the_read_bytes_when_the_clock_went_back() {
    let r = Rig::new();
    let later = settings(OTHER, "9");
    r.back_up(&later, START_MS + 10_000_000);
    put(&r.user(), &settings(KEY, "1"));
    r.w.advance(1_000);

    let saved = r.move_and_save();
    assert_eq!(saved["kind"], "saved", "{saved}");
    assert_eq!(saved["warning"], Value::Null, "{saved}");

    let mut all = Vec::new();
    files_under(r.w.state.backups.dir(), &mut all);
    for file in &all {
        let text = String::from_utf8_lossy(&fs::read(file).unwrap()).to_string();
        assert!(!text.contains(KEY), "{} holds the key", file.display());
    }
    assert!(r.backup_texts().contains(&later), "{:?}", r.backup_texts());
}

#[test]
fn an_unparsable_backup_counts_as_holding_the_key() {
    let r = Rig::new();
    let escaped = KEY.replace('_', "\\u005f");
    let broken = format!("{{\n  \"env\": {{\n    \"{API}\": \"{escaped}\"\n");
    r.put_backup(broken.as_bytes(), START_MS + 1);
    put(&r.user(), &settings(KEY, "1"));
    r.w.advance(1_000);

    let saved = r.move_and_save();
    assert_eq!(saved["kind"], "saved", "{saved}");
    assert_eq!(saved["warning"], json!(the_line("1")), "{saved}");
    assert!(r.backup_texts().contains(&broken));
}

#[test]
fn a_blank_backup_is_clean() {
    let r = Rig::new();
    r.put_backup(b"  \n", START_MS + 1);
    put(&r.user(), &settings(KEY, "1"));
    r.w.advance(1_000);

    let saved = r.move_and_save();
    assert_eq!(saved["kind"], "saved", "{saved}");
    assert_eq!(saved["warning"], Value::Null, "{saved}");
}
