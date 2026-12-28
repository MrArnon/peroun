mod config_common;

use std::fs;
use std::sync::atomic::Ordering;

use config_common::*;
use peroun_config::hooks::{HookShell, hooks_of};
use peroun_config::locations::memory_dir;
use peroun_config::{ItemKind, Level};
use peroun_lib::config::confirm::{confirm_fits, run_text};
use peroun_lib::config::hooks::hook_set_on_with;
use peroun_lib::config::off::{OffRecord, OffRecords};
use peroun_lib::config::overview::{OverviewDeps, overview_with};
use peroun_lib::config::run::{hook_run_with, hook_shell};
use peroun_lib::config::types::{
    HookRun, MAX_CONFIRM_CHARS, MAX_CONFIRM_LINES, MAX_OFF_HOOKS, MAX_PEROUN_CONFIG_BYTES,
    TEXT_CONFIRM_TOO_LONG, TEXT_MASK_SENT, TEXT_REVIEW_EXPIRED, TEXT_SECRET_FILE,
};
use peroun_lib::config::write;
use peroun_lib::config::{TEXT_NOT_EMPTY, private_folder};
use peroun_lib::editor::SearchQuery;
use peroun_lib::editor::search::{SearchRuns, files_search_in};
use peroun_lib::{Profile, ProfileKind, ProfileStore};
use peroun_secrets::SecretStore;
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
    let path = std::env::var_os("PATH").unwrap_or_default();
    peroun_git::git_program(&std::env::split_paths(&path).collect::<Vec<_>>())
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

const TOO_MANY: &str = "Too many hooks are turned off; turn some on or remove them";

fn big_record(n: usize, folder: &std::path::Path) -> OffRecord {
    OffRecord {
        key: format!("{n:016x}"),
        level: Level::Project,
        folder: Some(folder.to_path_buf()),
        event: "PreToolUse".to_string(),
        matcher: Some("Bash".to_string()),
        json: json!({ "type": "command", "command": format!("echo {}", "f".repeat(8000)) }),
        off_ms: START_MS,
    }
}

// Records until the next big one would pass the file's size cap.
fn fill(records: &OffRecords, folder: &std::path::Path) -> usize {
    let mut n = 0;
    while records.fits(&big_record(n, folder)).is_ok() {
        records.add(big_record(n, folder)).unwrap();
        n += 1;
    }
    n
}

#[test]
fn records_stay_under_the_file_cap() {
    let w = World::new();
    let path = w.base.join("records").join("agent-config.json");
    let records = OffRecords::open(path.clone());
    let n = fill(&records, &w.project);
    assert!(n < count(MAX_OFF_HOOKS), "{n}");
    assert_eq!(
        records.add(big_record(n, &w.project)),
        Err(TOO_MANY.to_string())
    );
    assert!(size(fs::metadata(&path).unwrap().len()) <= size(MAX_PEROUN_CONFIG_BYTES));
    let again = OffRecords::open(path);
    assert_eq!(again.status(), None);
    assert_eq!(again.rows(Level::Project, Some(&w.project)).len(), n);
}

fn hook_id(w: &World) -> String {
    let path = w.settings_of("project");
    let value: serde_json::Value = serde_json::from_str(&read(&path)).unwrap();
    let hook = hooks_of(Level::Project, Some(&w.project), &value).remove(0);
    let item = w.issue(&path, Level::Project, ItemKind::Settings, Some(&w.project));
    format!("{item}/{}", hook.key)
}

#[test]
fn a_hook_is_kept_when_its_record_would_not_fit() {
    let w = World::new();
    let command = format!("echo {}", "g".repeat(8000));
    put_json(
        &w.settings_of("project"),
        &json!({ "hooks": { "PreToolUse": hook_group(&command) } }),
    );
    let before = read(&w.settings_of("project"));
    let other = w.base.join("other");
    fill(&w.state.off, &other);
    let off = w.run(|deps| hook_set_on_with(deps, &hook_id(&w), false));
    assert_eq!(off.err(), Some(TOO_MANY.to_string()));
    assert_eq!(read(&w.settings_of("project")), before);
}

#[test]
fn a_held_turn_off_is_refused_when_the_records_filled_since() {
    let w = World::new();
    let command = format!("echo {}", "h".repeat(8000));
    put_json(
        &w.settings_of("project"),
        &json!({ "hooks": { "PreToolUse": hook_group(&command) } }),
    );
    let before = read(&w.settings_of("project"));
    let preview = w
        .run(|deps| hook_set_on_with(deps, &hook_id(&w), false))
        .unwrap();
    let id = preview.preview_id.clone().unwrap();
    fill(&w.state.off, &w.base.join("other"));
    assert_eq!(w.save_raw(&id), Err(TOO_MANY.to_string()));
    assert_eq!(read(&w.settings_of("project")), before);
}

fn run_hook(w: &World, hook: serde_json::Value) -> Result<Option<HookRun>, String> {
    put_json(
        &w.settings_of("project"),
        &json!({ "hooks": { "PreToolUse": [{ "matcher": "Bash", "hooks": [hook] }] } }),
    );
    let temp = w.base.join("runs");
    fs::create_dir_all(&temp).unwrap();
    let id = hook_id(w);
    w.run(|deps| hook_run_with(deps, &temp, &id, "{}"))
}

fn command_hook(command: &str) -> serde_json::Value {
    json!({ "type": "command", "command": command })
}

#[test]
fn a_test_run_too_long_to_show_is_refused_before_asking() {
    let shell = hook_shell(&World::new().env, HookShell::Default)
        .map(|s| s.program.to_string_lossy().into_owned())
        .unwrap_or_default();
    let room = count(MAX_CONFIRM_CHARS) - run_text("", &shell).chars().count();
    let w = World::new();
    let long = format!("echo {}", "x".repeat(room - 4));
    assert_eq!(
        run_hook(&w, command_hook(&long)).err(),
        Some(TEXT_CONFIRM_TOO_LONG.to_string())
    );
    let lines = vec!["echo fake"; count(MAX_CONFIRM_LINES) - 2].join("\n");
    assert_eq!(
        run_hook(&w, command_hook(&lines)).err(),
        Some(TEXT_CONFIRM_TOO_LONG.to_string())
    );
    assert!(w.consent.asked_nothing());

    let fits = format!("echo {}", "x".repeat(room - 5));
    assert!(confirm_fits(&run_text(&fits, &shell)));
    let lines = vec!["echo fake"; count(MAX_CONFIRM_LINES) - 3].join("\n");
    assert!(confirm_fits(&run_text(&lines, &shell)));
    #[cfg(unix)]
    {
        assert_eq!(run_hook(&w, command_hook(&fits)), Ok(None));
        assert_eq!(run_hook(&w, command_hook(&lines)), Ok(None));
        assert!(!w.consent.asked_nothing());
    }
}

fn hook_rows(w: &World) -> Vec<serde_json::Value> {
    let prov = |_: &std::path::Path| Err("fake: never asked".to_string());
    let deps = OverviewDeps {
        env: &w.env,
        known: &w.known,
        ids: &w.state.ids,
        off: &w.state.off,
        live: &[],
        profiles: &[],
        scratch: &w.base,
        provenance: &prov,
        rulings: None,
    };
    let folder = s(&w.project);
    let overview = overview_with(&deps, Some(&folder)).unwrap();
    let overview = serde_json::to_value(&overview).unwrap();
    overview["hooks"].as_array().unwrap().clone()
}

#[test]
fn test_run_is_offered_only_where_it_runs() {
    let w = World::new();
    let mut with_message = command_hook("echo fake");
    with_message["statusMessage"] = json!("fake status");
    let asked = run_hook(&w, with_message);
    assert_eq!(hook_rows(&w)[0]["runnable"], true);
    #[cfg(unix)]
    assert_eq!(asked, Ok(None));
    #[cfg(not(unix))]
    let _ = asked;

    for member in [
        json!({ "args": ["fake"] }),
        json!({ "shell": "powershell" }),
    ] {
        let mut hook = command_hook("echo fake");
        for (k, v) in member.as_object().unwrap() {
            hook[k] = v.clone();
        }
        let refused = run_hook(&w, hook).unwrap_err();
        assert!(refused.contains('`'), "{refused}");
        assert_eq!(hook_rows(&w)[0]["runnable"], false);
    }
}

struct NoKeychain(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl SecretStore for NoKeychain {
    fn get(&self, _id: &str) -> Result<Option<String>, String> {
        self.0.store(true, Ordering::SeqCst);
        Ok(Some("fake-secret".to_string()))
    }
    fn set(&self, _id: &str, _secret: &str) -> Result<(), String> {
        Ok(())
    }
    fn delete(&self, _id: &str) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn profile_names_never_read_the_keychain() {
    let w = World::new();
    let read = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let store = ProfileStore::new(
        &w.base.join("profiles.json"),
        Box::new(NoKeychain(read.clone())),
    );
    let fake = Profile {
        id: "k1".to_string(),
        name: "Fake key".to_string(),
        kind: ProfileKind::AnthropicApiKey,
        models: None,
        default_model: None,
        has_secret: false,
    };
    store.save(fake, Some("fake-secret".to_string())).unwrap();
    read.store(false, Ordering::SeqCst);
    let names = store.names().unwrap();
    assert_eq!(names.len(), 2, "{names:?}");
    assert_eq!(names[1], ("k1".to_string(), "Fake key".to_string()));
    assert!(!read.load(Ordering::SeqCst), "the keychain was read");
}

#[test]
fn the_everywhere_folder_is_private_and_empty() {
    let w = World::new();
    let folder = w.base.join("cache").join("config-everywhere");
    fs::create_dir_all(&folder).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let made = private_folder(&folder, true).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&made).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
    }
    put(&made.join("CLAUDE.md"), "fake planted\n");
    assert_eq!(
        private_folder(&folder, true),
        Err(TEXT_NOT_EMPTY.to_string())
    );
    assert!(private_folder(&folder, false).is_ok());
}

#[test]
fn project_search_leaves_out_settings_files_with_hidden_values() {
    let Some(git) = git() else {
        return;
    };
    let w = World::new();
    let claude = w.project.join(".claude");
    put_json(
        &claude.join("settings.local.json"),
        &json!({ "env": { "FAKE_NEEDLE_TOKEN": FAKE_JWT } }),
    );
    put_json(
        &claude.join("settings.json"),
        &json!({ "env": { "FAKE_NEEDLE_PLAIN": "1" } }),
    );
    put(&w.project.join("notes.txt"), "FAKE_NEEDLE_TOKEN is set\n");
    let query = SearchQuery {
        text: "FAKE_NEEDLE".to_string(),
        match_case: true,
        whole_word: false,
        regex: false,
        include: None,
    };
    let found = files_search_in(
        &SearchRuns::default(),
        &s(&w.project),
        &query,
        &w.known,
        &git,
        &w.roots(),
    )
    .unwrap();
    let shown = serde_json::to_string(&found).unwrap();
    assert!(!shown.contains(FAKE_JWT), "{shown}");
    let paths: Vec<&str> = found.files.iter().map(|f| f.path.as_str()).collect();
    assert!(paths.contains(&"notes.txt"), "{paths:?}");
    assert!(paths.contains(&".claude/settings.json"), "{paths:?}");
    assert!(!paths.contains(&".claude/settings.local.json"), "{paths:?}");
    assert_eq!(found.matches, 2);
}

#[test]
fn a_cancelled_question_keeps_the_review_to_save_after_all() {
    let w = World::new();
    let id = w.preview("user", add_hook("echo fake-hook"));
    w.consent.refuse_code.store(true, Ordering::SeqCst);
    assert_eq!(w.save(&id)["kind"], "cancelled");
    assert!(!w.settings_of("user").exists());
    w.consent.refuse_code.store(false, Ordering::SeqCst);
    assert_eq!(w.save(&id)["kind"], "saved");
    assert_eq!(w.save_raw(&id), Err(TEXT_REVIEW_EXPIRED.to_string()));

    let id = w.preview("user", set_model());
    w.advance(PREVIEW_TTL_MS);
    assert_eq!(w.save_raw(&id), Err(TEXT_REVIEW_EXPIRED.to_string()));
}
