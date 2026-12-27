mod config_common;

use std::fs;
use std::path::Path;

use config_common::*;
use peroun_config::{ItemKind, Level};
use peroun_edit::text::hash_hex;
use peroun_lib::config::backups::Backups;
use peroun_lib::config::files;
use peroun_lib::config::types::{BACKUPS_PER_FILE, MAX_BACKUP_BYTES, TEXT_OUTSIDE};
use serde_json::{Value, json};

const V1: &str = "{\n  \"model\": \"fake-v1\"\n}\n";

fn listed(backups: &Backups, path: &Path) -> Vec<Value> {
    backups
        .list(path)
        .into_iter()
        .map(|b| serde_json::to_value(b).unwrap())
        .collect()
}

fn id_of(backup: &Value) -> &str {
    backup["id"].as_str().unwrap()
}

fn delete(w: &World, item: &str) -> Value {
    w.run(|deps| files::delete_with(deps, item))
        .map(|p| serde_json::to_value(p).unwrap())
        .unwrap_or_else(|e| panic!("delete refused: {e}"))
}

#[cfg(unix)]
fn mode(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn deletes_keep_a_backup() {
    let w = World::new();
    let user = w.settings_of("user");
    put(&user, V1);
    let item = w.user_settings_id();
    let preview = delete(&w, &item);
    assert_eq!(w.save(&held_id(&preview))["kind"], "saved");
    assert!(!user.exists());
    let backups = w.backups_by_id(&item);
    assert_eq!(backups.len(), 1, "{backups:?}");
    assert_eq!(backups[0]["bytes"], V1.len());
    assert_eq!(
        w.state.backups.read(&user, id_of(&backups[0])).unwrap(),
        V1.as_bytes()
    );

    let preview = w.restore(&item, id_of(&backups[0])).unwrap();
    assert_eq!(w.save(&held_id(&preview))["kind"], "saved");
    assert_eq!(read(&user), V1);

    let agent = w.config.join("agents").join("reviewer.md");
    let text = "---\nname: reviewer\ndescription: Fake reviewer\n---\n\nFake.\n";
    put(&agent, text);
    let item = w.issue(&agent, Level::User, ItemKind::Agent, None);
    let preview = delete(&w, &item);
    assert_eq!(w.save(&held_id(&preview))["kind"], "saved");
    assert!(!agent.exists());
    let backups = w.backups_by_id(&item);
    assert_eq!(
        w.state.backups.read(&agent, id_of(&backups[0])).unwrap(),
        text.as_bytes()
    );
}

#[test]
fn backups_are_made_before_each_write() {
    let w = World::new();
    let user = w.settings_of("user");
    put(&user, V1);
    w.applied(
        "user",
        json!([{ "op": "set", "path": ["model"], "value": "fake-v2" }]),
    );
    let v2 = read(&user);
    let list = w.backups_of(&user);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["ms"], START_MS);
    assert_eq!(list[0]["bytes"], V1.len());
    assert_eq!(
        w.state.backups.read(&user, id_of(&list[0])).unwrap(),
        V1.as_bytes()
    );

    let dir = w.base.join("data").join("config-backups");
    assert_eq!(w.state.backups.dir(), dir.as_path());
    let folder = dir.join(&hash_hex(s(&user).as_bytes())[..16]);
    assert_eq!(read(&folder.join("path")), s(&user));
    assert!(folder.join(format!("{}.bak", id_of(&list[0]))).is_file());
    #[cfg(unix)]
    {
        assert_eq!(mode(&dir), 0o700);
        assert_eq!(mode(&folder), 0o700);
        assert_eq!(
            mode(&folder.join(format!("{}.bak", id_of(&list[0])))),
            0o600
        );
        assert_eq!(mode(&folder.join("path")), 0o600);
    }

    w.advance(1_000);
    let item = w.user_settings_id();
    let preview = w.restore(&item, id_of(&list[0])).unwrap();
    assert_eq!(w.save(&held_id(&preview))["kind"], "saved");
    assert_eq!(read(&user), V1);
    let list = w.backups_of(&user);
    assert_eq!(list.len(), 2);
    assert_eq!(list[0]["ms"], START_MS + 1_000);
    assert_eq!(
        w.state.backups.read(&user, id_of(&list[0])).unwrap(),
        v2.as_bytes()
    );

    w.advance(1_000);
    let preview = delete(&w, &item);
    assert_eq!(w.save(&held_id(&preview))["kind"], "saved");
    assert!(!user.exists());
    let list = w.backups_by_id(&item);
    assert_eq!(list.len(), 3);
    assert_eq!(
        w.state.backups.read(&user, id_of(&list[0])).unwrap(),
        V1.as_bytes()
    );
}

#[test]
fn equal_backups_are_not_repeated() {
    let tmp = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(tmp.path()).unwrap();
    let backups = Backups::new(base.join("backups"));
    let file = base.join("config").join("settings.json");
    backups.before(&file, 1).unwrap();
    assert!(
        listed(&backups, &file).is_empty(),
        "a missing file was copied"
    );

    put(&file, V1);
    backups.before(&file, 2).unwrap();
    backups.before(&file, 3).unwrap();
    assert_eq!(listed(&backups, &file).len(), 1);

    put(&file, "{}\n");
    backups.before(&file, 3).unwrap();
    put(&file, "{ }\n");
    backups.before(&file, 3).unwrap();
    let list = listed(&backups, &file);
    assert_eq!(list.len(), 3, "{list:?}");
    let ids: Vec<&str> = list.iter().map(id_of).collect();
    assert_ne!(ids[0], ids[1]);
    assert!(ids[..2].iter().all(|id| id.starts_with('3')), "{ids:?}");
    assert_eq!(backups.read(&file, ids[0]).unwrap(), b"{ }\n");
    assert_eq!(list[2]["ms"], 2);
}

fn store() -> (tempfile::TempDir, std::path::PathBuf, Backups) {
    let tmp = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(tmp.path()).unwrap();
    let backups = Backups::new(base.join("backups"));
    (tmp, base, backups)
}

fn fill(path: &Path, byte: u8, len: u64) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![byte; usize::try_from(len).unwrap()]).unwrap();
}

#[test]
fn backups_are_pruned_by_count_and_bytes() {
    let (_tmp, base, backups) = store();
    let file = base.join("config").join("settings.json");
    let per_file = count(BACKUPS_PER_FILE);
    for i in 0..per_file {
        put(&file, &format!("{{ \"model\": \"fake-{i}\" }}\n"));
        backups.before(&file, 1_000 + size(i)).unwrap();
    }
    assert_eq!(listed(&backups, &file).len(), per_file);
    put(&file, "{ \"model\": \"fake-last\" }\n");
    backups.before(&file, 5_000).unwrap();
    let list = listed(&backups, &file);
    assert_eq!(list.len(), per_file);
    assert_eq!(list[0]["ms"], 5_000);
    assert!(list.iter().all(|b| b["ms"] != 1_000), "the oldest stayed");

    let (_tmp, base, backups) = store();
    let max = size(MAX_BACKUP_BYTES);
    let [a, b, c, d] = ["a", "b", "c", "d"].map(|n| base.join("config").join(format!("{n}.md")));
    fill(&a, b'a', max / 2);
    fill(&b, b'b', max - max / 2 - 10);
    fill(&c, b'c', 10);
    fill(&d, b'd', 1);
    for (i, path) in [&a, &b, &c].into_iter().enumerate() {
        backups.before(path, 10 + size(i)).unwrap();
    }
    for path in [&a, &b, &c] {
        assert_eq!(listed(&backups, path).len(), 1, "pruned at the limit");
    }
    backups.before(&d, 20).unwrap();
    assert!(
        listed(&backups, &a).is_empty(),
        "the oldest stayed past the limit"
    );
    for path in [&b, &c, &d] {
        assert_eq!(listed(&backups, path).len(), 1);
    }
}

#[test]
fn pruning_keeps_the_newest_backup() {
    let (_tmp, base, backups) = store();
    let small: Vec<_> = (0..3)
        .map(|i| base.join("config").join("agents").join(format!("s{i}.md")))
        .collect();
    for (i, path) in small.iter().enumerate() {
        put(path, "fake small\n");
        backups.before(path, 1 + size(i)).unwrap();
    }
    let large = base.join("config").join("CLAUDE.md");
    fill(&large, b'x', size(MAX_BACKUP_BYTES));
    backups.before(&large, 100).unwrap();
    let kept = listed(&backups, &large);
    assert_eq!(kept.len(), 1, "the backup just made went");
    assert_eq!(kept[0]["bytes"], size(MAX_BACKUP_BYTES));
    for path in &small {
        assert!(listed(&backups, path).is_empty(), "{}", path.display());
    }
}

#[test]
fn restore_goes_through_the_write_rule() {
    let w = World::new();
    let user = w.settings_of("user");
    put(&user, V1);
    w.applied(
        "user",
        json!([{ "op": "set", "path": ["model"], "value": "fake-v2" }]),
    );
    let v2 = read(&user);
    let item = w.user_settings_id();
    let backups = w.backups_by_id(&item);
    w.advance(1_000);
    let preview = w.restore(&item, id_of(&backups[0])).unwrap();
    assert!(preview["previewId"].is_string(), "{preview}");
    assert!(
        preview["problems"].as_array().unwrap().is_empty(),
        "{preview}"
    );
    assert_eq!(read(&user), v2, "the restore wrote before its save");
    assert_eq!(w.save(&held_id(&preview))["kind"], "saved");
    assert_eq!(read(&user), V1);
    let after = w.backups_by_id(&item);
    assert_eq!(after.len(), 2);
    assert_eq!(
        w.state.backups.read(&user, id_of(&after[0])).unwrap(),
        v2.as_bytes()
    );
    assert!(w.notices().len() >= 2);

    let outside = w.base.join("outside").join("settings.json");
    put(&outside, V1);
    w.state.backups.before(&outside, START_MS).unwrap();
    put(&outside, "{}\n");
    let item = w.issue(&outside, Level::User, ItemKind::Settings, None);
    let id = w.state.backups.list(&outside)[0].id.clone();
    assert_refused_with(&w.restore(&item, &id), TEXT_OUTSIDE);
    assert_eq!(read(&outside), "{}\n");
}

fn saves_nowhere(w: &World) {
    let user = w.settings_of("user");
    put(&user, V1);
    let id = w.preview(
        "user",
        json!([{ "op": "set", "path": ["model"], "value": "fake-v2" }]),
    );
    assert_refused_with(&w.save_raw(&id), NOT_SAVED);
    assert_eq!(read(&user), V1);
    assert!(!w.state.backups.dir().exists(), "a backup was written");
    assert!(w.notices().is_empty());
}

#[test]
fn backups_stay_out_of_the_config_dir() {
    saves_nowhere(&World::with_backups(|b| {
        b.join("config").join("config-backups")
    }));
    saves_nowhere(&World::with_backups(|b| {
        b.join("home")
            .join("work")
            .join("alpha")
            .join(".claude")
            .join("backups")
    }));

    let mut w = World::with_backups(|b| {
        b.join("home")
            .join("app-data")
            .join("peroun")
            .join("config-backups")
    });
    w.known.push(w.home.clone());
    let user = w.settings_of("user");
    put(&user, V1);
    w.applied(
        "user",
        json!([{ "op": "set", "path": ["model"], "value": "fake-v2" }]),
    );
    assert!(read(&user).contains("fake-v2"));
    assert_eq!(w.backups_of(&user).len(), 1);
    assert!(w.state.backups.dir().starts_with(&w.home));
}
