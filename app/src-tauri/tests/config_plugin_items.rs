mod config_common;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use config_common::*;
use peroun_cli::{PluginList, parse_plugin_list};
use peroun_config::Level;
use peroun_config::limits::MAX_PLUGINS;
use peroun_lib::ResolvedPaths;
use peroun_lib::config::files::{
    backups_with, delete_with, forget_backups_with, open_with, restore_with,
};
use peroun_lib::config::hooks::{hook_edit_with, hook_remove_with, hook_set_on_with};
use peroun_lib::config::overview::{OverviewDeps, overview_with};
use peroun_lib::config::plugin_items::{plugin_items_with, read_only_line, roots_of};
use peroun_lib::config::run::hook_run_with;
use peroun_lib::config::types::{
    ConfigProvenance, HookInput, TEXT_HOOK_CHANGED, TEXT_PLUGIN_READ_ONLY,
};
use peroun_lib::editor::save::editor_open_routed;
use peroun_lib::viewer::access::Origin;
use serde_json::{Value, json};

const GONE: &str = "The file was moved or deleted";
const MARKET: &str = "demo-market";

struct Rig {
    w: World,
    scratch: PathBuf,
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/config/plugins")
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

fn row(
    id: &str,
    scope: &str,
    enabled: bool,
    install: Option<&Path>,
    project: Option<&Path>,
) -> Value {
    let mut r = json!({ "id": id, "version": "0.0.1", "scope": scope, "enabled": enabled });
    if let Some(p) = install {
        r["installPath"] = json!(s(p));
    }
    if let Some(p) = project {
        r["projectPath"] = json!(s(p));
    }
    r
}

fn plugin_name(id: &str) -> &str {
    id.split('@').next().unwrap()
}

fn read_only(id: &str) -> String {
    TEXT_PLUGIN_READ_ONLY.replace("{id}", id)
}

fn is_plg(id: &str) -> bool {
    id.strip_prefix("plg-")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

fn hook_prefix(id: &str) -> &str {
    let (prefix, key) = id.split_once('/').unwrap_or_else(|| panic!("no key: {id}"));
    assert!(!key.is_empty(), "{id}");
    prefix
}

fn arr(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}

fn str_of(v: &Value) -> String {
    v.as_str()
        .unwrap_or_else(|| panic!("not a string: {v}"))
        .to_string()
}

impl Rig {
    fn new() -> Rig {
        let w = World::new();
        let scratch = w.base.join("scratch");
        fs::create_dir_all(&scratch).unwrap();
        fs::create_dir_all(w.config.join("plugins")).unwrap();
        Rig { w, scratch }
    }

    fn plugins(&self) -> PathBuf {
        self.w.config.join("plugins")
    }

    fn install_dir(&self, name: &str) -> PathBuf {
        self.plugins()
            .join("cache")
            .join(MARKET)
            .join(name)
            .join("0.0.1")
    }

    // A synthetic plugin folder under `<config>/plugins/` holding `files`.
    fn place(&self, name: &str, files: &[(&str, &str)]) -> PathBuf {
        let dir = self.install_dir(name);
        fs::create_dir_all(&dir).unwrap();
        for (rel, text) in files {
            put(&dir.join(rel), text);
        }
        dir
    }

    // E3's listing with its paths moved into this rig, and its plugin folders copied there.
    fn fixture_rows(&self, listing: &str) -> Vec<Value> {
        let text = fs::read_to_string(fixtures().join(listing)).unwrap();
        let mut rows: Vec<Value> = serde_json::from_str(&text).unwrap();
        const CONFIG: &str = "/home/someone/.claude/plugins/";
        for r in &mut rows {
            if let Some(path) = r["installPath"].as_str().map(str::to_string) {
                let rest = path.strip_prefix(CONFIG).unwrap();
                let dir = self.plugins().join(rest);
                let name = plugin_name(r["id"].as_str().unwrap()).to_string();
                if !dir.exists() {
                    copy_dir(&fixtures().join(&name), &dir);
                }
                r["installPath"] = json!(s(&dir));
            }
            if r["projectPath"].is_string() {
                r["projectPath"] = json!(s(&self.w.project));
            }
        }
        rows
    }

    fn items_by(
        &self,
        list: &dyn Fn(&Path) -> Result<PluginList, String>,
        folder: Option<&Path>,
    ) -> Result<Value, String> {
        let prov =
            |_: &Path| -> Result<ConfigProvenance, String> { Err("fake: never asked".to_string()) };
        let deps = OverviewDeps {
            env: &self.w.env,
            known: &self.w.known,
            ids: &self.w.state.ids,
            off: &self.w.state.off,
            live: &[],
            profiles: &[],
            scratch: &self.scratch,
            provenance: &prov,
            rulings: None,
        };
        let folder = folder.map(s);
        plugin_items_with(&deps, &self.w.state.plugin_files, list, folder.as_deref())
            .map(|p| serde_json::to_value(p).unwrap())
    }

    // The items for `folder` from `rows`, with the folders the listing was asked for.
    fn items_with_cwds(&self, rows: &[Value], folder: Option<&Path>) -> (Value, Vec<PathBuf>) {
        let bytes = serde_json::to_vec(rows).unwrap();
        let cwds = RefCell::new(Vec::new());
        let list = |cwd: &Path| {
            cwds.borrow_mut().push(cwd.to_path_buf());
            parse_plugin_list(&bytes).map_err(|_| "fake: listing did not parse".to_string())
        };
        let out = self
            .items_by(&list, folder)
            .unwrap_or_else(|e| panic!("plugin items refused: {e}"));
        (out, cwds.into_inner())
    }

    fn items(&self, rows: &[Value], folder: Option<&Path>) -> Value {
        self.items_with_cwds(rows, folder).0
    }

    fn overview(&self, folder: Option<&Path>) -> Value {
        let prov =
            |_: &Path| -> Result<ConfigProvenance, String> { Err("fake: never asked".to_string()) };
        let deps = OverviewDeps {
            env: &self.w.env,
            known: &self.w.known,
            ids: &self.w.state.ids,
            off: &self.w.state.off,
            live: &[],
            profiles: &[],
            scratch: &self.scratch,
            provenance: &prov,
            rulings: None,
        };
        let folder = folder.map(s);
        serde_json::to_value(overview_with(&deps, folder.as_deref()).unwrap()).unwrap()
    }

    // Every file under `<config>/plugins/` and the backups folder, with its bytes.
    fn snapshot(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut out = BTreeMap::new();
        for top in [self.plugins(), self.w.base.join("data")] {
            walk(&top, &mut out);
        }
        out
    }
}

fn walk(dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries {
        let path = entry.unwrap().path();
        let meta = fs::symlink_metadata(&path).unwrap();
        if meta.is_dir() {
            walk(&path, out);
        } else if meta.is_file() {
            out.insert(path.clone(), fs::read(&path).unwrap());
        } else {
            out.insert(path, Vec::new());
        }
    }
}

const AGENT: &str = "---\nname: x\ndescription: Fake agent\n---\nBody.\n";
const COMMAND: &str = "---\ndescription: Fake command\n---\nSay fake.\n";
const SKILL: &str = "---\nname: x\ndescription: Fake skill\n---\nBody.\n";

fn named_agent(name: &str) -> String {
    format!("---\nname: {name}\ndescription: Fake agent\n---\nBody.\n")
}

fn hooks_json(command: &str) -> String {
    let v = json!({ "hooks": { "PreToolUse": [
        { "matcher": "Bash", "hooks": [{ "type": "command", "command": command }] }
    ] } });
    serde_json::to_string_pretty(&v).unwrap()
}

fn demo_id() -> String {
    format!("demo-tools@{MARKET}")
}

// A user-scope plugin `demo-tools` with an agent, a command and a skill `x`, and one hook.
fn demo(r: &Rig, hook: &str) -> (PathBuf, Vec<Value>) {
    let hooks = hooks_json(hook);
    let dir = r.place(
        "demo-tools",
        &[
            (".claude-plugin/plugin.json", "{ \"name\": \"demo-tools\" }"),
            ("agents/x.md", AGENT),
            ("commands/x.md", COMMAND),
            ("commands/nested/x.md", COMMAND),
            ("skills/x/SKILL.md", SKILL),
            ("hooks/hooks.json", &hooks),
        ],
    );
    let rows = vec![row(&demo_id(), "user", true, Some(&dir), None)];
    (dir, rows)
}

fn plugin_ids(v: &Value, member: &str) -> BTreeSet<String> {
    arr(&v[member])
        .iter()
        .map(|i| str_of(&i["plugin"]))
        .collect()
}

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|n| (*n).to_string()).collect()
}

fn want(rows: &[(&str, Level)]) -> Vec<(String, Level)> {
    rows.iter().map(|(id, l)| ((*id).to_string(), *l)).collect()
}

#[test]
fn loaded_plugins_by_scope_enabled_and_folder() {
    let mut r = Rig::new();
    let mut rows = r.fixture_rows("listing-folder.json");
    let managed = r.install_dir("p-man");
    copy_dir(&fixtures().join("p-user"), &managed);
    rows.push(row(
        "p-man@sample-market",
        "managed",
        true,
        Some(&managed),
        None,
    ));
    let other = r.w.home.join("work").join("beta");
    fs::create_dir_all(&other).unwrap();
    r.w.known.push(other.clone());

    let bytes = serde_json::to_vec(&rows).unwrap();
    let list = parse_plugin_list(&bytes).unwrap();
    let config = r.w.config.clone();
    let roots = |folder: Option<&Path>| {
        let (roots, outside) = roots_of(&list, folder, &config);
        assert_eq!(outside, 0);
        for root in &roots {
            assert_eq!(root.folder, fs::canonicalize(&root.folder).unwrap());
            assert!(
                root.folder.starts_with(r.plugins()),
                "{}",
                root.folder.display()
            );
        }
        roots
            .iter()
            .map(|root| (root.id.clone(), root.level))
            .collect::<Vec<_>>()
    };
    let shared = [
        ("p-user@sample-market", Level::User),
        ("p-man@sample-market", Level::Managed),
    ];
    assert_eq!(
        roots(Some(&r.w.project)),
        want(&[
            ("p-local@sample-market", Level::Local),
            ("p-proj@sample-market", Level::Project),
            shared[0],
            shared[1],
        ])
    );
    assert_eq!(roots(Some(&other)), want(&shared));
    assert_eq!(roots(None), want(&shared));

    let (here, cwds) = r.items_with_cwds(&rows, Some(&r.w.project));
    assert_eq!(cwds, [r.w.project.clone()]);
    let loaded = set(&[
        "p-local@sample-market",
        "p-proj@sample-market",
        "p-user@sample-market",
        "p-man@sample-market",
    ]);
    assert_eq!(plugin_ids(&here, "items"), loaded);
    assert_eq!(plugin_ids(&here, "hooks"), loaded);
    for item in arr(&here["items"]) {
        let level = match plugin_name(&str_of(&item["plugin"])) {
            "p-local" => "local",
            "p-proj" => "project",
            "p-user" => "user",
            _ => "managed",
        };
        assert_eq!(item["level"], level, "{item}");
    }

    let text = fs::read_to_string(fixtures().join("loaded.json")).unwrap();
    let e3: Value = serde_json::from_str(&text).unwrap();
    let mut offered = BTreeSet::new();
    for kind in ["agents", "commands", "skills"] {
        offered.extend(arr(&e3["offered"][kind]).iter().map(str_of));
    }
    let listed: BTreeSet<String> = arr(&here["items"])
        .iter()
        .filter(|i| i["plugin"] != "p-man@sample-market")
        .map(|i| str_of(&i["name"]))
        .collect();
    assert_eq!(listed, offered);
    let ran: Vec<String> = arr(&here["hooks"])
        .iter()
        .map(|h| str_of(&h["command"]))
        .collect();
    for word in ["sample-user", "sample-default-file", "sample-local"] {
        assert!(ran.iter().any(|c| c.contains(word)), "{word}: {ran:?}");
    }
    for word in ["sample-off", "sample-wrapped"] {
        assert!(ran.iter().all(|c| !c.contains(word)), "{word}: {ran:?}");
    }

    let elsewhere = r.items(&rows, Some(&other));
    let shared_ids = set(&["p-user@sample-market", "p-man@sample-market"]);
    assert_eq!(plugin_ids(&elsewhere, "items"), shared_ids);

    let mut everywhere_rows = r.fixture_rows("listing-everywhere.json");
    everywhere_rows.push(row(
        "p-man@sample-market",
        "managed",
        true,
        Some(&managed),
        None,
    ));
    let (everywhere, cwds) = r.items_with_cwds(&everywhere_rows, None);
    assert_eq!(plugin_ids(&everywhere, "items"), shared_ids);
    assert_eq!(cwds.len(), 1);
    assert!(cwds[0].starts_with(&r.scratch), "{}", cwds[0].display());
}

#[test]
fn install_paths_outside_plugins_are_counted() {
    let r = Rig::new();
    let inside = r.place("p-in", &[("commands/in.md", COMMAND)]);
    let far = r.w.base.join("elsewhere").join("p-far");
    put(&far.join("commands/far.md"), COMMAND);
    let beside = r.w.config.join("not-plugins").join("p-beside");
    put(&beside.join("commands/beside.md"), COMMAND);
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut rows = vec![
        row("p-in@demo-market", "user", true, Some(&inside), None),
        row("p-far@demo-market", "user", true, Some(&far), None),
        row("p-beside@demo-market", "user", true, Some(&beside), None),
    ];
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut outside = 2;
    #[cfg(unix)]
    {
        let target = r.w.base.join("elsewhere").join("p-link-target");
        put(&target.join("commands/linked.md"), COMMAND);
        let link = r.install_dir("p-link");
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&target, &link).unwrap();
        rows.push(row("p-link@demo-market", "user", true, Some(&link), None));
        outside += 1;
    }

    let list = parse_plugin_list(&serde_json::to_vec(&rows).unwrap()).unwrap();
    let (roots, counted) = roots_of(&list, Some(&r.w.project), &r.w.config);
    assert_eq!(counted, outside);
    let ids: Vec<&str> = roots.iter().map(|root| root.id.as_str()).collect();
    assert_eq!(ids, ["p-in@demo-market"]);

    let got = r.items(&rows, Some(&r.w.project));
    assert_eq!(plugin_ids(&got, "items"), set(&["p-in@demo-market"]));
    let status = str_of(&got["status"]);
    let line = format!("{outside} plugin folders outside the agent's folders were not read");
    assert!(status.contains(&line), "{status}");
    for word in ["far", "beside", "linked"] {
        assert!(
            arr(&got["items"])
                .iter()
                .all(|i| !str_of(&i["name"]).ends_with(word)),
            "{got}"
        );
    }

    let one = vec![rows[0].clone(), rows[1].clone()];
    let got = r.items(&one, Some(&r.w.project));
    let status = str_of(&got["status"]);
    assert!(
        status.contains("1 plugin folder outside the agent's folders was not read"),
        "{status}"
    );
}

#[test]
fn plugin_rows_are_read_only_with_their_id() {
    let r = Rig::new();
    put(&r.w.config.join("agents/dup.md"), &named_agent("dup"));
    put(
        &r.w.project.join(".claude/agents/dup.md"),
        &named_agent("dup"),
    );
    let shadows = |o: &Value| -> Vec<(String, String, Value)> {
        let mut v = Vec::new();
        for l in arr(&o["levels"]) {
            for i in arr(&l["items"]) {
                if i["kind"] == "agent" {
                    v.push((
                        str_of(&i["level"]),
                        str_of(&i["name"]),
                        i["shadowedBy"].clone(),
                    ));
                }
            }
        }
        v.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
        v
    };
    let before = shadows(&r.overview(Some(&r.w.project)));
    assert!(
        before
            .iter()
            .any(|(l, n, by)| l == "user" && n == "dup" && by == "project"),
        "{before:?}"
    );

    let dir = r.place(
        "demo-tools",
        &[
            ("agents/dup.md", &named_agent("dup")),
            ("commands/x.md", COMMAND),
        ],
    );
    let rows = vec![row(&demo_id(), "user", true, Some(&dir), None)];
    let got = r.items(&rows, Some(&r.w.project));
    let items = arr(&got["items"]);
    assert_eq!(items.len(), 2, "{got}");
    let mut ids = BTreeSet::new();
    for item in &items {
        assert_eq!(item["plugin"], demo_id(), "{item}");
        assert_eq!(item["readOnly"], read_only(&demo_id()), "{item}");
        assert_eq!(item["shadowedBy"], Value::Null, "{item}");
        assert_eq!(item["level"], "user", "{item}");
        let id = str_of(&item["id"]);
        assert!(is_plg(&id), "{item}");
        assert!(r.w.state.ids.entry(&id).is_none(), "{id}");
        ids.insert(id);
    }
    assert_eq!(ids.len(), items.len());
    let again = r.items(&rows, Some(&r.w.project));
    let ids_again: BTreeSet<String> = arr(&again["items"])
        .iter()
        .map(|i| str_of(&i["id"]))
        .collect();
    assert_eq!(ids_again, ids);

    let after = shadows(&r.overview(Some(&r.w.project)));
    assert_eq!(after, before);
}

#[test]
fn plugin_hooks_are_masked_and_not_runnable() {
    let r = Rig::new();
    let secret = format!("fake-call --token {FAKE_JWT}");
    let (_dir, rows) = demo(&r, &secret);
    let got = r.items(&rows, Some(&r.w.project));
    let hooks = arr(&got["hooks"]);
    assert_eq!(hooks.len(), 1, "{got}");
    let hook = &hooks[0];
    assert_eq!(hook["plugin"], demo_id(), "{hook}");
    assert_eq!(hook["editable"], false, "{hook}");
    assert_eq!(hook["runnable"], false, "{hook}");
    let shown = serde_json::to_string(hook).unwrap();
    assert!(!shown.contains(FAKE_JWT), "{shown}");
    let command = str_of(&hook["command"]);
    assert!(command.contains(MASK), "{command}");
    assert!(command.starts_with("fake-call"), "{command}");
    let id = str_of(&hook["id"]);
    let prefix = hook_prefix(&id);
    assert!(is_plg(prefix), "{id}");
    let item_ids: BTreeSet<String> = arr(&got["items"])
        .iter()
        .map(|i| str_of(&i["id"]))
        .collect();
    assert!(!item_ids.contains(&id), "{id}");
    assert!(r.w.state.ids.entry(prefix).is_none(), "{prefix}");
}

#[test]
fn plugins_are_capped() {
    let r = Rig::new();
    let cap = count(MAX_PLUGINS);
    let mut rows = Vec::new();
    for i in 0..=cap {
        let name = format!("p-{i:03}");
        let dir = r.place(&name, &[("commands/c.md", COMMAND)]);
        rows.push(row(
            &format!("{name}@{MARKET}"),
            "user",
            true,
            Some(&dir),
            None,
        ));
    }
    let got = r.items(&rows, Some(&r.w.project));
    let items = arr(&got["items"]);
    assert_eq!(items.len(), cap);
    let read: Vec<String> = items.iter().map(|i| str_of(&i["plugin"])).collect();
    let first: Vec<String> = (0..cap).map(|i| format!("p-{i:03}@{MARKET}")).collect();
    assert_eq!(read, first);
    let status = str_of(&got["status"]);
    assert!(status.contains("and 1 more plugins"), "{status}");

    rows.pop();
    let got = r.items(&rows, Some(&r.w.project));
    assert_eq!(arr(&got["items"]).len(), cap);
    if let Some(status) = got["status"].as_str() {
        assert!(!status.contains("more plugins"), "{status}");
    }
}

#[test]
fn failed_listing_is_a_status_line() {
    let r = Rig::new();
    let (_dir, _rows) = demo(&r, "echo fake-plain");
    let failing = |_: &Path| -> Result<PluginList, String> {
        Err(format!("fake failure --token {FAKE_JWT}"))
    };
    let got = r
        .items_by(&failing, Some(&r.w.project))
        .unwrap_or_else(|e| panic!("refused: {e}"));
    assert!(arr(&got["items"]).is_empty(), "{got}");
    assert!(arr(&got["hooks"]).is_empty(), "{got}");
    let status = str_of(&got["status"]);
    assert!(
        status.starts_with("Plugin items could not be read: "),
        "{status}"
    );
    assert!(!status.contains(FAKE_JWT), "{status}");
    assert!(status.contains("fake failure"), "{status}");
}

fn item_of(got: &Value, name: &str, kind: &str) -> Value {
    arr(&got["items"])
        .into_iter()
        .find(|i| i["name"] == name && i["kind"] == kind)
        .unwrap_or_else(|| panic!("no {kind} {name}: {got}"))
}

#[test]
fn plugin_items_open_read_only() {
    let r = Rig::new();
    let (dir, rows) = demo(&r, "echo fake-plain");
    let got = r.items(&rows, Some(&r.w.project));
    let item = item_of(&got, "demo-tools:x", "command");
    let file = fs::canonicalize(dir.join("commands/x.md")).unwrap();
    let before = r.snapshot();

    let opened =
        r.w.run(|deps| open_with(deps, &str_of(&item["id"])))
            .unwrap_or_else(|e| panic!("open refused: {e}"));
    assert_eq!(PathBuf::from(&opened), file);
    let (vid, _granted) =
        r.w.viewer
            .admit(&opened, &ResolvedPaths::new(8), &[])
            .unwrap_or_else(|e| panic!("admit refused: {e}"));
    r.w.viewer.record_kind(&vid, view_kind(&file));
    assert_eq!(r.w.viewer.origin(&vid), Some(Origin::Config));

    assert_eq!(
        read_only_line(&r.w.state.plugin_files, &file),
        Some(read_only(&demo_id()))
    );
    assert_eq!(
        read_only_line(&r.w.state.plugin_files, &r.w.config.join("settings.json")),
        None
    );
    let refused = |p: &Path| read_only_line(&r.w.state.plugin_files, p);
    let text = editor_open_routed(&r.w.viewer, &vid, &r.w.known, &r.w.roots(), &refused)
        .map(|t| serde_json::to_value(t).unwrap())
        .unwrap_or_else(|e| panic!("editor open refused: {e}"));
    assert_eq!(text["writable"], false, "{text}");
    assert_eq!(text["readOnly"], read_only(&demo_id()), "{text}");

    let saved =
        r.w.routed_save(&vid, &file, "---\ndescription: Changed\n---\n");
    assert_refused(&saved);
    assert_eq!(r.snapshot(), before);
    assert!(r.w.consent.asked_nothing());

    assert_eq!(
        r.w.run(|deps| open_with(deps, "plg-999999")),
        Err(GONE.to_string())
    );
}

#[test]
fn plugin_hook_ids_do_not_run() {
    let r = Rig::new();
    let (_dir, rows) = demo(&r, "echo fake-plain");
    let got = r.items(&rows, Some(&r.w.project));
    let hooks = arr(&got["hooks"]);
    assert_eq!(hooks.len(), 1, "{got}");
    let id = str_of(&hooks[0]["id"]);
    let temp = r.w.base.join("run-temp");
    fs::create_dir_all(&temp).unwrap();
    let sample = r#"{"hook_event_name":"PreToolUse","cwd":"<scratch>"}"#;
    let ran = r.w.run(|deps| hook_run_with(deps, &temp, &id, sample));
    match ran {
        Err(line) => {
            #[cfg(unix)]
            assert_eq!(line, TEXT_HOOK_CHANGED);
            let _ = line;
        }
        Ok(run) => panic!("ran: {}", serde_json::to_value(run).unwrap()),
    }
    assert!(r.w.consent.asked_nothing());
}

fn as_value<T: serde::Serialize>(r: Result<T, String>) -> Result<Value, String> {
    r.map(|v| serde_json::to_value(v).unwrap())
}

#[test]
fn plugin_item_ids_are_never_written() {
    let r = Rig::new();
    put(&r.w.settings_of("user"), "{}\n");
    let (_dir, rows) = demo(&r, "echo fake-plain");
    let got = r.items(&rows, Some(&r.w.project));
    let hook_ids: Vec<String> = arr(&got["hooks"])
        .iter()
        .map(|h| str_of(&h["id"]))
        .collect();
    assert!(!hook_ids.is_empty(), "{got}");
    let mut ids: BTreeSet<String> = arr(&got["items"])
        .iter()
        .map(|i| str_of(&i["id"]))
        .collect();
    assert!(!ids.is_empty(), "{got}");
    for h in &hook_ids {
        ids.insert(hook_prefix(h).to_string());
    }
    let before = r.snapshot();
    let user_before = read(&r.w.settings_of("user"));

    for id in &ids {
        assert!(is_plg(id), "{id}");
        assert!(r.w.state.ids.entry(id).is_none(), "{id}");
        assert_refused_with(&r.w.run(|d| as_value(delete_with(d, id))), GONE);
        assert_eq!(
            r.w.run(|d| backups_with(d, id)).err(),
            Some(GONE.to_string()),
            "{id}"
        );
        assert_refused_with(
            &r.w.run(|d| as_value(restore_with(d, id, "fake-backup-1"))),
            GONE,
        );
        assert_eq!(
            r.w.run(|d| forget_backups_with(d, id)),
            Err(GONE.to_string()),
            "{id}"
        );
    }

    let target = serde_json::from_value(r.w.target("user")).unwrap();
    let edit: HookInput = serde_json::from_value(json!({
        "event": "PreToolUse", "matcher": "Bash", "command": "echo fake-edited", "timeout": null
    }))
    .unwrap();
    for id in &hook_ids {
        assert_refused_with(
            &r.w.run(|d| as_value(hook_remove_with(d, id))),
            TEXT_HOOK_CHANGED,
        );
        for on in [true, false] {
            assert_refused_with(
                &r.w.run(|d| as_value(hook_set_on_with(d, id, on))),
                TEXT_HOOK_CHANGED,
            );
        }
        assert_refused_with(
            &r.w.run(|d| as_value(hook_edit_with(d, &target, &edit, Some(id)))),
            TEXT_HOOK_CHANGED,
        );
    }

    assert_eq!(r.snapshot(), before);
    assert_eq!(read(&r.w.settings_of("user")), user_before);
    assert!(r.w.consent.asked_nothing());
}

#[test]
fn plugin_and_level_items_keep_the_agents_order() {
    let r = Rig::new();
    put(&r.w.config.join("commands/x.md"), COMMAND);
    let dir = r.place("demo-tools", &[("commands/x.md", COMMAND)]);
    let rows = vec![row(&demo_id(), "user", true, Some(&dir), None)];

    let got = r.items(&rows, Some(&r.w.project));
    let theirs = item_of(&got, "demo-tools:x", "command");
    assert_eq!(theirs["shadowedBy"], Value::Null, "{theirs}");
    assert_eq!(arr(&got["items"]).len(), 1, "{got}");

    let o = r.overview(Some(&r.w.project));
    let levels = arr(&o["levels"]);
    let ours: Vec<Value> = levels
        .iter()
        .flat_map(|l| arr(&l["items"]))
        .filter(|i| i["kind"] == "command")
        .collect();
    assert_eq!(ours.len(), 1, "{ours:?}");
    assert_eq!(ours[0]["name"], "x");
    assert_eq!(ours[0]["level"], "user");
    assert_eq!(ours[0]["shadowedBy"], Value::Null, "{}", ours[0]);
    assert!(
        levels
            .iter()
            .flat_map(|l| arr(&l["items"]))
            .all(|i| i["plugin"].is_null()),
        "{o}"
    );
    assert_ne!(ours[0]["id"], theirs["id"]);
}

#[test]
fn command_names_carry_the_plugin() {
    let r = Rig::new();
    let (_dir, rows) = demo(&r, "echo fake-plain");
    let got = r.items(&rows, Some(&r.w.project));
    let mut names: Vec<(String, String)> = arr(&got["items"])
        .iter()
        .map(|i| (str_of(&i["kind"]), str_of(&i["name"])))
        .collect();
    names.sort();
    let pair = |k: &str, n: &str| (k.to_string(), n.to_string());
    assert_eq!(
        names,
        [
            pair("agent", "demo-tools:x"),
            pair("command", "demo-tools:nested:x"),
            pair("command", "demo-tools:x"),
            pair("skill", "demo-tools:x"),
        ]
    );
}
