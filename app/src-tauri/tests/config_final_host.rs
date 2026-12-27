mod config_common;

use std::fs;
use std::sync::atomic::Ordering;

use config_common::*;
use peroun_config::locations::memory_dir;
use peroun_config::{ItemKind, Level};
use peroun_lib::config::types::{TEXT_MASK_SENT, TEXT_SECRET_FILE};
use peroun_lib::config::write;
use serde_json::json;

fn project_hooks_off() -> World {
    let w = World::new();
    put_json(
        &w.settings_of("user"),
        &json!({ "hooks": { "PreToolUse": hook_group("echo fake-user-hook") } }),
    );
    put_json(
        &w.settings_of("project"),
        &json!({ "disableAllHooks": true, "hooks": { "PreToolUse": hook_group("echo fake-project-hook") } }),
    );
    w
}

fn turn_back_on() -> serde_json::Value {
    json!([{ "op": "set", "path": ["disableAllHooks"], "value": false }])
}

#[test]
fn a_higher_false_over_a_lower_true_asks_once() {
    let w = project_hooks_off();
    let preview = w.preview_raw("local", turn_back_on()).unwrap();
    let commands = preview["commands"].to_string();
    assert!(commands.contains("All hooks turn back on"), "{preview}");
    assert!(commands.contains("echo fake-project-hook"), "{preview}");
    assert_eq!(w.save(&held_id(&preview))["kind"], "saved");
    asked_once_with(&w, "echo fake-user-hook");

    let w = project_hooks_off();
    w.consent.refuse_code.store(true, Ordering::SeqCst);
    let saved = w.apply("local", turn_back_on());
    assert_eq!(saved["kind"], "cancelled", "{saved}");
    assert!(!w.settings_of("local").exists());
    assert_eq!(w.consent.codes().len(), 1);
}

#[test]
fn an_editor_save_of_a_higher_false_asks_once() {
    let w = project_hooks_off();
    let local = w.settings_of("local");
    put(&local, "{}\n");
    let (id, _) = w.grant_known(&local);
    let outcome = w
        .editor_save(&id, &local, "{ \"disableAllHooks\": false }\n")
        .unwrap();
    assert_eq!(outcome["kind"], "saved", "{outcome}");
    asked_once_with(&w, "All hooks turn back on");

    let w = project_hooks_off();
    let local = w.settings_of("local");
    put(&local, "{}\n");
    let (id, _) = w.grant_known(&local);
    w.consent.refuse_code.store(true, Ordering::SeqCst);
    let outcome = w
        .editor_save(&id, &local, "{ \"disableAllHooks\": false }\n")
        .unwrap();
    assert_eq!(outcome["kind"], "cancelled", "{outcome}");
    assert_eq!(fs::read_to_string(&local).unwrap(), "{}\n");
}

#[test]
fn a_false_that_outranks_nothing_asks_nothing() {
    let w = World::new();
    put_json(
        &w.settings_of("user"),
        &json!({ "hooks": { "PreToolUse": hook_group("echo fake-user-hook") } }),
    );
    w.applied("local", turn_back_on());
    assert!(w.consent.asked_nothing());

    let w = project_hooks_off();
    put_json(&w.settings_of("local"), &json!({ "disableAllHooks": true }));
    w.applied("user", turn_back_on());
    assert!(w.consent.asked_nothing());
}

#[test]
fn only_the_two_local_files_route_as_local() {
    let w = World::new();
    let claude = w.project.join(".claude");
    for (path, level) in [
        (
            claude.join("commands").join("fake.local.md"),
            Level::Project,
        ),
        (claude.join("rules").join("fake.local.md"), Level::Project),
        (claude.join("settings.local.json"), Level::Local),
        (w.project.join("CLAUDE.local.md"), Level::Local),
    ] {
        put(&path, "fake\n");
        let entry = w.route(&path).unwrap().unwrap();
        assert_eq!(entry.level, level, "{}", path.display());
    }
}

#[test]
fn memory_routes_at_the_project_level_and_reaches_its_folder() {
    let w = World::new();
    let memory = memory_dir(&w.config, &w.project);
    let file = memory.join("fake-topic.md");
    put(&file, "fake memory\n");
    let entry = w.route(&file).unwrap().unwrap();
    assert_eq!(entry.level, Level::Project);
    assert_eq!(entry.kind, ItemKind::Memory);

    let id = w.grant_config(&file);
    let outcome = w.editor_save(&id, &file, "fake memory, changed\n").unwrap();
    assert_eq!(outcome["kind"], "saved", "{outcome}");
    let notices = w.notices();
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0]["level"], "project");
    assert_eq!(notices[0]["folder"], s(&w.project));
}

#[cfg(any(target_os = "macos", windows))]
#[test]
fn fixed_names_fold_case_where_the_system_does() {
    let w = World::new();
    let lower = w.project.join("claude.md");
    put(&lower, "fake instructions\n");
    let entry = w.route(&lower).unwrap().unwrap();
    assert_eq!(entry.kind, ItemKind::Instructions);
    assert_eq!(entry.level, Level::Project);

    let skill = w.project.join(".Claude").join("Skills").join("fake-skill");
    put(
        &skill.join("skill.md"),
        "---\nname: fake-skill\ndescription: fake\n---\n",
    );
    let entry = w.route(&skill.join("skill.md")).unwrap().unwrap();
    assert_eq!(entry.kind, ItemKind::Skill);

    let local = w.project.join("claude.local.md");
    put(&local, "fake local\n");
    assert_eq!(w.route(&local).unwrap().unwrap().level, Level::Local);
}

#[test]
fn an_editor_save_never_replaces_a_file_with_a_hidden_value() {
    let w = World::new();
    let user = w.settings_of("user");
    put_json(&user, &json!({ "env": { "FAKE_TOKEN": FAKE_JWT } }));
    let id = w.grant_config(&user);
    let before = read(&user);
    let saved = w.editor_save(&id, &user, "{}\n");
    assert_eq!(saved, Err(TEXT_SECRET_FILE.to_string()));
    assert_eq!(read(&user), before);
    assert!(w.consent.asked_nothing());
}

#[test]
fn a_mask_in_an_edit_path_is_refused() {
    let w = World::new();
    let edits = json!([{ "op": "set", "path": ["extraKnownMarketplaces", MASK], "value": 1 }]);
    assert_eq!(
        w.preview_raw("user", edits),
        Err(TEXT_MASK_SENT.to_string())
    );
    let edits = json!([{ "op": "remove", "path": ["env", format!("A{MASK}")] }]);
    assert_eq!(
        w.preview_raw("user", edits),
        Err(TEXT_MASK_SENT.to_string())
    );
}

#[test]
fn a_duplicated_secret_key_is_masked() {
    let w = World::new();
    let user = w.settings_of("user");
    let key = format!("https://fake-user:fake-pass@example.invalid/{FAKE_JWT}");
    put(
        &user,
        &format!("{{ \"extraKnownMarketplaces\": {{ \"{key}\": 1, \"{key}\": 2 }} }}\n"),
    );
    let shown = w.preview_raw("user", set_model()).unwrap().to_string();
    assert!(shown.contains("twice"), "{shown}");
    assert!(!shown.contains("fake-pass"), "{shown}");
    assert!(!shown.contains(FAKE_JWT), "{shown}");

    let id = w.grant_config(&user);
    let saved = w.editor_save(
        &id,
        &user,
        &format!("{{ \"a\": {{ \"{key}\": 1, \"{key}\": 2 }} }}\n"),
    );
    let shown = format!("{saved:?}");
    assert!(!shown.contains("fake-pass"), "{shown}");
}

fn set_model() -> serde_json::Value {
    json!([{ "op": "set", "path": ["model"], "value": "fake-model" }])
}

fn git() -> Option<std::path::PathBuf> {
    peroun_git::git_program(&peroun_paths::Env::current().path)
}

// Git names the line above a hunk in its header; the core's diff does not.
fn without_function_names(mut diff: serde_json::Value) -> serde_json::Value {
    for hunk in diff["hunks"].as_array_mut().unwrap() {
        let header = hunk["header"].as_str().unwrap();
        let end = header[2..].find("@@").unwrap() + 4;
        hunk["header"] = json!(header[..end]);
    }
    diff
}

#[test]
fn the_line_diff_matches_git() {
    let cases = [
        ("", "{\n  \"model\": \"fake\"\n}\n"),
        ("{\n  \"model\": \"fake\"\n}\n", ""),
        (
            "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl\n",
            "a\nb\nc\nX\ne\nf\ng\nh\ni\nj\nY\nl\n",
        ),
        (
            "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl\nm\nn\n",
            "a\nB\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl\nM\nn\n",
        ),
        ("one\ntwo\n", "one\ntwo\nthree\n"),
        ("one\ntwo", "one\ntwo\n"),
        ("same\n", "same\n"),
    ];
    let Some(git) = git() else {
        return;
    };
    for (old, new) in cases {
        let (old, new) = (
            Some(old).filter(|o| !o.is_empty()),
            Some(new).filter(|n| !n.is_empty()),
        );
        let by_git = write::text_diff(Some(&git), "fake", old, new);
        let by_core = write::text_diff(None, "fake", old, new);
        assert_eq!(
            serde_json::to_value(&by_core).unwrap(),
            without_function_names(serde_json::to_value(&by_git).unwrap()),
            "{old:?} -> {new:?}"
        );
    }
}

#[test]
fn a_huge_change_without_git_is_too_large_to_show() {
    let old: String = (0..3000).map(|n| format!("old {n}\n")).collect();
    let new: String = (0..3000).map(|n| format!("new {n}\n")).collect();
    let diff = write::text_diff(None, "fake", Some(&old), Some(&new));
    assert!(diff.too_large);
    assert!(write::line_diff("a\n", "b\n").is_some());
}
