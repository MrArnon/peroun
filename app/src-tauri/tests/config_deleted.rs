mod config_common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use config_common::*;
use peroun_config::{ItemKind, Level};
use peroun_lib::config::deleted::{deleted_with, restore_deleted_with};
use peroun_lib::config::files;
use peroun_lib::config::rulings::record;
use peroun_lib::config::types::{
    ConfigState, MAX_DELETED_LISTED, TEXT_NO_BYPASS, TEXT_OTHER_CONFIG_DIR,
};
use serde_json::{Value, json};

const V1: &str = "{\n  \"model\": \"fake-v1\"\n}\n";
const AGENT: &str = "---\nname: fake-gone\ndescription: Fake agent\n---\n\nFake.\n";

fn to_value<T: serde::Serialize>(v: T) -> Value {
    serde_json::to_value(v).unwrap()
}

fn deleted_known(w: &World, known: &[PathBuf]) -> Vec<Value> {
    w.run_known(known, deleted_with)
        .unwrap_or_else(|e| panic!("deleted refused: {e}"))
        .into_iter()
        .map(to_value)
        .collect()
}

fn deleted(w: &World) -> Vec<Value> {
    deleted_known(w, &w.known)
}

fn paths(list: &[Value]) -> Vec<String> {
    list.iter()
        .map(|d| d["path"].as_str().unwrap().to_string())
        .collect()
}

fn entry_for<'a>(list: &'a [Value], path: &Path) -> &'a Value {
    list.iter()
        .find(|d| d["path"] == shown(path))
        .unwrap_or_else(|| panic!("{} not in {list:?}", path.display()))
}

// A file with one backup taken at `ms`, then removed.
fn gone(w: &World, path: &Path, text: &str, ms: u64) {
    put(path, text);
    w.state.backups.before(path, ms).unwrap();
    fs::remove_file(path).unwrap();
}

// The deleted file's id and its newest backup's id.
fn ids_of(w: &World, path: &Path) -> (String, String) {
    let list = deleted(w);
    let found = entry_for(&list, path);
    let id = found["id"].as_str().unwrap().to_string();
    let backup = found["backups"][0]["id"].as_str().unwrap().to_string();
    (id, backup)
}

fn restore(w: &World, deleted_id: &str, backup_id: &str) -> Result<Value, String> {
    w.run(|deps| restore_deleted_with(deps, deleted_id, backup_id))
        .map(to_value)
}

fn diff_lines(preview: &Value) -> Vec<Value> {
    preview["diff"]["hunks"]
        .as_array()
        .unwrap_or_else(|| panic!("no hunks: {preview}"))
        .iter()
        .flat_map(|h| h["lines"].as_array().unwrap().clone())
        .collect()
}

fn set_model(value: &str) -> Value {
    json!([{ "op": "set", "path": ["model"], "value": value }])
}

#[test]
fn deleted_files_are_listed_from_their_records() {
    let mut w = World::new();
    let user = w.settings_of("user");
    put(&user, V1);
    w.applied("user", set_model("fake-v2"));
    let v2 = read(&user);
    w.advance(1_000);
    let item = w.user_settings_id();
    let preview = w
        .run(|deps| files::delete_with(deps, &item))
        .map(to_value)
        .unwrap_or_else(|e| panic!("delete refused: {e}"));
    assert_eq!(w.save(&held_id(&preview))["kind"], "saved");
    assert!(!user.exists());
    let agent = w.config.join("agents").join("fake-gone.md");
    gone(&w, &agent, AGENT, START_MS - 5_000);

    let backups = w.state.backups.dir().to_path_buf();
    w.state = ConfigState::new(backups, w.base.join("data").join("agent-config.json"));
    let list = deleted(&w);
    assert_eq!(
        paths(&list),
        vec![shown(&user), shown(&agent)],
        "newest backup first"
    );
    let first = &list[0];
    assert_eq!(first["level"], "user", "{first}");
    assert_eq!(first["kind"], "settings", "{first}");
    assert!(
        first["label"].as_str().is_some_and(|l| !l.is_empty()),
        "{first}"
    );
    let times: Vec<&Value> = first["backups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| &b["ms"])
        .collect();
    assert_eq!(times, [&json!(START_MS + 1_000), &json!(START_MS)]);
    let newest = first["backups"][0]["id"].as_str().unwrap();
    assert_eq!(w.state.backups.read(&user, newest).unwrap(), v2.as_bytes());
    let entry = w.state.ids.entry(first["id"].as_str().unwrap()).unwrap();
    assert_eq!(entry.path, user);
    assert_eq!(entry.level, Level::User);
    assert_eq!(entry.kind, ItemKind::Settings);
    assert_eq!(list[1]["kind"], "agent");
    assert_eq!(list[1]["level"], "user");
    assert_eq!(list[1]["backups"].as_array().unwrap().len(), 1);

    put(&user, "{}\n");
    assert_eq!(paths(&deleted(&w)), vec![shown(&agent)]);
}

#[test]
fn deleted_list_is_capped() {
    let w = World::new();
    let n = count(MAX_DELETED_LISTED);
    let dir = w.config.join("agents");
    let name = |i: usize| dir.join(format!("fake-{i:05}.md"));
    for i in 0..=n {
        gone(&w, &name(i), "Fake.\n", START_MS + size(i));
    }
    let list = deleted(&w);
    assert_eq!(list.len(), n);
    assert_eq!(list[0]["path"], shown(&name(n)));
    assert!(
        list.iter().all(|d| d["path"] != shown(&name(0))),
        "the oldest was listed"
    );
}

#[test]
fn files_outside_the_roots_are_not_listed() {
    let w = World::new();
    let project = w
        .project
        .join(".claude")
        .join("agents")
        .join("fake-project.md");
    gone(&w, &project, AGENT, START_MS);
    let user = w.config.join("agents").join("fake-user.md");
    gone(&w, &user, AGENT, START_MS + 1);
    let outside = w.base.join("outside").join(".claude").join("settings.json");
    gone(&w, &outside, "{}\n", START_MS + 2);
    let dir = w.state.backups.dir().to_path_buf();
    fs::create_dir_all(dir.join("fake-no-record")).unwrap();
    put(&dir.join("fake-stray-file"), "fake\n");

    assert_eq!(paths(&deleted(&w)), vec![shown(&user), shown(&project)]);
    assert_eq!(paths(&deleted_known(&w, &[])), vec![shown(&user)]);
    record(
        &w.state.rulings,
        None,
        &[(w.settings_of("user"), Level::User, TEXT_OTHER_CONFIG_DIR)],
    );
    assert_eq!(paths(&deleted(&w)), vec![shown(&project)]);
}

#[test]
fn restore_deleted_creates_through_the_write_rule() {
    let w = World::new();
    let commands = w.config.join("commands");
    let path = commands.join("a").join("b").join("fake-cmd.md");
    let text = "---\ndescription: Fake command\n---\n\nFake body line.\n";
    gone(&w, &path, text, START_MS);
    fs::remove_dir_all(&commands).unwrap();
    let (id, backup) = ids_of(&w, &path);
    let kept = w.backups_of(&path);

    let preview = restore(&w, &id, &backup).unwrap_or_else(|e| panic!("{e}"));
    let lines = diff_lines(&preview);
    assert!(lines.iter().all(|l| l["op"] == "+"), "{preview}");
    let added: Vec<&str> = lines.iter().map(|l| l["text"].as_str().unwrap()).collect();
    assert_eq!(added, text.lines().collect::<Vec<_>>());
    assert!(!path.exists(), "written before its save");

    #[cfg(unix)]
    {
        let outside = w.base.join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::create_dir_all(&commands).unwrap();
        std::os::unix::fs::symlink(&outside, commands.join("a")).unwrap();
        let outcome = w.save_raw(&held_id(&preview));
        assert!(
            !matches!(&outcome, Ok(v) if v["kind"] == "saved"),
            "{outcome:?}"
        );
        assert_eq!(
            fs::read_dir(&outside).unwrap().count(),
            0,
            "made through a link"
        );
        fs::remove_file(commands.join("a")).unwrap();
        fs::remove_dir(&commands).unwrap();
    }

    let preview = restore(&w, &id, &backup).unwrap_or_else(|e| panic!("{e}"));
    let saved = w.save(&held_id(&preview));
    assert_eq!(saved["kind"], "saved", "{saved}");
    assert_eq!(fs::read(&path).unwrap(), text.as_bytes());
    assert!(fs::canonicalize(&path).unwrap().starts_with(&w.config));
    assert!(commands.join("a").join("b").is_dir());
    assert_eq!(
        w.backups_of(&path),
        kept,
        "a file that was not there was backed up"
    );
}

#[test]
fn restore_deleted_conflicts_when_a_file_appeared() {
    let w = World::new();
    let user = w.settings_of("user");
    gone(&w, &user, V1, START_MS);
    let (id, backup) = ids_of(&w, &user);
    let preview = restore(&w, &id, &backup).unwrap_or_else(|e| panic!("{e}"));
    let appeared = "{ \"model\": \"fake-appeared\" }\n";
    put(&user, appeared);
    assert_eq!(w.save(&held_id(&preview)), json!({ "kind": "conflict" }));
    assert_eq!(read(&user), appeared);
}

#[test]
fn restore_deleted_asks_for_code() {
    let w = World::new();
    let user = w.settings_of("user");
    let hooked = json!({ "hooks": { "PreToolUse": hook_group("echo fake-restored-hook") } });
    gone(
        &w,
        &user,
        &format!("{}\n", serde_json::to_string_pretty(&hooked).unwrap()),
        START_MS,
    );
    let (id, backup) = ids_of(&w, &user);
    let preview = restore(&w, &id, &backup).unwrap_or_else(|e| panic!("{e}"));
    w.consent.refuse_code.store(true, Ordering::SeqCst);
    assert_eq!(w.save(&held_id(&preview)), json!({ "kind": "cancelled" }));
    asked_once_with(&w, "echo fake-restored-hook");
    assert!(!user.exists(), "written after Cancel");
}

#[test]
fn restore_deleted_refuses_bypass() {
    let w = World::new();
    let user = w.settings_of("user");
    let bypass = "{\n  \"permissions\": { \"defaultMode\": \"bypassPermissions\" }\n}\n";
    gone(&w, &user, bypass, START_MS);
    let (id, backup) = ids_of(&w, &user);
    assert_refused_with(&restore(&w, &id, &backup), TEXT_NO_BYPASS);
    assert!(!user.exists());
}
