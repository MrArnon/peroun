mod config_common;

use std::fs;
use std::path::Path;

use config_common::*;
use peroun_lib::config::files;
use peroun_lib::config::overview::{OverviewDeps, overview_with};
use serde_json::{Value, json};

fn overview(w: &World) -> Value {
    let scratch = w.base.join("scratch");
    fs::create_dir_all(&scratch).unwrap();
    let prov = |_: &Path| -> Result<peroun_lib::config::types::ConfigProvenance, String> {
        Err("fake: none".into())
    };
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
    let folder = s(&w.project);
    serde_json::to_value(overview_with(&deps, Some(&folder)).unwrap()).unwrap()
}

fn rows(o: &Value) -> Vec<Value> {
    o["levels"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|l| l["items"].as_array().unwrap().clone())
        .collect()
}

#[cfg(unix)]
fn row_named(o: &Value, name: &str) -> Value {
    rows(o)
        .into_iter()
        .find(|r| r["name"] == name)
        .unwrap_or_else(|| panic!("no row {name}: {o}"))
}

#[cfg(unix)]
#[test]
fn a_skill_file_linked_to_settings_deletes_as_settings() {
    let w = World::new();
    let dot = w.project.join(".claude");
    let skill = dot.join("skills").join("demo");
    put(
        &skill.join("SKILL.md"),
        "---\nname: demo\ndescription: Fake skill\n---\nFake body.\n",
    );
    let local = w.settings_of("local");
    put_json(&local, &json!({ "disableAllHooks": true }));
    std::os::unix::fs::symlink("../../settings.local.json", skill.join("notes.txt")).unwrap();

    let id = row_named(&overview(&w), "notes.txt")["id"]
        .as_str()
        .unwrap()
        .to_string();
    let preview = w
        .run(|deps| files::delete_with(deps, &id))
        .map(|p| serde_json::to_value(p).unwrap())
        .unwrap_or_else(|e| panic!("delete refused: {e}"));
    assert!(
        preview["commands"]
            .to_string()
            .contains("All hooks turn back on"),
        "{preview}"
    );
    w.consent
        .refuse_code
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(w.save(&held_id(&preview))["kind"], "cancelled");
    assert!(local.exists());
    assert_eq!(w.consent.codes().len(), 1);
}

fn imports_of<'a>(rows: &'a [Value], parent: &Value) -> Vec<&'a Value> {
    rows.iter().filter(|r| r["parent"] == *parent).collect()
}

#[test]
fn import_rows_mask_their_path_and_repeats_get_their_own_ids() {
    let w = World::new();
    let claude = w.project.join("CLAUDE.md");
    put(
        &claude,
        "Fake project.\n@docs/a.md\n@docs/a.md\n@notes/sk-ant-fake-000.md\n",
    );
    put(
        &w.project.join("docs").join("a.md"),
        "Fake a.\n@../CLAUDE.md\n",
    );
    let all = rows(&overview(&w));
    let root = all
        .iter()
        .find(|r| r["name"] == "CLAUDE.md" && r["parent"].is_null())
        .unwrap_or_else(|| panic!("no CLAUDE.md row: {all:?}"));
    let kids = imports_of(&all, &root["id"]);
    assert_eq!(kids.len(), 3, "{kids:?}");

    let token = kids[2];
    assert!(
        !token["path"].to_string().contains("sk-ant-fake-000"),
        "{token}"
    );
    assert!(
        !token["importSpec"].to_string().contains("sk-ant-fake-000"),
        "{token}"
    );

    let (first, again) = (kids[0], kids[1]);
    assert_eq!(again["problem"], "Already imported", "{again}");
    assert_ne!(first["id"], again["id"], "{kids:?}");
    let cycle = imports_of(&all, &first["id"]);
    assert_eq!(cycle.len(), 1, "{all:?}");
    assert_eq!(cycle[0]["problem"], "Already imported", "{}", cycle[0]);
    assert_ne!(cycle[0]["id"], root["id"], "{}", cycle[0]);
    let ids: Vec<&Value> = all.iter().map(|r| &r["id"]).collect();
    for id in &ids {
        assert_eq!(ids.iter().filter(|i| *i == id).count(), 1, "{id} repeats");
    }
    for row in [again, cycle[0]] {
        let id = row["id"].as_str().unwrap();
        assert!(w.run(|d| files::open_with(d, id)).is_err(), "{row}");
    }
}

#[test]
fn a_masked_key_is_not_moved() {
    use peroun_config::mask::MASK;
    use peroun_lib::config::move_key::move_key_with;
    for value in [MASK.to_string(), format!("FAKE_KEY_{MASK}")] {
        let w = World::new();
        put_json(
            &w.settings_of("user"),
            &json!({ "env": { "ANTHROPIC_API_KEY": value } }),
        );
        let item = w.user_settings_id();
        let got = w.run(|d| move_key_with(d, &item, "ANTHROPIC_API_KEY", "Fake moved key"));
        assert_eq!(
            got.err().as_deref(),
            Some("This entry has no value to move"),
            "{value}"
        );
    }
}

// The known folder is the home folder, so its project settings file is the user's own.
fn home_world() -> World {
    let mut w = World::new();
    w.env.vars.remove("CLAUDE_CONFIG_DIR");
    w.config = w.home.join(".claude");
    w.project = w.home.clone();
    w.known = vec![w.home.clone()];
    fs::create_dir_all(&w.config).unwrap();
    w
}

fn rule_same_file(w: &World) {
    use peroun_config::Level;
    use peroun_lib::config::rulings::record;
    use peroun_lib::config::types::TEXT_SAME_FILE;
    let file = fs::canonicalize(w.settings_of("project")).unwrap();
    record(
        &w.state.rulings,
        Some(&w.project),
        &[(file, Level::Project, TEXT_SAME_FILE)],
    );
}

#[test]
fn a_project_save_is_ruled_at_the_level_it_was_previewed_at() {
    use peroun_lib::config::types::TEXT_SAME_FILE;
    let w = home_world();
    let settings = w.settings_of("project");
    put_json(&settings, &json!({ "model": "fake-before" }));
    let edits = json!([{ "op": "set", "path": ["model"], "value": "fake-project" }]);
    let early = w.preview("project", edits.clone());
    rule_same_file(&w);

    let refused = w.preview_raw("project", edits).unwrap();
    assert!(refused["previewId"].is_null(), "{refused}");
    assert_eq!(refused["label"], "settings.json (Project)", "{refused}");
    assert_eq!(w.save_raw(&early), Err(TEXT_SAME_FILE.to_string()));
    assert!(read(&settings).contains("fake-before"));
}

#[cfg(unix)]
#[test]
fn a_new_file_in_a_linked_claude_folder_is_refused() {
    use peroun_config::ItemKind;
    use peroun_lib::config::types::TEXT_SAME_FILE;
    let w = World::new();
    fs::create_dir_all(&w.config).unwrap();
    put_json(&w.settings_of("user"), &json!({ "model": "fake-user" }));
    std::os::unix::fs::symlink(&w.config, w.project.join(".claude")).unwrap();
    rule_same_file(&w);
    let target = serde_json::from_value(w.target("project")).unwrap();
    let got = w.run(|d| files::new_with(d, &target, ItemKind::Agent, "fake-new"));
    assert_eq!(got.err().as_deref(), Some(TEXT_SAME_FILE));
    assert!(!w.config.join("agents").exists());
}

#[cfg(unix)]
fn others_of(w: &World, ids: &peroun_lib::config::others::OtherIds, folder: Option<&str>) -> Value {
    use peroun_lib::config::others::other_agents_with;
    let scratch = w.base.join("scratch");
    fs::create_dir_all(&scratch).unwrap();
    let system = w.base.join("system");
    let prov = |_: &Path| -> Result<peroun_lib::config::types::ConfigProvenance, String> {
        Err("fake: none".into())
    };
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
    let listed = other_agents_with(&deps, ids, &system, &|_| false, folder).unwrap();
    serde_json::to_value(listed).unwrap()
}

#[cfg(unix)]
fn codex_files(v: &Value) -> Vec<Value> {
    v["agents"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["id"] == "codex-acp")
        .flat_map(|a| a["files"].as_array().unwrap().clone())
        .collect()
}

#[cfg(unix)]
#[test]
fn another_agents_link_to_its_sign_in_file_is_not_read() {
    use peroun_lib::config::others::{OtherIds, other_text_with};
    let w = World::new();
    let codex = w.home.join(".codex");
    put(
        &codex.join("auth.json"),
        "{ \"token\": \"FAKE_TOKEN_not_real\" }\n",
    );
    std::os::unix::fs::symlink("auth.json", codex.join("AGENTS.md")).unwrap();
    let ids = OtherIds::default();
    let listed = others_of(&w, &ids, None);
    // The listing leaves such a link out; were it listed, the read must still refuse it.
    let row = codex_files(&listed)
        .into_iter()
        .find(|f| f["label"] == ".codex/AGENTS.md" && f["level"] == "user");
    if let Some(row) = row {
        let got = other_text_with(&ids, row["id"].as_str().unwrap());
        assert!(got.is_err(), "{row} read as {:?}", got.map(|t| t.text));
    }
}

#[cfg(unix)]
#[test]
fn a_file_missing_when_listed_is_not_read_from_outside_its_base() {
    use peroun_lib::config::others::{OtherIds, other_text_with};
    let w = World::new();
    let elsewhere = w.base.join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, w.project.join(".codex")).unwrap();
    let ids = OtherIds::default();
    let folder = s(&w.project);
    let listed = others_of(&w, &ids, Some(&folder));
    // The listing leaves such a file out; were it listed, the read must still refuse it.
    let row = codex_files(&listed)
        .into_iter()
        .find(|f| f["label"] == ".codex/config.toml" && f["level"] == "project");
    put(&elsewhere.join("config.toml"), "model = \"fake-outside\"\n");
    if let Some(row) = row {
        assert_eq!(row["exists"], false, "{row}");
        let got = other_text_with(&ids, row["id"].as_str().unwrap());
        assert!(got.is_err(), "{row} read as {:?}", got.map(|t| t.text));
    }
}
