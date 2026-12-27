mod config_common;

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::thread;

use config_common::*;
use peroun_config::{ItemKind, Level};
use peroun_lib::ResolvedPaths;
use peroun_lib::config::types::{TEXT_SECRET_FILE, TEXT_UNPLACED};
use peroun_lib::editor::WriteEnds;
use peroun_lib::editor::save::{editor_open_routed, editor_save_routed};
use peroun_lib::viewer::ViewKind;
use peroun_lib::viewer::access::Origin;
use peroun_lib::viewer::read::text_allowed;
use serde_json::{Value, json};

fn pretty(value: &Value) -> String {
    format!("{}\n", serde_json::to_string_pretty(value).unwrap())
}

fn with_hook(command: &str) -> String {
    pretty(&json!({ "hooks": { "PreToolUse": hook_group(command) } }))
}

fn grant_in(w: &World, path: &Path, folder: &Path) -> String {
    let (id, _granted) = w
        .viewer
        .admit(&s(path), &ResolvedPaths::new(8), &[folder.to_path_buf()])
        .unwrap_or_else(|e| panic!("admit refused: {e}"));
    let _ = w.viewer.record_kind(&id, ViewKind::Code);
    id
}

fn opened(w: &World, id: &str) -> Result<Value, String> {
    editor_open_routed(&w.viewer, id, &w.known, &w.roots())
        .map(|text| serde_json::to_value(text).unwrap())
}

fn saved_and_checked(w: &World, id: &str, path: &Path, text: &str, needle: Option<&str>) {
    w.consent.clear();
    let backups = w.backups_of(path).len();
    let notices = w.notices().len();
    let outcome = w.routed_save(id, path, text).unwrap();
    assert_eq!(outcome["kind"], "saved", "{}: {outcome}", path.display());
    assert_eq!(read(path), text);
    match needle {
        Some(needle) => asked_once_with(w, needle),
        None => assert!(w.consent.codes().is_empty(), "{}", path.display()),
    }
    assert_eq!(
        w.backups_of(path).len(),
        backups + 1,
        "no backup of {}",
        path.display()
    );
    assert_eq!(
        w.notices().len(),
        notices + 1,
        "no notice for {}",
        path.display()
    );
}

#[test]
fn editor_saves_of_config_ids_are_checked() {
    let w = World::new();
    let user = w.settings_of("user");
    put(&user, "{}\n");
    let id = w.grant_config(&user);
    assert_eq!(w.viewer.origin(&id), Some(Origin::Config));
    let bad = w.routed_save(&id, &user, "{ \"model\": ").unwrap();
    assert_eq!(bad["kind"], "invalid", "{bad}");
    assert!(!bad["problems"].as_array().unwrap().is_empty(), "{bad}");
    assert_eq!(read(&user), "{}\n");
    assert!(w.notices().is_empty());

    saved_and_checked(
        &w,
        &id,
        &user,
        &with_hook("echo fake-editor-hook"),
        Some("echo fake-editor-hook"),
    );
    assert_eq!(w.notices()[0]["level"], "user");
    assert_eq!(w.notices()[0]["kind"], "settings");

    let plain = w.project.join("src").join("a.txt");
    put(&plain, "fake old\n");
    let (plain_id, _granted) = w.grant_known(&plain);
    w.consent.clear();
    let outcome = w.routed_save(&plain_id, &plain, "fake new\n").unwrap();
    assert_eq!(outcome["kind"], "saved", "{outcome}");
    assert_eq!(read(&plain), "fake new\n");
    assert!(w.consent.asked_nothing());
    assert!(w.backups_of(&plain).is_empty());
    assert_eq!(w.notices().len(), 1);
}

#[test]
fn file_tree_saves_of_config_files_are_checked() {
    let w = World::new();
    let k = w.project.clone();
    let project = w.settings_of("project");
    put(&project, "{}\n");
    let (id, _granted) = w.grant_known(&project);
    assert_eq!(w.viewer.origin(&id), Some(Origin::Known));
    saved_and_checked(
        &w,
        &id,
        &project,
        &with_hook("echo fake-tree-hook"),
        Some("echo fake-tree-hook"),
    );
    let last = w.notices().pop().unwrap();
    assert_eq!(last["level"], "project");
    assert_eq!(last["folder"], s(&k));

    let instructions = k.join("CLAUDE.md");
    put(&instructions, "# Fake\n");
    let (id, _granted) = w.grant_known(&instructions);
    saved_and_checked(&w, &id, &instructions, "# Fake\nMore fake.\n", None);
    assert_eq!(w.notices().pop().unwrap()["kind"], "instructions");

    let user = w.settings_of("user");
    put(&user, "{}\n");
    let id = w.grant_link(&user, &w.config);
    assert_eq!(w.viewer.origin(&id), Some(Origin::Link));
    saved_and_checked(
        &w,
        &id,
        &user,
        &with_hook("echo fake-link-hook"),
        Some("echo fake-link-hook"),
    );
}

#[test]
fn file_tree_saves_of_nested_claude_files_are_checked() {
    let w = World::new();
    let k = w.project.clone();
    let claude = k.join(".claude");
    let deep = ["a", "b", "c", "d", "e", "f", "g", "h", "i"]
        .iter()
        .fold(claude.join("commands"), |p, n| p.join(n))
        .join("x.md");
    let skill = claude.join("skills").join("fake-skill");
    put(
        &skill.join("SKILL.md"),
        "---\nname: fake-skill\ndescription: Fake\n---\n\n",
    );
    let command = "---\ndescription: Fake deep\n---\n\nDeep.\n";
    let cases: [(
        PathBuf,
        &str,
        String,
        &str,
        Level,
        ItemKind,
        Option<PathBuf>,
    ); 4] = [
        (
            k.join("sub").join(".claude").join("settings.json"),
            "{}\n",
            with_hook("echo fake-nested-hook"),
            "echo fake-nested-hook",
            Level::Project,
            ItemKind::Settings,
            Some(k.join("sub")),
        ),
        (
            deep,
            command,
            format!("{command}!`echo fake-deep-line`\n"),
            "echo fake-deep-line",
            Level::Project,
            ItemKind::Command,
            Some(k.clone()),
        ),
        (
            skill.join("notes.md"),
            "Fake notes.\n",
            "Fake notes.\n!`echo fake-skill-line`\n".to_string(),
            "echo fake-skill-line",
            Level::Project,
            ItemKind::Skill,
            Some(k.clone()),
        ),
        (
            w.config.join("settings.local.json"),
            "{}\n",
            pretty(&json!({ "permissions": { "allow": ["Bash(echo fake:*)"] } })),
            "Bash(echo fake:*)",
            Level::User,
            ItemKind::Settings,
            None,
        ),
    ];
    for (path, before, after, needle, level, kind, folder) in cases {
        put(&path, before);
        let entry = match w.route(&path) {
            Some(Ok(entry)) => entry,
            _ => panic!("not routed: {}", path.display()),
        };
        assert_eq!(entry.level, level, "{}", path.display());
        assert_eq!(entry.kind, kind, "{}", path.display());
        assert_eq!(entry.folder, folder, "{}", path.display());
        let root = if path.starts_with(&w.config) {
            w.config.clone()
        } else {
            k.clone()
        };
        let id = grant_in(&w, &path, &root);
        saved_and_checked(&w, &id, &path, &after, Some(needle));
    }
}

#[test]
fn unplaced_config_files_open_read_only() {
    let w = World::new();
    let k = w.project.clone();
    let notes = w.config.join("notes.md");
    let nested = k.join(".claude").join("notes").join("a.md");
    for (path, root) in [(&notes, &w.config), (&nested, &k)] {
        put(path, "Fake notes.\n");
        assert!(
            matches!(w.route(path), Some(Err(TEXT_UNPLACED))),
            "{}",
            path.display()
        );
        let id = grant_in(&w, path, root);
        let text = opened(&w, &id).unwrap();
        assert_eq!(text["writable"], false, "{text}");
        assert_eq!(text["readOnly"], TEXT_UNPLACED, "{text}");
        let saved = w.routed_save(&id, path, "Changed.\n");
        match &saved {
            Ok(v) => assert_ne!(v["kind"], "saved", "{v}"),
            Err(e) => assert_eq!(e, TEXT_UNPLACED),
        }
        assert_eq!(read(path), "Fake notes.\n");
    }

    let script = k.join(".claude").join("hooks").join("check.sh");
    put(&script, "echo fake-check\n");
    assert!(w.route(&script).is_none());
    let (id, _granted) = w.grant_known(&script);
    let outcome = w.routed_save(&id, &script, "echo fake-check-2\n").unwrap();
    assert_eq!(outcome["kind"], "saved", "{outcome}");
    assert_eq!(read(&script), "echo fake-check-2\n");
    assert!(w.consent.asked_nothing());
    assert!(w.backups_of(&script).is_empty());
    assert!(w.notices().is_empty());
}

#[test]
fn config_settings_with_secrets_never_reach_the_viewer() {
    let w = World::new();
    let roots = w.roots();
    let secret = w.settings_of("project");
    put(
        &secret,
        &pretty(&json!({ "env": { "API_TOKEN": "fake-token-x" } })),
    );
    let (id, granted) = w.grant_known(&secret);
    assert_eq!(
        text_allowed(&granted, &roots, &w.known),
        Err(TEXT_SECRET_FILE.to_string())
    );
    assert_eq!(opened(&w, &id), Err(TEXT_SECRET_FILE.to_string()));

    let plain = w.settings_of("local");
    put(&plain, &pretty(&json!({ "model": "fake-model" })));
    let (id, granted) = w.grant_known(&plain);
    assert_eq!(text_allowed(&granted, &roots, &w.known), Ok(()));
    let text = opened(&w, &id).unwrap();
    assert_eq!(text["writable"], true, "{text}");
}

#[test]
fn editor_saves_take_the_writer_lock() {
    let w = World::new();
    let user = w.settings_of("user");
    put(&user, "{}\n");
    w.consent.delay_ms.store(300, Ordering::SeqCst);
    let preview = w.preview("user", add_hook("echo fake-form-hook"));
    let id = w.grant_config(&user);
    let base = hash_of(&user).unwrap();
    let text = with_hook("echo fake-editor-hook");
    let (form, editor) = thread::scope(|scope| {
        let one = scope.spawn(|| w.save(&preview));
        let two = scope.spawn(|| {
            w.run(|deps| editor_save_routed(deps, &id, &text, &base, WriteEnds::Lf))
                .map(|outcome| serde_json::to_value(outcome).unwrap())
                .unwrap()
        });
        (one.join().unwrap(), two.join().unwrap())
    });
    let mut kinds = vec![form["kind"].to_string(), editor["kind"].to_string()];
    kinds.sort();
    assert_eq!(kinds, vec!["\"conflict\"", "\"saved\""], "{form} {editor}");
    assert_eq!(w.consent.codes().len(), 1, "the second save asked too");
    let written = read(&user);
    let both = written.contains("fake-form-hook") && written.contains("fake-editor-hook");
    assert!(!both, "{written}");
    assert_eq!(w.backups_of(&user).len(), 1);
}
