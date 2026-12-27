mod config_common;

use std::fs;
use std::sync::atomic::Ordering;

use config_common::*;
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
