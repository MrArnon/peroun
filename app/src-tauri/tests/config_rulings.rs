mod config_common;

use std::cell::{Cell, RefCell};
use std::fs;
use std::path::{Path, PathBuf};

use config_common::*;
use peroun_config::hooks::hooks_of;
use peroun_config::{ItemKind, Level};
use peroun_lib::config::deleted::deleted_with;
use peroun_lib::config::files;
use peroun_lib::config::hooks::hook_set_on_with;
use peroun_lib::config::overview::{OverviewDeps, overview_with};
use peroun_lib::config::rulings::{Rulings, ensure_with, record, refusal};
use peroun_lib::config::types::{ConfigProvenance, TEXT_OTHER_CONFIG_DIR, TEXT_SAME_FILE};
use peroun_lib::config::write::config_route;
use peroun_lib::editor::save::editor_open_routed;
use serde_json::{Value, json};

type Prov<'a> = &'a dyn Fn(&Path) -> Result<ConfigProvenance, String>;

const AGENT: &str = "---\nname: fake-gone\ndescription: Fake agent\n---\n\nFake.\n";

fn answer(tiers: Value) -> ConfigProvenance {
    let effective = json!({
        "model": null, "envModel": null, "defaultMode": null, "outputStyle": null,
        "disableAllHooks": false, "managedHooksOnly": false, "managedRulesOnly": false
    });
    serde_json::from_value(json!({ "tiers": tiers, "effective": effective, "error": null }))
        .unwrap()
}

fn tier(source: &str, path: &Path) -> Value {
    json!({ "source": source, "path": s(path), "keys": ["model"] })
}

fn user_at(file: &Path) -> ConfigProvenance {
    answer(json!([tier("user", file)]))
}

// A provenance naming `file` as the user tier, keeping every folder it is asked at.
fn recorded<'a>(
    asked: &'a RefCell<Vec<PathBuf>>,
    file: PathBuf,
) -> impl Fn(&Path) -> Result<ConfigProvenance, String> + 'a {
    move |cwd: &Path| {
        asked.borrow_mut().push(cwd.to_path_buf());
        Ok(user_at(&file))
    }
}

fn own(w: &World) -> PathBuf {
    w.config.join("settings.json")
}

fn other(w: &World) -> PathBuf {
    let file = w.base.join("other-config").join("settings.json");
    if !file.exists() {
        put(&file, "{ \"model\": \"fake-other\" }\n");
    }
    file
}

fn scratch(w: &World) -> PathBuf {
    let dir = w.base.join("scratch");
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn overview(
    w: &World,
    folder: Option<&Path>,
    provenance: Prov<'_>,
    rulings: Option<&Rulings>,
) -> Value {
    let scratch = scratch(w);
    let deps = OverviewDeps {
        env: &w.env,
        known: &w.known,
        ids: &w.state.ids,
        off: &w.state.off,
        live: &[],
        profiles: &[],
        scratch: &scratch,
        provenance,
        rulings,
    };
    let folder = folder.map(s);
    let o = overview_with(&deps, folder.as_deref()).unwrap_or_else(|e| panic!("{e}"));
    serde_json::to_value(o).unwrap()
}

fn read_only<'a>(o: &'a Value, level: &str) -> &'a Value {
    let levels = o["levels"].as_array().unwrap();
    let info = levels.iter().find(|l| l["level"] == level);
    &info.unwrap_or_else(|| panic!("no {level} level in {levels:?}"))["readOnly"]
}

fn to_value<T: serde::Serialize>(v: T) -> Value {
    serde_json::to_value(v).unwrap()
}

fn set_model(value: &str) -> Value {
    json!([{ "op": "set", "path": ["model"], "value": value }])
}

fn pretty(value: &Value) -> String {
    format!("{}\n", serde_json::to_string_pretty(value).unwrap())
}

fn user_settings(model: &str) -> Value {
    json!({ "model": model, "hooks": { "PreToolUse": hook_group("echo fake-user-hook") } })
}

fn user_files(w: &World) -> (PathBuf, PathBuf) {
    let settings = own(w);
    put_json(&settings, &user_settings("fake-v1"));
    let claude = w.config.join("CLAUDE.md");
    put(&claude, "# Fake user notes\n");
    (settings, claude)
}

fn rule_user(w: &World) {
    record(
        &w.state.rulings,
        None,
        &[(own(w), Level::User, TEXT_OTHER_CONFIG_DIR)],
    );
}

fn new_at(w: &World, level: &str, kind: ItemKind, name: &str) -> Result<Value, String> {
    let target = serde_json::from_value(w.target(level)).unwrap();
    w.run(|deps| files::new_with(deps, &target, kind, name))
        .map(to_value)
}

fn delete(w: &World, item: &str) -> Result<Value, String> {
    w.run(|deps| files::delete_with(deps, item)).map(to_value)
}

fn hook_off(w: &World, hook_id: &str) -> Result<Value, String> {
    w.run(|deps| hook_set_on_with(deps, hook_id, false))
        .map(to_value)
}

fn user_hook_id(w: &World) -> String {
    let value: Value = serde_json::from_str(&read(&own(w))).unwrap();
    let hook = hooks_of(Level::User, None, &value).remove(0);
    format!("{}/{}", w.user_settings_id(), hook.key)
}

// The read-only line exactly as `editor_open` builds it from the route and the rulings.
fn opened(w: &World, id: &str) -> Value {
    let roots = w.roots();
    let rulings = &w.state.rulings;
    let refused = |p: &Path| {
        config_route(p, &roots, &w.known)
            .and_then(Result::ok)
            .and_then(|e| refusal(rulings, p, e.level))
            .map(str::to_string)
    };
    editor_open_routed(&w.viewer, id, &w.known, &roots, &refused)
        .map(to_value)
        .unwrap_or_else(|e| panic!("open refused: {e}"))
}

fn err(line: &str) -> Result<Value, String> {
    Err(line.to_string())
}

// A refused preview holds no review and names the line as a problem of the whole file.
fn assert_refused_preview(result: &Result<Value, String>, line: &str) {
    let preview = result
        .as_ref()
        .unwrap_or_else(|e| panic!("an error, not a preview: {e}"));
    assert!(preview["previewId"].is_null(), "{preview}");
    let problems = preview["problems"].as_array().unwrap();
    let want = json!({ "path": "", "message": line });
    assert!(problems.contains(&want), "{want} not in {preview}");
}

fn user_refused(w: &World, line: &str) {
    assert_refused_preview(&w.preview_raw("user", set_model("fake-refused")), line);
    assert_eq!(
        new_at(w, "user", ItemKind::Agent, "fake-refused"),
        err(line)
    );
    assert!(!w.config.join("agents").exists());
}

fn user_lands(w: &World, model: &str) {
    w.applied("user", set_model(model));
    assert!(read(&own(w)).contains(model), "{}", read(&own(w)));
}

#[test]
fn ruled_user_level_refuses_every_path() {
    let w = World::new();
    let (settings, claude) = user_files(&w);
    for path in [&settings, &claude] {
        w.state.backups.before(path, START_MS).unwrap();
    }
    let early = w.preview("user", set_model("fake-early"));
    let hook = user_hook_id(&w);
    let settings_id = w.user_settings_id();
    let claude_id = w.issue(&claude, Level::User, ItemKind::Instructions, None);
    let settings_grant = w.grant_config(&settings);
    let claude_grant = w.grant_config(&claude);
    let before = [read(&settings), read(&claude)];
    let backups = [w.backups_of(&settings), w.backups_of(&claude)];
    rule_user(&w);
    let line = TEXT_OTHER_CONFIG_DIR;

    assert_refused_preview(&w.preview_raw("user", set_model("fake-late")), line);
    assert_eq!(w.save_raw(&early), err(line));
    assert_refused_with(&hook_off(&w, &hook), line);
    assert_eq!(
        new_at(&w, "user", ItemKind::Instructions, "ignored"),
        err(line)
    );
    assert_eq!(new_at(&w, "user", ItemKind::Agent, "fake-new"), err(line));
    for (item, path) in [(&settings_id, &settings), (&claude_id, &claude)] {
        assert_eq!(delete(&w, item), err(line), "{}", path.display());
        let backup = w.state.backups.list(path)[0].id.clone();
        assert_eq!(w.restore(item, &backup), err(line), "{}", path.display());
    }
    let text = pretty(&user_settings("fake-editor"));
    assert_eq!(w.routed_save(&settings_grant, &settings, &text), err(line));
    assert_eq!(
        w.routed_save(&claude_grant, &claude, "# Fake edit\n"),
        err(line)
    );

    assert_eq!([read(&settings), read(&claude)], before);
    assert_eq!([w.backups_of(&settings), w.backups_of(&claude)], backups);
    assert!(!w.config.join("agents").exists());
    assert!(w.consent.asked_nothing());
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

fn same_file(w: &World) {
    let file = own(w);
    put_json(&file, &user_settings("fake-home"));
    let prov = |_: &Path| Ok(answer(json!([tier("user", &file), tier("project", &file)])));
    let o = overview(w, Some(&w.home), &prov, Some(&w.state.rulings));
    assert_eq!(read_only(&o, "project"), TEXT_SAME_FILE);
    assert_eq!(read_only(&o, "user"), &Value::Null);
}

#[test]
fn same_file_project_level_is_refused() {
    let w = home_world();
    same_file(&w);
    let settings = w.settings_of("project");
    assert_eq!(settings, own(&w));
    let before = read(&settings);
    let line = TEXT_SAME_FILE;

    assert_refused_preview(&w.preview_raw("project", set_model("fake-project")), line);
    let claude = w.home.join("CLAUDE.md");
    assert_eq!(
        new_at(&w, "project", ItemKind::Instructions, "ignored"),
        err(line)
    );
    assert!(!claude.exists());
    put(&claude, "# Fake project notes\n");
    let grant = w.grant_config(&claude);
    assert_eq!(w.routed_save(&grant, &claude, "# Fake edit\n"), err(line));
    let item = w.issue(
        &claude,
        Level::Project,
        ItemKind::Instructions,
        Some(&w.home),
    );
    assert_eq!(delete(&w, &item), err(line));
    assert_eq!(read(&claude), "# Fake project notes\n");
    assert_eq!(read(&settings), before);

    w.applied("local", set_model("fake-local"));
    let local = w.settings_of("local");
    assert!(read(&local).contains("fake-local"), "{}", read(&local));
    assert_eq!(read(&settings), before);
}

#[test]
fn same_file_leaves_the_user_level_writable() {
    let w = home_world();
    same_file(&w);

    w.preview("user", set_model("fake-user"));
    let hook = hook_off(&w, &user_hook_id(&w)).unwrap_or_else(|e| panic!("{e}"));
    assert!(hook["previewId"].is_string(), "{hook}");

    let file = own(&w);
    let grant = w.grant_config(&file);
    assert_eq!(opened(&w, &grant)["readOnly"], Value::Null);
    let text = pretty(&user_settings("fake-editor"));
    let saved = w
        .routed_save(&grant, &file, &text)
        .unwrap_or_else(|e| panic!("editor save refused: {e}"));
    assert_eq!(saved["kind"], "saved", "{saved}");
    assert_eq!(read(&file), text);

    let gone = w.config.join("agents").join("fake-gone.md");
    put(&gone, AGENT);
    w.state.backups.before(&gone, START_MS).unwrap();
    fs::remove_file(&gone).unwrap();
    let listed: Vec<Value> = w
        .run(|deps| deleted_with(deps))
        .unwrap_or_else(|e| panic!("{e}"))
        .into_iter()
        .map(to_value)
        .collect();
    let found = listed.iter().find(|d| d["path"] == s(&gone));
    let found = found.unwrap_or_else(|| panic!("{} not in {listed:?}", gone.display()));
    assert_eq!(found["level"], "user", "{found}");
}

#[test]
fn user_ruling_clears_from_any_overview() {
    let mut w = World::new();
    let beta = w.home.join("work").join("beta");
    fs::create_dir_all(&beta).unwrap();
    w.known.push(beta.clone());
    put(&own(&w), "{}\n");
    let alpha = w.project.clone();
    let asked = RefCell::new(Vec::<PathBuf>::new());
    let r = Some(&w.state.rulings);
    let line = TEXT_OTHER_CONFIG_DIR;

    let o = overview(&w, Some(&alpha), &recorded(&asked, other(&w)), r);
    assert_eq!(read_only(&o, "user"), line);
    user_refused(&w, line);
    let o = overview(&w, None, &recorded(&asked, own(&w)), r);
    assert_eq!(read_only(&o, "user"), &Value::Null);
    user_lands(&w, "fake-everywhere");
    let at_alpha = asked.borrow().iter().filter(|c| **c == alpha).count();
    assert_eq!(at_alpha, 1, "{:?}", asked.borrow());

    overview(&w, Some(&alpha), &recorded(&asked, other(&w)), r);
    user_refused(&w, line);
    overview(&w, Some(&beta), &recorded(&asked, own(&w)), r);
    user_lands(&w, "fake-beta");

    let alpha_settings = w.settings_of("project");
    record(
        &w.state.rulings,
        Some(&alpha),
        &[
            (own(&w), Level::User, line),
            (alpha_settings.clone(), Level::Project, TEXT_SAME_FILE),
        ],
    );
    user_refused(&w, line);
    overview(&w, Some(&beta), &recorded(&asked, own(&w)), r);
    user_lands(&w, "fake-beta-again");
    let project = w.preview_raw("project", set_model("fake-project"));
    assert_refused_preview(&project, TEXT_SAME_FILE);
    assert!(!alpha_settings.exists());

    overview(&w, Some(&alpha), &recorded(&asked, other(&w)), r);
    user_refused(&w, line);
    let failed = |_: &Path| -> Result<ConfigProvenance, String> { Err("fake: no answer".into()) };
    let o = overview(&w, Some(&beta), &failed, r);
    assert_eq!(read_only(&o, "user"), &Value::Null);
    user_lands(&w, "fake-after-error");
}

#[test]
fn a_ruling_clears_with_the_next_overview() {
    let w = World::new();
    let (settings, _claude) = user_files(&w);
    let grant = w.grant_config(&settings);
    let ruled = |_: &Path| Ok(user_at(&other(&w)));
    let cleared = |_: &Path| Ok(user_at(&own(&w)));
    let folder = Some(w.project.as_path());
    let r = Some(&w.state.rulings);
    let line = TEXT_OTHER_CONFIG_DIR;
    let refused_everywhere = |w: &World| {
        user_refused(w, line);
        let hook = user_hook_id(w);
        assert_refused_with(&hook_off(w, &hook), line);
        let text = pretty(&user_settings("fake-editor"));
        assert_eq!(w.routed_save(&grant, &settings, &text), err(line));
    };

    let o = overview(&w, folder, &ruled, r);
    assert_eq!(read_only(&o, "user"), line);
    refused_everywhere(&w);
    let o = overview(&w, folder, &cleared, r);
    assert_eq!(read_only(&o, "user"), &Value::Null);
    user_lands(&w, "fake-cleared");

    overview(&w, folder, &ruled, r);
    refused_everywhere(&w);
    record(&w.state.rulings, folder, &[]);
    user_lands(&w, "fake-emptied");

    let o = overview(&w, folder, &ruled, None);
    assert_eq!(
        read_only(&o, "user"),
        line,
        "the view still shows it read-only"
    );
    user_lands(&w, "fake-unrecorded");
    let text = pretty(&user_settings("fake-editor"));
    let saved = w.routed_save(&grant, &settings, &text).unwrap();
    assert_eq!(saved["kind"], "saved", "{saved}");
}

#[test]
fn ensure_asks_once_before_any_overview() {
    let w = World::new();
    put(&own(&w), "{}\n");
    let scratch = scratch(&w);
    let asked = RefCell::new(Vec::<PathBuf>::new());
    let prov = recorded(&asked, other(&w));
    for _ in 0..2 {
        ensure_with(&w.state.rulings, &w.roots(), &scratch, &prov);
        let preview = w.preview_raw("user", set_model("fake-ensured"));
        assert_refused_preview(&preview, TEXT_OTHER_CONFIG_DIR);
    }
    assert_eq!(*asked.borrow(), vec![scratch.clone()]);
    assert_eq!(read(&own(&w)), "{}\n");

    let w = World::new();
    put(&own(&w), "{}\n");
    let scratch = self::scratch(&w);
    let asked = RefCell::new(Vec::<PathBuf>::new());
    let prov = recorded(&asked, own(&w));
    for model in ["fake-first", "fake-second"] {
        ensure_with(&w.state.rulings, &w.roots(), &scratch, &prov);
        user_lands(&w, model);
    }
    assert_eq!(asked.borrow().len(), 1, "{:?}", asked.borrow());
}

#[test]
fn failed_provenance_leaves_the_level_writable() {
    let w = World::new();
    let (settings, _claude) = user_files(&w);
    let scratch = scratch(&w);
    let calls = Cell::new(0);
    let failing = |_: &Path| -> Result<ConfigProvenance, String> {
        calls.set(calls.get() + 1);
        Err("fake: no answer".into())
    };
    ensure_with(&w.state.rulings, &w.roots(), &scratch, &failing);
    assert_eq!(calls.get(), 1);
    user_lands(&w, "fake-after-error");
    assert!(w.preview_raw("user", set_model("fake-next")).unwrap()["previewId"].is_string());

    ensure_with(&w.state.rulings, &w.roots(), &scratch, &failing);
    assert_eq!(calls.get(), 2, "nothing was recorded, so it asks again");
    let grant = w.grant_config(&settings);
    assert_eq!(opened(&w, &grant)["readOnly"], Value::Null);
    let text = pretty(&user_settings("fake-editor"));
    let saved = w.routed_save(&grant, &settings, &text).unwrap();
    assert_eq!(saved["kind"], "saved", "{saved}");
}

#[test]
fn ruled_files_open_read_only_in_the_editor() {
    let w = World::new();
    let (settings, claude) = user_files(&w);
    let project = w.settings_of("project");
    put(&project, "{}\n");
    rule_user(&w);
    let edits = [
        (&settings, pretty(&user_settings("fake-editor"))),
        (&claude, "# Fake edit\n".to_string()),
    ];
    for (path, text) in edits {
        let id = w.grant_config(path);
        let before = read(path);
        let text_open = opened(&w, &id);
        assert_eq!(
            text_open["readOnly"],
            TEXT_OTHER_CONFIG_DIR,
            "{}",
            path.display()
        );
        assert_eq!(w.routed_save(&id, path, &text), err(TEXT_OTHER_CONFIG_DIR));
        assert_eq!(read(path), before);
    }
    let id = w.grant_config(&project);
    assert_eq!(opened(&w, &id)["readOnly"], Value::Null);
    assert!(w.consent.asked_nothing());
}
