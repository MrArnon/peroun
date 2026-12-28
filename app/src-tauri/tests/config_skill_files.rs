mod config_common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use config_common::*;
use peroun_config::applies::Category;
use peroun_config::{ItemKind, Level};
use peroun_lib::ResolvedPaths;
use peroun_lib::config::files;
use peroun_lib::config::overview::{OverviewDeps, overview_with};
use peroun_lib::config::types::{ConfigDeps, ConfigProvenance, NoKeys, TEXT_EXISTS, Written};
use peroun_lib::editor::WriteEnds;
use peroun_lib::editor::save::editor_save_routed;
use serde_json::Value;

const SKILL: &str = "---\nname: demo\ndescription: Fake skill\n---\nFake body.\n";
const OLD: &str = "#!/bin/sh\necho fake-old\n";
const USER_ONLY: &str = "Keyboard settings live at the user level only";

fn grant_in(w: &World, path: &Path, folder: &Path) -> String {
    let (id, _granted) = w
        .viewer
        .admit(&s(path), &ResolvedPaths::new(8), &[folder.to_path_buf()])
        .unwrap_or_else(|e| panic!("admit refused: {e}"));
    w.viewer.record_kind(&id, view_kind(path));
    id
}

// A skill folder under `dot` with `scripts/check.sh` holding `OLD`.
fn skill_in(dot: &Path) -> PathBuf {
    let demo = dot.join("skills").join("demo");
    put(&demo.join("SKILL.md"), SKILL);
    let check = demo.join("scripts").join("check.sh");
    put(&check, OLD);
    check
}

fn backed_up(w: &World, path: &Path, old: &str) -> bool {
    w.backups_of(path).iter().any(|b| {
        let id = b["id"].as_str().unwrap();
        w.state.backups.read(path, id).unwrap() == old.as_bytes()
    })
}

fn routed(w: &World, path: &Path, kind: ItemKind, level: Level, folder: Option<&Path>) {
    match w.route(path) {
        Some(Ok(entry)) => {
            assert_eq!(entry.kind, kind, "{}", path.display());
            assert_eq!(entry.level, level, "{}", path.display());
            assert_eq!(entry.folder.as_deref(), folder, "{}", path.display());
        }
        _ => panic!("not routed: {}", path.display()),
    }
}

fn saved(w: &World, id: &str, path: &Path, text: &str) {
    let outcome = w
        .routed_save(id, path, text)
        .unwrap_or_else(|e| panic!("save refused: {e}"));
    assert_eq!(outcome["kind"], "saved", "{}: {outcome}", path.display());
    assert_eq!(read(path), text);
}

fn overview(w: &World) -> Value {
    let scratch = w.base.join("scratch");
    fs::create_dir_all(&scratch).unwrap();
    let prov = |_: &Path| -> Result<ConfigProvenance, String> { Err("fake: none".into()) };
    let deps = OverviewDeps {
        env: &w.env,
        known: &w.known,
        ids: &w.state.ids,
        off: &w.state.off,
        live: &[],
        profiles: &[],
        scratch: &scratch,
        provenance: &prov,
        rulings: None,
    };
    serde_json::to_value(overview_with(&deps, None).unwrap()).unwrap()
}

#[test]
fn skill_files_route_and_save_with_a_backup() {
    let w = World::new();
    let check = skill_in(&w.config);
    routed(&w, &check, ItemKind::SkillFile, Level::User, None);
    let mut old = OLD.to_string();
    for how in ["view", "tree"] {
        let id = match how {
            "view" => w.grant_config(&check),
            _ => grant_in(&w, &check, &w.config),
        };
        let new = format!("{old}echo fake-from-{how}\n");
        saved(&w, &id, &check, &new);
        assert!(backed_up(&w, &check, &old), "no backup of the {how} save");
        old = new;
        w.advance(60_000);
    }

    let project = skill_in(&w.project.join(".claude"));
    routed(
        &w,
        &project,
        ItemKind::SkillFile,
        Level::Project,
        Some(&w.project),
    );
    let (id, _granted) = w.grant_known(&project);
    saved(&w, &id, &project, "#!/bin/sh\necho fake-project\n");
    assert!(
        backed_up(&w, &project, OLD),
        "no backup of the project save"
    );
}

#[test]
fn skill_file_saves_ask_nothing() {
    let w = World::new();
    let check = skill_in(&w.config);
    let id = w.grant_config(&check);
    let new = format!("{OLD}echo fake-command-line\n!`echo fake-bang-line`\n");
    saved(&w, &id, &check, &new);
    assert!(w.consent.asked_nothing(), "a skill file save asked");
}

#[test]
fn skill_file_saves_announce_skills() {
    let w = World::new();
    let check = skill_in(&w.config);
    let id = w.grant_config(&check);
    let seen: Mutex<Vec<(bool, Vec<Category>)>> = Mutex::new(Vec::new());
    let announce = |x: &Written| {
        let entry = (x.kind == ItemKind::SkillFile, x.categories.clone());
        seen.lock().unwrap().push(entry);
    };
    let deps = ConfigDeps {
        env: &w.env,
        known: &w.known,
        state: &w.state,
        viewer: &w.viewer,
        consent: &w.consent,
        live: &[],
        announce: &announce,
        now_ms: START_MS,
        keys: &NoKeys,
    };
    let base = hash_of(&check).unwrap();
    let new = format!("{OLD}echo fake-announced\n");
    let outcome = editor_save_routed(&deps, &id, &new, &base, WriteEnds::Lf)
        .map(|o| serde_json::to_value(o).unwrap())
        .unwrap_or_else(|e| panic!("save refused: {e}"));
    assert_eq!(outcome["kind"], "saved", "{outcome}");
    assert_eq!(seen.into_inner().unwrap(), [(true, vec![Category::Skills])]);
}

#[test]
fn keybindings_are_listed_checked_and_backed_up() {
    let w = World::new();
    let keys = w.config.join("keybindings.json");
    let old = "{\n  \"bindings\": []\n}\n";
    put(&keys, old);

    let o = overview(&w);
    let listed: Vec<&Value> = o["levels"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|l| l["items"].as_array().unwrap())
        .filter(|i| i["kind"] == "keybindings")
        .collect();
    assert_eq!(listed.len(), 1, "{o}");
    assert_eq!(listed[0]["level"], "user");
    assert_eq!(listed[0]["name"], "keybindings.json");
    let shown = PathBuf::from(listed[0]["path"].as_str().unwrap());
    assert_eq!(fs::canonicalize(shown).unwrap(), keys);
    routed(&w, &keys, ItemKind::Keybindings, Level::User, None);

    let id = w.grant_config(&keys);
    for bad in [
        "{ \"bindings\": ",
        "{ \"bindings\": [], \"bindings\": [] }\n",
    ] {
        let outcome = w.routed_save(&id, &keys, bad).unwrap();
        assert_eq!(outcome["kind"], "invalid", "{bad}: {outcome}");
        assert_eq!(read(&keys), old);
    }
    assert!(w.backups_of(&keys).is_empty());

    let new = "{\n  \"bindings\": [\n    { \"context\": \"Chat\", \"bindings\": \
               { \"ctrl+k\": \"command:fake-command\" } }\n  ]\n}\n";
    saved(&w, &id, &keys, new);
    assert!(backed_up(&w, &keys, old), "no backup of the old bytes");
    assert!(w.consent.asked_nothing(), "a keyboard settings save asked");
}

fn new_keys(w: &World, at: &str) -> Result<Value, String> {
    let target = serde_json::from_value(w.target(at)).unwrap();
    w.run(|deps| files::new_with(deps, &target, ItemKind::Keybindings, "ignored"))
        .map(|p| serde_json::to_value(p).unwrap())
}

#[test]
fn keybindings_new_starts_empty() {
    let w = World::new();
    let keys = w.config.join("keybindings.json");
    let preview = new_keys(&w, "user").unwrap_or_else(|e| panic!("new refused: {e}"));
    assert_eq!(w.save(&held_id(&preview))["kind"], "saved");
    assert_eq!(fs::read(&keys).unwrap(), b"{}\n");

    assert_refused_with(&new_keys(&w, "user"), TEXT_EXISTS);
    assert_eq!(fs::read(&keys).unwrap(), b"{}\n");
    for at in ["project", "local"] {
        assert_refused_with(&new_keys(&w, at), USER_ONLY);
    }
    assert!(!w.project.join(".claude").join("keybindings.json").exists());
}

#[test]
fn ordinary_files_still_save_as_before() {
    let mut w = World::new();
    w.known.push(w.config.clone());
    let notes = w.config.join("notes.txt");
    let source = w.project.join("src").join("a.rs");
    put(&notes, "fake old notes\n");
    put(&source, "fn fake_old() {}\n");
    for (path, root) in [(&notes, w.config.clone()), (&source, w.project.clone())] {
        let id = grant_in(&w, path, &root);
        let notices = w.notices().len();
        saved(&w, &id, path, "fake new text\n");
        assert!(w.backups_of(path).is_empty(), "{}", path.display());
        assert!(w.consent.asked_nothing(), "{}", path.display());
        assert_eq!(w.notices().len(), notices, "{}", path.display());
    }
}
