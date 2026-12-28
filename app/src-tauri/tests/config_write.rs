mod config_common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::thread;

use config_common::*;
use peroun_config::limits::MAX_NEW_DEPTH;
use peroun_config::locations::memory_dir;
use peroun_config::{ItemKind, Level, Roots};
use peroun_lib::ResolvedPaths;
use peroun_lib::config::confirm::{confirm_fits, confirm_text};
use peroun_lib::config::files;
use peroun_lib::config::previews::Held;
use peroun_lib::config::types::{
    ConfigEntry, MAX_CONFIRM_CHARS, MAX_CONFIRM_LINES, MAX_PREVIEWS, TEXT_CONFIRM_TOO_LONG,
    TEXT_EXISTS, TEXT_LOCAL_KINDS, TEXT_MANAGED, TEXT_MASK_SENT, TEXT_NO_BYPASS, TEXT_OUTSIDE,
    TEXT_REVIEW_EXPIRED, TEXT_SECRET_FILE, TEXT_SKILL_FILES,
};
use peroun_lib::config::write::{self, WriteRoot, check_target};
use peroun_lib::editor::WriteEnds;
use peroun_lib::editor::save::editor_open_routed;
use peroun_lib::viewer::access::Origin;
use serde_json::{Value, json};

fn target_of(path: &Path, roots: &Roots, known: &[PathBuf]) -> Result<WriteRoot, &'static str> {
    check_target(path, roots, known)
}

fn is_config(r: &Result<WriteRoot, &'static str>) -> bool {
    matches!(r, Ok(WriteRoot::Config))
}

fn is_project_config(r: &Result<WriteRoot, &'static str>, d: &Path) -> bool {
    matches!(r, Ok(WriteRoot::ProjectConfig(got)) if got == d)
}

fn is_instructions(r: &Result<WriteRoot, &'static str>, k: &Path) -> bool {
    matches!(r, Ok(WriteRoot::ProjectInstructions(got)) if got == k)
}

#[test]
fn every_root_is_writable() {
    let w = World::new();
    let k = w.project.clone();
    let roots = w.roots();
    put(&w.config.join("settings.json"), "{}\n");
    put(&k.join(".claude").join("settings.json"), "{}\n");
    put(
        &k.join("sub").join(".claude").join("agents").join("a.md"),
        "x\n",
    );
    put(&k.join("CLAUDE.md"), "# Fake\n");

    for path in [
        w.config.join("settings.json"),
        w.config.join("agents").join("new.md"),
    ] {
        assert!(
            is_config(&target_of(&path, &roots, &w.known)),
            "{}",
            path.display()
        );
    }
    for path in [
        k.join(".claude").join("settings.json"),
        k.join(".claude").join("commands").join("ns").join("new.md"),
    ] {
        let r = target_of(&path, &roots, &w.known);
        assert!(is_project_config(&r, &k), "{}", path.display());
    }
    let nested = k.join("sub").join(".claude").join("agents").join("a.md");
    let r = target_of(&nested, &roots, &w.known);
    assert!(is_project_config(&r, &k.join("sub")), "nested .claude");
    for name in ["CLAUDE.md", "CLAUDE.local.md"] {
        let r = target_of(&k.join(name), &roots, &w.known);
        assert!(is_instructions(&r, &k), "{name}");
    }
}

#[test]
fn paths_outside_the_roots_are_refused() {
    let w = World::new();
    let k = w.project.clone();
    let roots = w.roots();
    put(&k.join("notes.md"), "fake\n");
    put(&w.base.join("config-other").join("settings.json"), "{}\n");
    let stranger = w.home.join("work").join("beta");
    put(&stranger.join(".claude").join("settings.json"), "{}\n");
    put(&k.join("sub").join("CLAUDE.md"), "fake\n");

    for path in [
        k.join("notes.md"),
        w.base.join("config-other").join("settings.json"),
        w.config
            .join("..")
            .join("config-other")
            .join("settings.json"),
        k.join(".claude").join("..").join("notes.md"),
        stranger.join(".claude").join("settings.json"),
        k.join("sub").join("CLAUDE.md"),
        w.base.join("elsewhere").join("CLAUDE.md"),
    ] {
        let r = target_of(&path, &roots, &w.known);
        assert_eq!(r.err(), Some(TEXT_OUTSIDE), "{}", path.display());
    }
}

#[cfg(unix)]
#[test]
fn links_out_of_a_root_are_refused() {
    use peroun_lib::config::types::TEXT_LINKS_OUT;
    use std::os::unix::fs::symlink;

    let w = World::new();
    let k = w.project.clone();
    let roots = w.roots();
    let outside = w.base.join("outside");
    put(&outside.join("settings.json"), "{}\n");
    put(&outside.join("agents").join("a.md"), "fake\n");
    fs::create_dir_all(k.join(".claude")).unwrap();
    symlink(
        outside.join("settings.json"),
        k.join(".claude").join("settings.json"),
    )
    .unwrap();
    symlink(outside.join("agents"), k.join(".claude").join("agents")).unwrap();
    symlink(
        outside.join("settings.json"),
        w.config.join("settings.json"),
    )
    .unwrap();

    for path in [
        k.join(".claude").join("settings.json"),
        k.join(".claude").join("agents").join("a.md"),
        k.join(".claude").join("agents").join("new.md"),
        w.config.join("settings.json"),
    ] {
        let r = target_of(&path, &roots, &w.known);
        assert_eq!(r.err(), Some(TEXT_LINKS_OUT), "{}", path.display());
    }
    assert_eq!(read(&outside.join("settings.json")), "{}\n");
}

#[test]
fn git_folders_are_refused() {
    let w = World::new();
    let k = w.project.clone();
    let roots = w.roots();
    put(&k.join(".claude").join(".git").join("config"), "fake\n");
    put(&w.config.join(".git").join("config"), "fake\n");

    let mut paths = vec![
        k.join(".claude").join(".git").join("config"),
        w.config.join(".git").join("config"),
        w.config.join(".git").join("settings.json"),
    ];
    if cfg!(any(target_os = "macos", windows)) {
        paths.push(k.join(".claude").join(".GIT").join("config"));
        paths.push(w.config.join(".Git").join("settings.json"));
    }
    for path in paths {
        let r = target_of(&path, &roots, &w.known);
        assert_eq!(r.err(), Some(TEXT_OUTSIDE), "{}", path.display());
    }
}

#[test]
fn managed_folders_are_refused() {
    let w = World::new();
    let managed = w.config.join("managed");
    put(&managed.join("managed-settings.json"), "{}\n");
    let roots = Roots {
        config: w.config.clone(),
        managed: vec![managed.clone()],
        project: None,
    };
    for path in [
        managed.join("managed-settings.json"),
        managed.join("CLAUDE.md"),
        managed.join("agents").join("a.md"),
    ] {
        let r = target_of(&path, &roots, &w.known);
        assert_eq!(r.err(), Some(TEXT_MANAGED), "{}", path.display());
    }
    assert!(is_config(&target_of(
        &w.config.join("settings.json"),
        &roots,
        &w.known
    )));
}

#[test]
fn a_folder_no_longer_known_is_refused() {
    let w = World::new();
    let file = w.settings_of("project");
    let id = w.preview(
        "project",
        json!([{ "op": "set", "path": ["model"], "value": "fake-model" }]),
    );
    let saved = w
        .run_known(&[], |deps| write::save_with(deps, &id))
        .map(|v| serde_json::to_value(v).unwrap());
    assert_refused(&saved);
    assert!(!file.exists(), "written for a folder no longer known");
    assert!(w.backups_of(&file).is_empty());
    assert!(w.notices().is_empty());
}

fn set_model(name: &str) -> Value {
    json!([{ "op": "set", "path": ["model"], "value": name }])
}

fn user_entry(w: &World) -> ConfigEntry {
    ConfigEntry {
        path: w.settings_of("user"),
        level: Level::User,
        kind: ItemKind::Settings,
        folder: None,
    }
}

fn hold(w: &World, bytes: &[u8]) -> String {
    let held = Held {
        entry: user_entry(w),
        base_hash: hash_of(&w.settings_of("user")),
        bytes: Some(bytes.to_vec()),
        then: None,
    };
    w.state.previews.hold(held, w.now.load(Ordering::SeqCst))
}

#[test]
fn previews_hold_the_exact_bytes() {
    let w = World::new();
    let user = w.settings_of("user");
    put(&user, "{\n  \"model\": \"fake-a\"\n}\n");
    let exact = b"{\n  \"model\":    \"fake-held\"\n}\n";
    let id = hold(&w, exact);
    assert_eq!(w.save(&id)["kind"], "saved");
    assert_eq!(fs::read(&user).unwrap(), exact.to_vec());

    let id = w.preview("user", set_model("fake-b"));
    let hex = id.strip_prefix("prv-").unwrap_or_else(|| panic!("{id}"));
    assert_eq!(hex.len(), 16, "{id}");
    assert!(hex.chars().all(|c| c.is_ascii_hexdigit()), "{id}");
    let other = w.preview("project", set_model("fake-project"));
    let saved = w.save(&other);
    assert_eq!(saved["kind"], "saved", "{saved}");
    assert_eq!(read(&user), String::from_utf8(exact.to_vec()).unwrap());
    assert!(read(&w.settings_of("project")).contains("fake-project"));

    assert_refused_with(&w.save_raw(&other), TEXT_REVIEW_EXPIRED);
    assert_refused_with(&w.save_raw("prv-0000000000000000"), TEXT_REVIEW_EXPIRED);
    assert_eq!(w.save(&id)["kind"], "saved");
    assert!(read(&user).contains("fake-b"));
}

#[test]
fn previews_expire_and_are_capped() {
    let w = World::new();
    let user = w.settings_of("user");
    let id = w.preview("user", set_model("fake-late"));
    w.advance(PREVIEW_TTL_MS + 1);
    assert_refused_with(&w.save_raw(&id), TEXT_REVIEW_EXPIRED);
    assert!(!user.exists());

    let id = w.preview("user", set_model("fake-in-time"));
    w.advance(PREVIEW_TTL_MS - 1);
    assert_eq!(w.save(&id)["kind"], "saved");
    assert!(read(&user).contains("fake-in-time"));

    let ids: Vec<String> = (0..=count(MAX_PREVIEWS))
        .map(|i| w.preview("user", set_model(&format!("fake-cap-{i}"))))
        .collect();
    assert_refused_with(&w.save_raw(&ids[0]), TEXT_REVIEW_EXPIRED);
    assert!(read(&user).contains("fake-in-time"));
    assert_eq!(w.save(&ids[count(MAX_PREVIEWS)])["kind"], "saved");
    assert!(read(&user).contains(&format!("fake-cap-{MAX_PREVIEWS}")));
}

#[test]
fn save_checks_the_hash_again() {
    let w = World::new();
    let user = w.settings_of("user");
    put(&user, "{\n  \"model\": \"fake-a\"\n}\n");
    let id = w.preview("user", set_model("fake-b"));
    put(&user, "{\n  \"model\": \"fake-outside\"\n}\n");
    assert_eq!(w.save(&id), json!({ "kind": "conflict" }));
    assert_eq!(read(&user), "{\n  \"model\": \"fake-outside\"\n}\n");

    fs::remove_file(&user).unwrap();
    let id = w.preview("user", set_model("fake-c"));
    put(&user, "{}\n");
    assert_eq!(w.save(&id), json!({ "kind": "conflict" }));
    assert_eq!(read(&user), "{}\n");

    let id = w.preview("user", set_model("fake-d"));
    fs::remove_file(&user).unwrap();
    assert_eq!(w.save(&id), json!({ "kind": "conflict" }));
    assert!(!user.exists());
    assert!(w.notices().is_empty());
}

#[test]
fn checks_run_again_at_the_save() {
    let w = World::new();
    let user = w.settings_of("user");
    put(&user, "{}\n");
    let viewer_id = w.grant_config(&user);
    let bad = "{ \"model\": ";
    let check = w
        .run(|deps| write::check_with(deps, &viewer_id, bad, WriteEnds::Lf))
        .map(|p| serde_json::to_value(p).unwrap())
        .unwrap_or_else(|e| panic!("check refused: {e}"));
    assert!(check["previewId"].is_null(), "{check}");
    assert!(!check["problems"].as_array().unwrap().is_empty(), "{check}");

    let saved = w.save(&hold(&w, bad.as_bytes()));
    assert_eq!(saved["kind"], "invalid", "{saved}");
    assert!(!saved["problems"].as_array().unwrap().is_empty(), "{saved}");

    let bypass = b"{\n  \"permissions\": { \"defaultMode\": \"bypassPermissions\" }\n}\n";
    let saved = w.save(&hold(&w, bypass));
    assert_refused_with(&Ok(saved), TEXT_NO_BYPASS);

    assert_eq!(read(&user), "{}\n");
    assert!(w.backups_of(&user).is_empty());
    assert!(w.notices().is_empty());
    assert!(w.consent.asked_nothing());
}

fn asks_once(start: Option<Value>, edits: Value, needle: &str) {
    let w = World::new();
    let user = w.settings_of("user");
    if let Some(start) = &start {
        put_json(&user, start);
    }
    let saved = w.apply("user", edits);
    assert_eq!(saved["kind"], "saved", "{saved}");
    asked_once_with(&w, needle);
    assert!(read(&user).contains(needle), "not written: {needle}");
}

fn editor_asks_once(path: &Path, before: &str, after: &str, needle: &str) {
    let w = World::new();
    let path = w.config.join(path);
    put(&path, before);
    let id = w.grant_config(&path);
    let outcome = w.editor_save(&id, &path, after).unwrap();
    assert_eq!(outcome["kind"], "saved", "{outcome}");
    asked_once_with(&w, needle);
    assert_eq!(read(&path), after);
}

fn restore_asks_once(start: Value, remove: &str, needle: &str) {
    let w = World::new();
    let user = w.settings_of("user");
    put_json(&user, &start);
    w.applied("user", json!([{ "op": "remove", "path": [remove] }]));
    assert!(w.consent.codes().is_empty(), "a removal asked");
    let item = w.user_settings_id();
    let backups = w.backups_by_id(&item);
    let preview = w
        .restore(&item, backups[0]["id"].as_str().unwrap())
        .unwrap();
    let saved = w.save(&held_id(&preview));
    assert_eq!(saved["kind"], "saved", "{saved}");
    asked_once_with(&w, needle);
    assert!(read(&user).contains(needle));
}

#[test]
fn new_commands_need_confirmation() {
    asks_once(None, add_hook("echo fake-new-hook"), "echo fake-new-hook");
    asks_once(
        Some(json!({ "statusLine": { "type": "command", "command": "echo fake-old-line" } })),
        json!([{ "op": "set", "path": ["statusLine", "command"], "value": "echo fake-new-line" }]),
        "echo fake-new-line",
    );
    asks_once(
        None,
        json!([{ "op": "set", "path": ["apiKeyHelper"], "value": "/fake/bin/key-helper" }]),
        "/fake/bin/key-helper",
    );
    asks_once(
        None,
        json!([{ "op": "set", "path": ["env"], "value": { "NODE_OPTIONS": "--require /fake/preload.js" } }]),
        "/fake/preload.js",
    );
    asks_once(
        None,
        json!([{ "op": "set", "path": ["enabledPlugins"], "value": { "a@m": true } }]),
        "a@m",
    );
    asks_once(
        Some(json!({ "permissions": { "allow": ["Read(./fake-a/**)"] } })),
        json!([{ "op": "insert", "path": ["permissions", "allow"], "index": 1, "value": "Bash(echo fake:*)" }]),
        "Bash(echo fake:*)",
    );
    asks_once(
        None,
        json!([{ "op": "set", "path": ["permissions"], "value": { "defaultMode": "acceptEdits" } }]),
        "acceptEdits",
    );

    editor_asks_once(
        Path::new("agents/reviewer.md"),
        "---\nname: reviewer\ndescription: Fake reviewer\n---\n\nFake body.\n",
        "---\nname: reviewer\ndescription: Fake reviewer\nhooks: echo fake-agent-hook\n---\n\nFake body.\n",
        "echo fake-agent-hook",
    );
    editor_asks_once(
        Path::new("commands/fake-run.md"),
        "---\ndescription: Fake run\n---\n\nRun it.\n",
        "---\ndescription: Fake run\n---\n\nRun it.\n!`echo fake-shell-line`\n",
        "echo fake-shell-line",
    );

    restore_asks_once(
        json!({ "hooks": { "PreToolUse": hook_group("echo fake-restored-hook") } }),
        "hooks",
        "echo fake-restored-hook",
    );
    restore_asks_once(
        json!({ "env": { "NODE_OPTIONS": "--require /fake/restored.js" } }),
        "env",
        "/fake/restored.js",
    );

    let w = World::new();
    let user = w.settings_of("user");
    put_json(
        &user,
        &json!({ "permissions": { "allow": ["Read(./fake-a/**)", "Read(./fake-b/**)"] } }),
    );
    w.applied(
        "user",
        json!([{ "op": "move", "path": ["permissions", "allow"], "from": 0, "to": 1 }]),
    );
    let moved = read(&user);
    assert!(
        moved.find("fake-b").unwrap() < moved.find("fake-a").unwrap(),
        "{moved}"
    );
    put_json(
        &user,
        &json!({ "hooks": { "PreToolUse": hook_group("echo fake-gone") } }),
    );
    w.applied("user", json!([{ "op": "remove", "path": ["hooks"] }]));
    assert!(w.consent.codes().is_empty(), "a move or a removal asked");

    full_but_masked(
        json!([{ "op": "set", "path": ["env"], "value": { "NODE_OPTIONS": FAKE_JWT } }]),
        FAKE_JWT,
    );
    let command = format!("curl -H 'Authorization: Bearer {FAKE_JWT}' https://fake.invalid/hook");
    full_but_masked(add_hook(&command), FAKE_JWT);
}

fn full_but_masked(edits: Value, secret: &str) {
    let w = World::new();
    let preview = w.preview_raw("user", edits).unwrap();
    let commands = preview["commands"].to_string();
    assert!(!commands.contains(secret), "{commands}");
    assert!(commands.contains(MASK), "{commands}");
    let saved = w.save(&held_id(&preview));
    assert_eq!(saved["kind"], "saved", "{saved}");
    let codes = w.consent.codes();
    assert_eq!(codes.len(), 1);
    assert!(
        texts(&codes[0]).contains(secret),
        "the dialog did not get the full text"
    );
}

fn hooks_off_world() -> World {
    let w = World::new();
    put_json(
        &w.settings_of("user"),
        &json!({ "disableAllHooks": true, "hooks": { "PreToolUse": hook_group("echo fake-user-hook") } }),
    );
    put_json(
        &w.settings_of("project"),
        &json!({ "hooks": { "PreToolUse": hook_group("echo fake-project-hook") } }),
    );
    w
}

fn asked_once_with_all(w: &World, needles: &[&str]) {
    for needle in needles {
        asked_once_with(w, needle);
    }
}

#[test]
fn guard_removals_need_confirmation() {
    let hooks = ["echo fake-user-hook", "echo fake-project-hook"];
    let w = hooks_off_world();
    w.applied(
        "user",
        json!([{ "op": "remove", "path": ["disableAllHooks"] }]),
    );
    asked_once_with_all(&w, &hooks);

    let w = hooks_off_world();
    let user = w.settings_of("user");
    let id = w.grant_config(&user);
    let text = format!(
        "{}\n",
        serde_json::to_string_pretty(
            &json!({ "hooks": { "PreToolUse": hook_group("echo fake-user-hook") } })
        )
        .unwrap()
    );
    let outcome = w.editor_save(&id, &user, &text).unwrap();
    assert_eq!(outcome["kind"], "saved", "{outcome}");
    asked_once_with_all(&w, &hooks);

    let w = hooks_off_world();
    w.applied(
        "user",
        json!([{ "op": "remove", "path": ["disableAllHooks"] }]),
    );
    w.applied(
        "user",
        json!([{ "op": "set", "path": ["disableAllHooks"], "value": true }]),
    );
    w.consent.clear();
    let item = w.user_settings_id();
    let backups = w.backups_by_id(&item);
    let preview = w
        .restore(&item, backups[0]["id"].as_str().unwrap())
        .unwrap();
    assert_eq!(w.save(&held_id(&preview))["kind"], "saved");
    asked_once_with_all(&w, &hooks);

    for (list, rule) in [
        ("deny", "Read(./fake-secrets/**)"),
        ("ask", "Bash(rm fake:*)"),
    ] {
        let w = World::new();
        put_json(
            &w.settings_of("user"),
            &json!({ "permissions": { list: [rule] } }),
        );
        w.applied(
            "user",
            json!([{ "op": "removeAt", "path": ["permissions", list], "index": 0 }]),
        );
        asked_once_with(&w, rule);
    }

    let w = World::new();
    put_json(
        &w.settings_of("user"),
        &json!({ "permissions": { "defaultMode": "plan" } }),
    );
    w.applied(
        "user",
        json!([{ "op": "set", "path": ["permissions", "defaultMode"], "value": "default" }]),
    );
    asked_once_with(&w, "");

    let w = World::new();
    let user = w.settings_of("user");
    put_json(
        &user,
        &json!({ "permissions": { "deny": ["Read(./fake-secrets/**)"] } }),
    );
    let item = w.user_settings_id();
    let preview = w
        .run(|deps| files::delete_with(deps, &item))
        .map(|p| serde_json::to_value(p).unwrap())
        .unwrap();
    assert_eq!(w.save(&held_id(&preview))["kind"], "saved");
    asked_once_with(&w, "Read(./fake-secrets/**)");
    assert!(!user.exists());

    let w = World::new();
    put_json(
        &w.settings_of("user"),
        &json!({ "permissions": { "deny": [], "defaultMode": "default" } }),
    );
    w.applied("user", json!([{ "op": "insert", "path": ["permissions", "deny"], "index": 0, "value": "Read(./fake/**)" }]));
    w.applied(
        "user",
        json!([{ "op": "set", "path": ["permissions", "defaultMode"], "value": "plan" }]),
    );
    assert!(w.consent.codes().is_empty(), "adding a guard asked");
}

#[test]
fn unknown_modes_need_confirmation() {
    for mode in ["acceptEdits", "autoApprove"] {
        let w = World::new();
        w.applied(
            "user",
            json!([{ "op": "set", "path": ["permissions"], "value": { "defaultMode": mode } }]),
        );
        asked_once_with(&w, mode);
    }
    let w = World::new();
    w.applied(
        "user",
        json!([{ "op": "set", "path": ["permissions"], "value": { "defaultMode": "plan" } }]),
    );
    assert!(w.consent.codes().is_empty(), "plan asked");
}

fn lines(text: &str) -> usize {
    text.matches('\n').count() + 1
}

fn command_of(chars: usize) -> String {
    (0..chars)
        .map(|i| match i {
            0 => 'é',
            i if i % 8 == 7 => ' ',
            _ => 'x',
        })
        .collect()
}

fn refused_long(w: &World, command: &str) {
    let saved = w.apply("user", add_hook(command));
    assert_eq!(
        saved,
        json!({ "kind": "invalid", "problems": [{ "path": "", "message": TEXT_CONFIRM_TOO_LONG }] })
    );
    assert!(
        w.consent.codes().is_empty(),
        "asked a dialog that does not fit"
    );
}

fn shown_once(w: &World, command: &str) -> String {
    let saved = w.apply("user", add_hook(command));
    assert_eq!(saved["kind"], "cancelled", "{saved}");
    let codes = w.consent.codes();
    assert_eq!(codes.len(), 1);
    w.consent.clear();
    confirm_text(&codes[0])
}

#[test]
fn long_confirmations_are_refused() {
    let w = World::new();
    w.consent.refuse_code.store(true, Ordering::SeqCst);
    let user = w.settings_of("user");
    put(&user, "{}\n");
    let max_chars = count(MAX_CONFIRM_CHARS);
    let max_lines = count(MAX_CONFIRM_LINES);

    let first = shown_once(&w, "c");
    let o = first.chars().count() - 1;
    let l = lines(&first);

    let fits = command_of(max_chars - o);
    assert_eq!(fits.chars().count(), max_chars - o);
    let shown = shown_once(&w, &fits);
    assert_eq!(shown.chars().count(), max_chars);
    assert!(confirm_fits(&shown));
    refused_long(&w, &command_of(max_chars - o + 1));

    let tall = vec!["c"; max_lines - l + 1].join("\n");
    let shown = shown_once(&w, &tall);
    assert_eq!(lines(&shown), max_lines);
    assert!(confirm_fits(&shown));
    refused_long(&w, &vec!["c"; max_lines - l + 2].join("\n"));

    assert_eq!(read(&user), "{}\n");
    assert!(w.backups_of(&user).is_empty());
}

fn hooks_json(commands: &[String]) -> Value {
    let hooks: Vec<Value> = commands
        .iter()
        .map(|c| json!({ "type": "command", "command": c }))
        .collect();
    json!({ "PreToolUse": [{ "matcher": "Bash", "hooks": hooks }] })
}

fn turn_back_on(user_hooks: usize, project_hooks: usize) -> String {
    let w = World::new();
    let name = |i: usize| format!("echo fake-hook-{i:02}");
    let user: Vec<String> = (0..user_hooks).map(name).collect();
    let project: Vec<String> = (user_hooks..user_hooks + project_hooks).map(name).collect();
    put_json(
        &w.settings_of("user"),
        &json!({ "disableAllHooks": true, "hooks": hooks_json(&user) }),
    );
    put_json(
        &w.settings_of("project"),
        &json!({ "hooks": hooks_json(&project) }),
    );
    w.applied(
        "user",
        json!([{ "op": "remove", "path": ["disableAllHooks"] }]),
    );
    let codes = w.consent.codes();
    assert_eq!(codes.len(), 1);
    let shown = confirm_text(&codes[0]);
    assert!(confirm_fits(&shown), "{shown}");
    shown
}

fn listed_hooks(shown: &str) -> Vec<usize> {
    shown
        .lines()
        .filter_map(|line| {
            let at = line.find("fake-hook-")? + "fake-hook-".len();
            line.get(at..at + 2)?.parse().ok()
        })
        .collect()
}

#[test]
fn turning_back_on_lists_hooks_to_fit() {
    let shown = turn_back_on(30, 30);
    let listed = listed_hooks(&shown);
    assert!(!listed.is_empty() && listed.len() < 60, "{listed:?}");
    assert_eq!(listed, (0..listed.len()).collect::<Vec<_>>());
    assert_eq!(
        shown.lines().last().unwrap(),
        format!("and {} more hooks", 60 - listed.len())
    );

    let shown = turn_back_on(2, 1);
    assert_eq!(listed_hooks(&shown), vec![0, 1, 2]);
    assert!(!shown.contains("more hooks"), "{shown}");
}

fn pretty(value: &Value) -> String {
    format!("{}\n", serde_json::to_string_pretty(value).unwrap())
}

#[test]
fn unparsed_old_files_hold_no_code() {
    let w = World::new();
    let user = w.settings_of("user");
    let broken = "{ \"hooks\": { \"PreToolUse\": [ { \"matcher\": \"Bash\", \"hooks\": [ { \"type\": \"command\", \"command\": \"echo fake-broken\" }\n";
    put(&user, broken);
    let id = w.grant_config(&user);
    let fixed = pretty(&json!({ "hooks": { "PreToolUse": hook_group("echo fake-broken") } }));
    let outcome = w.editor_save(&id, &user, &fixed).unwrap();
    assert_eq!(outcome["kind"], "saved", "{outcome}");
    asked_once_with(&w, "echo fake-broken");

    let w = World::new();
    put(&user_of(&w), broken);
    let id = w.grant_config(&user_of(&w));
    let bypass = pretty(&json!({ "permissions": { "defaultMode": "bypassPermissions" } }));
    let outcome = w.editor_save(&id, &user_of(&w), &bypass);
    assert_refused_with(&outcome, TEXT_NO_BYPASS);
    assert_eq!(read(&user_of(&w)), broken);
}

fn user_of(w: &World) -> PathBuf {
    w.settings_of("user")
}

fn bypass_edit() -> Value {
    json!([{ "op": "set", "path": ["permissions"], "value": { "defaultMode": "bypassPermissions" } }])
}

#[test]
fn default_mode_bypass_is_never_written() {
    let w = World::new();
    let user = user_of(&w);
    put(&user, "{}\n");
    assert_refused_with(&w.preview_raw("user", bypass_edit()), TEXT_NO_BYPASS);
    let id = w.grant_config(&user);
    let text = pretty(&json!({ "permissions": { "defaultMode": "bypassPermissions" } }));
    assert_refused_with(&w.editor_save(&id, &user, &text), TEXT_NO_BYPASS);
    let mode = json!([{ "op": "replaceHidden", "path": ["permissions", "defaultMode"], "value": "bypassPermissions" }]);
    put_json(
        &user,
        &json!({ "permissions": { "defaultMode": "default" } }),
    );
    assert_refused_with(&w.preview_raw("user", mode), TEXT_NO_BYPASS);
    assert!(!read(&user).contains("bypassPermissions"));

    let agent = w.config.join("agents").join("reviewer.md");
    put(
        &agent,
        "---\nname: reviewer\ndescription: Fake reviewer\n---\n\nFake.\n",
    );
    let id = w.grant_config(&agent);
    let text = "---\nname: reviewer\ndescription: Fake reviewer\npermissionMode: bypassPermissions\n---\n\nFake.\n";
    assert_refused_with(&w.editor_save(&id, &agent, text), TEXT_NO_BYPASS);
    assert!(!read(&agent).contains("bypassPermissions"));

    let w = World::new();
    let user = user_of(&w);
    put_json(
        &user,
        &json!({ "permissions": { "defaultMode": "bypassPermissions" } }),
    );
    w.applied(
        "user",
        json!([{ "op": "remove", "path": ["permissions", "defaultMode"] }]),
    );
    let item = w.user_settings_id();
    let backups = w.backups_by_id(&item);
    let restore = w.restore(&item, backups[0]["id"].as_str().unwrap());
    assert_refused_with(&restore, TEXT_NO_BYPASS);
    assert!(!read(&user).contains("bypassPermissions"));

    let w = World::new();
    let user = user_of(&w);
    let kept = "{\n  \"permissions\": {\"defaultMode\":\"bypassPermissions\"},\n  \"model\": \"fake-a\"\n}\n";
    put(&user, kept);
    w.applied("user", set_model("fake-b"));
    assert_eq!(read(&user), kept.replace("fake-a", "fake-b"));
}

#[test]
fn masks_are_never_sent_back() {
    let w = World::new();
    let user = user_of(&w);
    let start = pretty(
        &json!({ "env": { "API_TOKEN": "fake-token-keep-1" }, "permissions": { "allow": [] } }),
    );
    put(&user, &start);
    for edits in [
        json!([{ "op": "set", "path": ["model"], "value": MASK }]),
        json!([{ "op": "set", "path": ["env", "PLAIN"], "value": format!("a {MASK} b") }]),
        json!([{ "op": "insert", "path": ["permissions", "allow"], "index": 0, "value": format!("Bash({MASK})") }]),
        json!([{ "op": "replaceHidden", "path": ["env", "API_TOKEN"], "value": MASK }]),
    ] {
        assert_refused_with(&w.preview_raw("user", edits), TEXT_MASK_SENT);
    }
    assert_eq!(read(&user), start);
    assert!(w.consent.asked_nothing());
}

#[test]
fn masked_rules_move_and_remove() {
    let w = World::new();
    let user = user_of(&w);
    let secret = format!("Bash(curl -H 'Authorization: Bearer {FAKE_JWT}':*)");
    put_json(
        &user,
        &json!({ "permissions": { "allow": [secret, "Read(./fake-b/**)"] } }),
    );
    w.applied(
        "user",
        json!([{ "op": "move", "path": ["permissions", "allow"], "from": 0, "to": 1 }]),
    );
    let moved: Value = serde_json::from_str(&read(&user)).unwrap();
    assert_eq!(
        moved["permissions"]["allow"],
        json!(["Read(./fake-b/**)", secret])
    );
    assert!(!read(&user).contains(MASK));

    w.applied(
        "user",
        json!([{ "op": "removeAt", "path": ["permissions", "allow"], "index": 1 }]),
    );
    let left: Value = serde_json::from_str(&read(&user)).unwrap();
    assert_eq!(left["permissions"]["allow"], json!(["Read(./fake-b/**)"]));
    assert!(!read(&user).contains(FAKE_JWT));
}

#[test]
fn removed_commands_ask_nothing() {
    let w = World::new();
    put_json(
        &user_of(&w),
        &json!({
            "hooks": { "PreToolUse": hook_group("echo fake-hook") },
            "statusLine": { "type": "command", "command": "echo fake-line" },
            "apiKeyHelper": "/fake/bin/key-helper",
            "env": { "NODE_OPTIONS": "--require /fake/preload.js" },
            "enabledPlugins": { "a@m": true },
            "permissions": { "allow": ["Bash(echo fake:*)"], "defaultMode": "acceptEdits" }
        }),
    );
    for path in [
        json!(["hooks"]),
        json!(["statusLine"]),
        json!(["apiKeyHelper"]),
        json!(["env", "NODE_OPTIONS"]),
        json!(["enabledPlugins"]),
        json!(["permissions", "defaultMode"]),
    ] {
        w.applied("user", json!([{ "op": "remove", "path": path }]));
    }
    w.applied(
        "user",
        json!([{ "op": "removeAt", "path": ["permissions", "allow"], "index": 0 }]),
    );
    assert!(w.consent.asked_nothing(), "a removal asked");
}

#[test]
fn cancelled_dialogs_change_nothing() {
    let w = World::new();
    let user = user_of(&w);
    put(&user, "{}\n");
    w.consent.refuse_code.store(true, Ordering::SeqCst);
    assert_eq!(
        w.apply("user", add_hook("echo fake-cancelled")),
        json!({ "kind": "cancelled" })
    );
    w.consent.refuse_code.store(false, Ordering::SeqCst);
    w.consent.refuse_secret.store(true, Ordering::SeqCst);
    let secret =
        json!([{ "op": "set", "path": ["env"], "value": { "API_TOKEN": "fake-token-cancelled" } }]);
    assert_eq!(w.apply("user", secret), json!({ "kind": "cancelled" }));
    assert_eq!(w.consent.codes().len(), 1);
    assert_eq!(w.consent.secrets().len(), 1);

    let agent = w.config.join("agents").join("reviewer.md");
    let before = "---\nname: reviewer\ndescription: Fake reviewer\n---\n\nFake.\n";
    put(&agent, before);
    w.consent.refuse_code.store(true, Ordering::SeqCst);
    let id = w.grant_config(&agent);
    let after = "---\nname: reviewer\ndescription: Fake reviewer\nhooks: echo fake-cancelled\n---\n\nFake.\n";
    assert_eq!(
        w.editor_save(&id, &agent, after).unwrap()["kind"],
        "cancelled"
    );

    assert_eq!(read(&user), "{}\n");
    assert_eq!(read(&agent), before);
    assert!(w.backups_of(&user).is_empty());
    assert!(w.backups_of(&agent).is_empty());
    assert!(w.notices().is_empty());
}

#[test]
fn secret_values_need_confirmation() {
    for (name, value) in [("API_TOKEN", "fake-token-value"), ("FOO", FAKE_JWT)] {
        let w = World::new();
        let edits = json!([{ "op": "set", "path": ["env"], "value": { name: value } }]);
        w.applied("user", edits);
        let secrets = w.consent.secrets();
        assert_eq!(secrets, vec![vec![name.to_string()]]);
        assert!(!format!("{secrets:?}").contains(value));
        assert!(read(&user_of(&w)).contains(value));
    }
    let w = World::new();
    w.applied(
        "user",
        json!([{ "op": "set", "path": ["env"], "value": { "FOO": "plain-fake" } }]),
    );
    assert!(w.consent.secrets().is_empty());
}

fn kind(label: &str) -> ItemKind {
    match label {
        "settings" => ItemKind::Settings,
        "instructions" => ItemKind::Instructions,
        "memory" => ItemKind::Memory,
        "agent" => ItemKind::Agent,
        "command" => ItemKind::Command,
        "skill" => ItemKind::Skill,
        "outputStyle" => ItemKind::OutputStyle,
        other => panic!("no kind {other}"),
    }
}

fn level(label: &str) -> Level {
    match label {
        "user" => Level::User,
        "project" => Level::Project,
        "local" => Level::Local,
        other => panic!("no level {other}"),
    }
}

fn new_item(w: &World, at: &str, of: &str, name: &str) -> Result<Value, String> {
    let target = serde_json::from_value(w.target(at)).unwrap();
    w.run(|deps| files::new_with(deps, &target, kind(of), name))
        .map(|p| serde_json::to_value(p).unwrap())
}

fn create(w: &World, at: &str, of: &str, name: &str) -> Value {
    let preview = new_item(w, at, of, name).unwrap_or_else(|e| panic!("new refused: {e}"));
    w.save(&held_id(&preview))
}

fn delete(w: &World, item: &str) -> Result<Value, String> {
    w.run(|deps| files::delete_with(deps, item))
        .map(|p| serde_json::to_value(p).unwrap())
}

#[cfg(unix)]
fn mode(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[cfg(unix)]
#[test]
fn settings_files_are_created_private() {
    let w = World::new();
    let project = w.settings_of("project");
    w.applied("project", set_model("fake-model"));
    assert_eq!(mode(&project), 0o600);

    assert_eq!(create(&w, "user", "agent", "fake-agent")["kind"], "saved");
    let agent = w.config.join("agents").join("fake-agent.md");
    let probe = w.config.join("agents").join("fake-probe.md");
    fs::write(&probe, "x").unwrap();
    assert_eq!(mode(&agent), mode(&probe));
}

#[test]
fn folders_are_created_one_level_at_a_time() {
    let w = World::new();
    assert_eq!(create(&w, "user", "command", "a/b/fake-x")["kind"], "saved");
    let made = w
        .config
        .join("commands")
        .join("a")
        .join("b")
        .join("fake-x.md");
    assert_eq!(read(&made), "---\ndescription: \n---\n\n");

    #[cfg(unix)]
    {
        let w = World::new();
        let outside = w.base.join("outside");
        fs::create_dir_all(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, w.config.join("commands")).unwrap();
        let outcome = match new_item(&w, "user", "command", "a/fake-y") {
            Ok(p) if p["previewId"].is_string() => w.save_raw(&held_id(&p)),
            other => other,
        };
        assert!(
            !matches!(&outcome, Ok(v) if v["kind"] == "saved"),
            "{outcome:?}"
        );
        assert_eq!(
            fs::read_dir(&outside).unwrap().count(),
            0,
            "made through a link"
        );
    }
}

#[test]
fn new_items_use_their_templates() {
    let w = World::new();
    let k = w.project.clone();
    let named = |name: &str| format!("---\nname: {name}\ndescription: \n---\n\n");
    let cases = [
        (
            "user",
            "agent",
            "fake-agent",
            w.config.join("agents").join("fake-agent.md"),
            named("fake-agent"),
        ),
        (
            "project",
            "agent",
            "fake-agent",
            k.join(".claude").join("agents").join("fake-agent.md"),
            named("fake-agent"),
        ),
        (
            "user",
            "command",
            "ns/fake-cmd",
            w.config.join("commands").join("ns").join("fake-cmd.md"),
            "---\ndescription: \n---\n\n".to_string(),
        ),
        (
            "project",
            "skill",
            "fake-skill",
            k.join(".claude")
                .join("skills")
                .join("fake-skill")
                .join("SKILL.md"),
            named("fake-skill"),
        ),
        (
            "user",
            "outputStyle",
            "fake-style",
            w.config.join("output-styles").join("fake-style.md"),
            named("fake-style"),
        ),
        (
            "user",
            "instructions",
            "ignored",
            w.config.join("CLAUDE.md"),
            String::new(),
        ),
        (
            "project",
            "instructions",
            "ignored",
            k.join("CLAUDE.md"),
            String::new(),
        ),
        (
            "local",
            "instructions",
            "ignored",
            k.join("CLAUDE.local.md"),
            String::new(),
        ),
    ];
    for (at, of, name, path, bytes) in cases {
        let saved = create(&w, at, of, name);
        assert_eq!(saved["kind"], "saved", "{at} {of}: {saved}");
        assert_eq!(read(&path), bytes, "{}", path.display());
        let entry = w
            .state
            .ids
            .entry(saved["itemId"].as_str().unwrap())
            .unwrap();
        assert_eq!(entry.level, level(at), "{at} {of}");
        assert_eq!(entry.kind, kind(of), "{at} {of}");
        assert_eq!(fs::canonicalize(&entry.path).unwrap(), path);
        assert_refused_with(&new_item(&w, at, of, name), TEXT_EXISTS);
    }

    assert_eq!(
        create(&w, "project", "memory", "fake-topic")["kind"],
        "saved"
    );
    assert!(memory_dir(&w.config, &k).join("fake-topic.md").is_file());
    assert!(w.notices().len() >= 9);
}

#[test]
fn names_are_checked() {
    let w = World::new();
    let longest = format!("a{}", "b".repeat(63));
    let deepest: Vec<String> = (0..count(MAX_NEW_DEPTH))
        .map(|i| format!("ns{i}"))
        .collect();
    let fits = format!("{}/fake-x", deepest.join("/"));
    let deeper = format!("extra/{fits}");
    for name in [longest.as_str(), "a", "0-fake"] {
        let p = new_item(&w, "user", "agent", name).unwrap();
        assert!(p["previewId"].is_string(), "{name}: {p}");
    }
    let p = new_item(&w, "user", "command", &fits).unwrap();
    assert!(p["previewId"].is_string(), "{fits}: {p}");

    let too_long = format!("{longest}c");
    for (of, name) in [
        ("agent", too_long.as_str()),
        ("command", deeper.as_str()),
        ("agent", "../x"),
        ("command", "ns/../x"),
        ("agent", "A"),
        ("agent", "-x"),
        ("agent", "ns/x"),
        ("agent", ""),
    ] {
        assert_refused(&new_item(&w, "user", of, name));
    }
    assert!(!w.config.join("x.md").exists());
    assert!(!w.config.join("agents").exists());
}

#[test]
fn local_level_holds_settings_and_instructions() {
    let w = World::new();
    for of in ["agent", "command", "skill", "outputStyle"] {
        assert_refused_with(&new_item(&w, "local", of, "fake-item"), TEXT_LOCAL_KINDS);
    }
    let p = new_item(&w, "local", "instructions", "ignored").unwrap();
    assert!(p["previewId"].is_string(), "{p}");
}

#[test]
fn skills_with_other_files_are_not_deleted() {
    let w = World::new();
    let skill = w.config.join("skills").join("fake-skill");
    put(
        &skill.join("SKILL.md"),
        "---\nname: fake-skill\ndescription: Fake\n---\n\n",
    );
    put(&skill.join("helper.sh"), "echo fake\n");
    let item = w.issue(&skill.join("SKILL.md"), Level::User, ItemKind::Skill, None);
    assert_refused_with(&delete(&w, &item), TEXT_SKILL_FILES);
    assert!(skill.join("SKILL.md").is_file());

    fs::remove_file(skill.join("helper.sh")).unwrap();
    let preview = delete(&w, &item).unwrap();
    assert_eq!(w.save(&held_id(&preview))["kind"], "saved");
    assert!(!skill.exists(), "the skill's folder stayed");

    let memory = memory_dir(&w.config, &w.project);
    put(&memory.join("fake-topic.md"), "fake memory\n");
    let item = w.issue(
        &memory.join("fake-topic.md"),
        Level::User,
        ItemKind::Memory,
        Some(&w.project),
    );
    let preview = delete(&w, &item).unwrap();
    assert_eq!(w.save(&held_id(&preview))["kind"], "saved");
    assert!(!memory.join("fake-topic.md").exists());
    assert!(memory.is_dir(), "the memory folder went");
}

#[test]
fn one_config_write_at_a_time() {
    let w = World::new();
    let user = user_of(&w);
    put(&user, "{}\n");
    w.consent.delay_ms.store(300, Ordering::SeqCst);
    let a = w.preview("user", add_hook("echo fake-thread-a"));
    let b = w.preview("user", add_hook("echo fake-thread-b"));
    let (first, second) = thread::scope(|scope| {
        let one = scope.spawn(|| w.save(&a));
        let two = scope.spawn(|| w.save(&b));
        (one.join().unwrap(), two.join().unwrap())
    });
    let mut kinds = vec![first["kind"].clone(), second["kind"].clone()];
    kinds.sort_by_key(|k| k.to_string());
    assert_eq!(kinds, vec![json!("conflict"), json!("saved")]);
    assert_eq!(w.consent.codes().len(), 1, "the second save asked too");
    let text = read(&user);
    let written = ["fake-thread-a", "fake-thread-b"]
        .iter()
        .filter(|c| text.contains(*c))
        .count();
    assert_eq!(written, 1, "{text}");
    assert_eq!(w.backups_of(&user).len(), 1);
}

#[test]
fn config_open_grants_config_origin() {
    let w = World::new();
    let user = user_of(&w);
    put(&user, "{\n  \"model\": \"fake-a\"\n}\n");
    let item = w.user_settings_id();
    let path = w
        .run(|deps| files::open_with(deps, &item))
        .unwrap_or_else(|e| panic!("open refused: {e}"));
    assert_eq!(PathBuf::from(&path), user);
    let (id, _granted) = w.viewer.admit(&path, &ResolvedPaths::new(8), &[]).unwrap();
    assert_eq!(w.viewer.origin(&id), Some(Origin::Config));

    let managed = w.base.join("managed");
    let file = managed.join("managed-settings.json");
    put(&file, "{}\n");
    let roots = Roots {
        config: w.config.clone(),
        managed: vec![managed],
        project: None,
    };
    let id = w.grant_config(&file);
    let text = editor_open_routed(&w.viewer, &id, &w.known, &roots, &|_| None)
        .map(|t| serde_json::to_value(t).unwrap())
        .unwrap_or_else(|e| panic!("open refused: {e}"));
    assert_eq!(text["writable"], false, "{text}");
    assert_eq!(text["readOnly"], TEXT_MANAGED, "{text}");
}

#[test]
fn settings_with_secrets_do_not_open_as_text() {
    let w = World::new();
    let user = user_of(&w);
    let roots = w.roots();
    put_json(&user, &json!({ "env": { "API_TOKEN": "fake-token-x" } }));
    let item = w.user_settings_id();
    assert_eq!(
        w.run(|deps| files::open_with(deps, &item)),
        Err(TEXT_SECRET_FILE.to_string())
    );
    assert_eq!(
        files::text_refused(&user, &roots, &w.known),
        Some(TEXT_SECRET_FILE)
    );

    put(&user, &format!("{{ \"env\": {{ \"FOO\": \"{FAKE_JWT}\" "));
    assert_eq!(
        files::text_refused(&user, &roots, &w.known),
        Some(TEXT_SECRET_FILE)
    );
    put(&user, "{ \"model\": \"fake-a\" ");
    assert_eq!(files::text_refused(&user, &roots, &w.known), None);

    put_json(&user, &json!({ "model": "fake-a" }));
    assert_eq!(files::text_refused(&user, &roots, &w.known), None);
    assert!(w.run(|deps| files::open_with(deps, &item)).is_ok());

    let agent = w.config.join("agents").join("reviewer.md");
    put(
        &agent,
        &format!("---\nname: reviewer\ndescription: {FAKE_JWT}\n---\n"),
    );
    assert_eq!(files::text_refused(&agent, &roots, &w.known), None);
}

#[test]
fn form_edits_keep_line_ends() {
    let w = World::new();
    let user = user_of(&w);
    put(
        &user,
        "{\r\n  \"model\": \"fake-a\",\r\n  \"env\": {}\r\n}\r\n",
    );
    w.applied("user", set_model("fake-b"));
    w.applied(
        "user",
        json!([{ "op": "set", "path": ["outputStyle"], "value": "fake-style" }]),
    );
    let text = read(&user);
    assert!(
        text.contains("fake-b") && text.contains("fake-style"),
        "{text}"
    );
    assert!(text.ends_with("}\r\n"), "{text:?}");
    assert_eq!(
        text.matches('\n').count(),
        text.matches("\r\n").count(),
        "{text:?}"
    );
}

#[test]
fn hidden_values_are_kept_or_replaced() {
    let w = World::new();
    let user = user_of(&w);
    let start = "{\n  \"env\": {\n    \"API_TOKEN\": \"fake-token-keep-1\"\n  },\n  \"model\": \"fake-a\"\n}\n";
    put(&user, start);
    w.applied("user", set_model("fake-b"));
    assert_eq!(read(&user), start.replace("fake-a", "fake-b"));

    let refused = w.preview_raw(
        "user",
        json!([{ "op": "set", "path": ["env", "API_TOKEN"], "value": "fake-plain" }]),
    );
    assert_refused(&refused);
    assert!(read(&user).contains("fake-token-keep-1"));

    w.applied(
        "user",
        json!([{ "op": "replaceHidden", "path": ["env", "API_TOKEN"], "value": "fake-token-new-2" }]),
    );
    let text = read(&user);
    assert!(
        text.contains("fake-token-new-2") && !text.contains("fake-token-keep-1"),
        "{text}"
    );
}
