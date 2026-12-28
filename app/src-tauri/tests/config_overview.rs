use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use peroun_config::{ItemKind, Level};
use peroun_lib::LiveSession;
use peroun_lib::config::overview::{OverviewDeps, overview_with, stamps_with};
use peroun_lib::config::types::{
    ConfigProvenance, ConfigState, TEXT_FALLBACK, TEXT_NOT_KNOWN, TEXT_OTHER_CONFIG_DIR,
    TEXT_SAME_FILE,
};
use peroun_paths::{Env, Os};
use serde_json::{Value, json};

type Prov<'a> = &'a dyn Fn(&Path) -> Result<ConfigProvenance, String>;

struct World {
    _dir: tempfile::TempDir,
    root: PathBuf,
    home: PathBuf,
    project: PathBuf,
    scratch: PathBuf,
    known: Vec<PathBuf>,
    state: ConfigState,
}

fn host_os() -> Os {
    if cfg!(target_os = "macos") {
        Os::Macos
    } else if cfg!(windows) {
        Os::Windows
    } else {
        Os::Linux
    }
}

impl World {
    fn new() -> World {
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let home = root.join("home");
        let project = root.join("work").join("fake-project");
        let scratch = root.join("scratch");
        for d in [&home, &project, &scratch] {
            fs::create_dir_all(d).unwrap();
        }
        let state = ConfigState::new(root.join("backups"), root.join("agent-config.json"));
        World {
            _dir: dir,
            known: vec![project.clone()],
            root,
            home,
            project,
            scratch,
            state,
        }
    }

    fn env_with(&self, vars: &[(&str, &Path)]) -> Env {
        Env {
            os: host_os(),
            home: self.home.clone(),
            vars: vars
                .iter()
                .map(|(k, v)| ((*k).to_string(), v.to_string_lossy().into_owned()))
                .collect::<HashMap<_, _>>(),
            path: Vec::new(),
        }
    }

    fn env(&self) -> Env {
        self.env_with(&[])
    }

    fn config(&self) -> PathBuf {
        self.home.join(".claude")
    }

    fn dot(&self) -> PathBuf {
        self.project.join(".claude")
    }
}

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn answer(tiers: Value, effective: Value) -> ConfigProvenance {
    let mut all = json!({
        "model": null, "envModel": null, "defaultMode": null, "outputStyle": null,
        "disableAllHooks": false, "managedHooksOnly": false, "managedRulesOnly": false
    });
    for (k, v) in effective.as_object().unwrap() {
        all[k] = v.clone();
    }
    serde_json::from_value(json!({ "tiers": tiers, "effective": all, "error": null })).unwrap()
}

fn tier(source: &str, path: Option<&Path>, keys: &[&str]) -> Value {
    json!({
        "source": source,
        "path": path.map(|p| p.to_string_lossy().into_owned()),
        "keys": keys,
    })
}

fn overview_live(
    w: &World,
    env: &Env,
    folder: Option<&Path>,
    live: &[LiveSession],
    profiles: &[(String, String)],
    provenance: Prov<'_>,
) -> Result<Value, String> {
    let deps = OverviewDeps {
        env,
        known: &w.known,
        ids: &w.state.ids,
        off: &w.state.off,
        live,
        profiles,
        scratch: &w.scratch,
        provenance,
        rulings: None,
    };
    let folder = folder.map(|f| f.to_string_lossy().into_owned());
    overview_with(&deps, folder.as_deref()).map(|o| serde_json::to_value(&o).unwrap())
}

fn overview(w: &World, env: &Env, folder: Option<&Path>, provenance: Prov<'_>) -> Value {
    overview_live(w, env, folder, &[], &[], provenance).unwrap()
}

fn list(v: &Value) -> &Vec<Value> {
    v.as_array().unwrap()
}

fn level<'a>(o: &'a Value, name: &str) -> Option<&'a Value> {
    list(&o["levels"]).iter().find(|l| l["level"] == name)
}

fn level_names(o: &Value) -> Vec<String> {
    list(&o["levels"])
        .iter()
        .map(|l| l["level"].as_str().unwrap().to_string())
        .collect()
}

fn view<'a>(o: &'a Value, name: &str) -> Option<&'a Value> {
    list(&o["settings"]).iter().find(|v| v["level"] == name)
}

fn row<'a>(rows: &'a Value, path: &str) -> Option<&'a Value> {
    list(rows).iter().find(|r| r["path"] == path)
}

fn items<'a>(o: &'a Value, lvl: &str, kind: &str) -> Vec<&'a Value> {
    level(o, lvl)
        .map(|l| {
            list(&l["items"])
                .iter()
                .filter(|i| i["kind"] == kind)
                .collect()
        })
        .unwrap_or_default()
}

fn keys(v: &Value) -> BTreeSet<String> {
    v.as_object().unwrap().keys().cloned().collect()
}

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|s| (*s).to_string()).collect()
}

const AGENT: &str = "---\ndescription: Fake agent\n---\nFake body.\n";

fn is_id(v: &Value) -> bool {
    v.as_str().is_some_and(|s| {
        s.strip_prefix("cfg-")
            .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
    })
}

fn is_hash(v: &Value) -> bool {
    v.as_str()
        .is_some_and(|s| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()))
}

#[test]
fn overview_shapes() {
    let w = World::new();
    let (c, d) = (w.config(), w.dot());
    put(
        &c.join("settings.json"),
        "{ \"model\": \"fake-model-user\" }\n",
    );
    put(&c.join("CLAUDE.md"), "Fake instructions.\n");
    put(&c.join("agents/dup.md"), AGENT);
    put(&d.join("agents/dup.md"), AGENT);
    put(&w.project.join("CLAUDE.md"), "Fake project instructions.\n");
    put(&d.join("settings.local.json"), "{ \"model\": ");
    #[cfg(unix)]
    {
        put(&w.root.join("elsewhere/out.md"), AGENT);
        std::os::unix::fs::symlink(w.root.join("elsewhere/out.md"), d.join("agents/out.md"))
            .unwrap();
    }
    let user_file = c.join("settings.json");
    let prov = |_: &Path| {
        Ok(answer(
            json!([tier("user", Some(&user_file), &["model"])]),
            json!({ "model": "fake-model-user" }),
        ))
    };

    let o = overview(&w, &w.env(), Some(&w.project), &prov);

    assert_eq!(
        keys(&o),
        set(&[
            "folder",
            "levels",
            "settings",
            "effective",
            "hooks",
            "allHooksOff",
            "provenance",
            "status",
            "commandLine"
        ])
    );
    assert!(o["folder"].is_string());
    let order = ["managed", "commandLine", "local", "project", "user"];
    let names = level_names(&o);
    let positions: Vec<usize> = names
        .iter()
        .map(|n| order.iter().position(|x| x == n).unwrap())
        .collect();
    assert!(positions.windows(2).all(|p| p[0] < p[1]), "{names:?}");
    for want in ["local", "project", "user"] {
        assert!(names.iter().any(|n| n == want), "{names:?}");
    }
    let item_keys = set(&[
        "id",
        "level",
        "kind",
        "name",
        "path",
        "description",
        "problem",
        "readOnly",
        "shadowedBy",
        "plugin",
        "parent",
        "importSpec",
    ]);
    let kinds = [
        "settings",
        "instructions",
        "memory",
        "agent",
        "command",
        "skill",
        "outputStyle",
    ];
    for l in list(&o["levels"]) {
        assert_eq!(
            keys(l),
            set(&[
                "level",
                "root",
                "readOnly",
                "items",
                "truncated",
                "unreadable"
            ])
        );
        assert!(l["truncated"].is_u64() && l["unreadable"].is_u64());
        for i in list(&l["items"]) {
            assert_eq!(keys(i), item_keys);
            assert!(is_id(&i["id"]), "{i}");
            assert_eq!(i["level"], l["level"]);
            assert!(kinds.contains(&i["kind"].as_str().unwrap()), "{i}");
        }
    }
    let shadowed = items(&o, "user", "agent");
    assert_eq!(shadowed.len(), 1);
    assert_eq!(shadowed[0]["name"], "dup");
    assert_eq!(shadowed[0]["shadowedBy"], "project");
    assert_eq!(shadowed[0]["description"], "Fake agent");
    assert_eq!(shadowed[0]["readOnly"], Value::Null);
    #[cfg(unix)]
    {
        let out = items(&o, "project", "agent")
            .into_iter()
            .find(|i| i["name"] == "out")
            .unwrap();
        assert_eq!(out["readOnly"], peroun_lib::config::types::TEXT_LINKS_OUT);
    }

    let view_keys = set(&["level", "itemId", "baseHash", "rows", "problem", "secret"]);
    for v in list(&o["settings"]) {
        assert_eq!(keys(v), view_keys);
        for r in list(&v["rows"]) {
            assert_eq!(keys(r), set(&["path", "level", "value", "overridden"]));
            assert_eq!(r["level"], v["level"]);
        }
    }
    let user = view(&o, "user").unwrap();
    let user_item = items(&o, "user", "settings");
    assert_eq!(user_item.len(), 1);
    assert_eq!(user["itemId"], user_item[0]["id"]);
    assert!(is_hash(&user["baseHash"]), "{user}");
    assert_eq!(user["secret"], false);
    assert_eq!(user["problem"], Value::Null);
    let model = row(&user["rows"], "model").unwrap();
    assert_eq!(
        model["value"],
        json!({ "kind": "plain", "value": "fake-model-user" })
    );
    assert_eq!(model["overridden"], false);
    let entry = w.state.ids.entry(user["itemId"].as_str().unwrap()).unwrap();
    assert_eq!((entry.level, entry.kind), (Level::User, ItemKind::Settings));
    assert_eq!(entry.path.file_name().unwrap(), "settings.json");

    let project = view(&o, "project").unwrap();
    assert!(is_id(&project["itemId"]), "{project}");
    assert_eq!(project["baseHash"], Value::Null);
    assert!(list(&project["rows"]).is_empty());
    let absent = w
        .state
        .ids
        .entry(project["itemId"].as_str().unwrap())
        .unwrap();
    assert_eq!(
        (absent.level, absent.kind),
        (Level::Project, ItemKind::Settings)
    );
    assert!(
        absent
            .path
            .ends_with(Path::new(".claude").join("settings.json"))
    );
    let local = view(&o, "local").unwrap();
    assert!(
        local["problem"].as_str().is_some_and(|p| !p.is_empty()),
        "{local}"
    );
    assert!(list(&local["rows"]).is_empty());
    assert!(is_hash(&local["baseHash"]));

    let eff = row(&o["effective"], "model").unwrap();
    assert_eq!(keys(eff), set(&["path", "level", "value", "overridden"]));
    assert_eq!(eff["level"], "user");
    assert_eq!(
        eff["value"],
        json!({ "kind": "plain", "value": "fake-model-user" })
    );
    assert_eq!(o["hooks"], json!([]));
    assert_eq!(o["allHooksOff"], json!([]));
    assert_eq!(o["provenance"], Value::Null);
    assert_eq!(o["commandLine"], Value::Null);
}

const SECRETS: [&str; 5] = [
    "fake-env-value-1",
    "eyJmYWtl.eyJmYWtlYm9keQ.fakesig",
    "eyJmYWtlYm9keQ",
    "FAKEfake0000FAKEfake0000FAKEfake0000",
    "fake-token-zz9",
];

fn secret_fixtures(w: &World) -> (PathBuf, PathBuf) {
    let user = w.config().join("settings.json");
    put(
        &user,
        r#"{
  "env": {
    "FAKE_TOKEN": "fake-env-value-1",
    "FAKE_PLAIN": "eyJmYWtl.eyJmYWtlYm9keQ.fakesig",
    "FAKE_LOG": "fake-log-level"
  },
  "apiKeyHelper": "FAKEfake0000FAKEfake0000FAKEfake0000",
  "statusLine": { "type": "command", "command": "fake-status --token fake-token-zz9" },
  "model": "fake-model-plain"
}
"#,
    );
    let project = w.dot().join("settings.json");
    put(&project, "{ \"outputStyle\": \"fake-style\" }\n");
    (user, project)
}

fn secret_answer(user: &Path, project: &Path) -> ConfigProvenance {
    answer(
        json!([
            tier(
                "user",
                Some(user),
                &[
                    "env.FAKE_TOKEN",
                    "env.FAKE_PLAIN",
                    "env.FAKE_LOG",
                    "apiKeyHelper",
                    "statusLine",
                    "model"
                ]
            ),
            tier("project", Some(project), &["outputStyle"]),
        ]),
        json!({ "model": "fake-model-plain", "outputStyle": "fake-style" }),
    )
}

#[test]
fn overview_masks_settings() {
    let w = World::new();
    let (user, project) = secret_fixtures(&w);
    let prov = |_: &Path| Ok(secret_answer(&user, &project));

    let o = overview(&w, &w.env(), Some(&w.project), &prov);

    let v = view(&o, "user").unwrap();
    assert_eq!(v["secret"], true);
    for path in ["env.FAKE_TOKEN", "env.FAKE_PLAIN", "apiKeyHelper"] {
        assert_eq!(
            row(&v["rows"], path).unwrap()["value"],
            json!({ "kind": "hidden" }),
            "{path}"
        );
    }
    assert_eq!(
        row(&v["rows"], "env.FAKE_LOG").unwrap()["value"],
        json!({ "kind": "plain", "value": "fake-log-level" })
    );
    let p = view(&o, "project").unwrap();
    assert_eq!(p["secret"], false);
    assert_eq!(
        row(&p["rows"], "outputStyle").unwrap()["value"],
        json!({ "kind": "plain", "value": "fake-style" })
    );
    assert_eq!(
        row(&o["effective"], "env.FAKE_TOKEN").unwrap()["value"],
        json!({ "kind": "hidden" })
    );
}

#[test]
fn partly_masked_values_are_marked() {
    let w = World::new();
    let (user, project) = secret_fixtures(&w);
    let prov = |_: &Path| Ok(secret_answer(&user, &project));

    let o = overview(&w, &w.env(), None, &prov);

    let rows = &view(&o, "user").unwrap()["rows"];
    let status = &row(rows, "statusLine.command").unwrap()["value"];
    assert_eq!(status["kind"], "partly", "{status}");
    let text = status["text"].as_str().unwrap();
    assert!(text.starts_with("fake-status --token "), "{text}");
    assert!(
        text.contains("•••") && !text.contains("fake-token-zz9"),
        "{text}"
    );
    assert_eq!(
        row(rows, "env.FAKE_TOKEN").unwrap()["value"],
        json!({ "kind": "hidden" })
    );
    assert_eq!(
        row(rows, "model").unwrap()["value"],
        json!({ "kind": "plain", "value": "fake-model-plain" })
    );
    assert_eq!(
        row(rows, "statusLine.type").unwrap()["value"],
        json!({ "kind": "plain", "value": "command" })
    );
}

#[test]
fn overview_never_answers_a_secret() {
    let w = World::new();
    let (user, project) = secret_fixtures(&w);
    put(
        &w.dot().join("settings.local.json"),
        "{ \"env\": { \"FAKE_PASSWORD\": \"fake-env-value-1\" } }\n",
    );
    let prov = |_: &Path| Ok(secret_answer(&user, &project));

    for folder in [Some(w.project.as_path()), None] {
        let text = serde_json::to_string(&overview(&w, &w.env(), folder, &prov)).unwrap();
        for secret in SECRETS {
            assert!(!text.contains(secret), "{secret} in {text}");
        }
    }
}

#[test]
fn overview_needs_a_known_folder() {
    let w = World::new();
    let unknown = w.root.join("unknown");
    fs::create_dir_all(&unknown).unwrap();
    let calls = Cell::new(0);
    let prov = |_: &Path| {
        calls.set(calls.get() + 1);
        Ok(answer(json!([]), json!({})))
    };
    let env = w.env();
    let deps = OverviewDeps {
        env: &env,
        known: &w.known,
        ids: &w.state.ids,
        off: &w.state.off,
        live: &[],
        profiles: &[],
        scratch: &w.scratch,
        provenance: &prov,
        rulings: None,
    };
    let unknown = unknown.to_string_lossy().into_owned();
    for folder in [unknown.as_str(), "work/fake-project", "fake-relative"] {
        assert_eq!(
            overview_with(&deps, Some(folder)).err().as_deref(),
            Some(TEXT_NOT_KNOWN)
        );
        assert_eq!(
            stamps_with(&deps, Some(folder)).err().as_deref(),
            Some(TEXT_NOT_KNOWN)
        );
    }
    assert_eq!(calls.get(), 0);
}

#[test]
fn effective_rows_name_their_level() {
    let w = World::new();
    let user = w.config().join("settings.json");
    let project = w.dot().join("settings.json");
    put(
        &user,
        "{ \"model\": \"fake-model-user\", \"permissions\": { \"allow\": [\"Bash(fake-b)\"] } }\n",
    );
    put(
        &project,
        "{ \"model\": \"fake-model-project\", \"permissions\": { \"allow\": [\"Bash(fake-a)\"] } }\n",
    );
    let prov = |_: &Path| {
        Ok(answer(
            json!([
                tier("user", Some(&user), &["model", "permissions.allow"]),
                tier("project", Some(&project), &["model", "permissions.allow"]),
            ]),
            json!({ "model": "fake-model-project" }),
        ))
    };

    let o = overview(&w, &w.env(), Some(&w.project), &prov);

    let eff = row(&o["effective"], "model").unwrap();
    assert_eq!(eff["level"], "project");
    assert_eq!(
        eff["value"],
        json!({ "kind": "plain", "value": "fake-model-project" })
    );
    let user_rows = &view(&o, "user").unwrap()["rows"];
    let project_rows = &view(&o, "project").unwrap()["rows"];
    assert_eq!(row(user_rows, "model").unwrap()["overridden"], true);
    assert_eq!(row(project_rows, "model").unwrap()["overridden"], false);
    let allow = row(user_rows, "permissions.allow").unwrap();
    assert_eq!(allow["overridden"], false);
    assert_eq!(
        allow["value"],
        json!({ "kind": "plain", "value": ["Bash(fake-b)"] })
    );
    assert_eq!(
        row(project_rows, "permissions.allow").unwrap()["overridden"],
        false
    );
    let paths: Vec<&str> = list(&o["effective"])
        .iter()
        .map(|r| r["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        paths.iter().filter(|p| **p == "model").count(),
        1,
        "{paths:?}"
    );
    assert!(paths.contains(&"permissions.allow"), "{paths:?}");
    assert_eq!(o["provenance"], Value::Null);
}

fn winners(o: &Value) -> BTreeSet<(String, String)> {
    list(&o["effective"])
        .iter()
        .filter(|r| r["level"] != "managed")
        .map(|r| {
            (
                r["path"].as_str().unwrap().to_string(),
                r["level"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

#[test]
fn provenance_missing_falls_back_to_the_documented_order() {
    let w = World::new();
    let user = w.config().join("settings.json");
    let project = w.dot().join("settings.json");
    let local = w.dot().join("settings.local.json");
    put(
        &user,
        "{ \"model\": \"fake-u\", \"outputStyle\": \"fake-u-style\", \"cleanupPeriodDays\": 7 }\n",
    );
    put(&project, "{ \"model\": \"fake-p\" }\n");
    put(&local, "{ \"outputStyle\": \"fake-l-style\" }\n");
    let good = |_: &Path| {
        Ok(answer(
            json!([
                tier(
                    "user",
                    Some(&user),
                    &["model", "outputStyle", "cleanupPeriodDays"]
                ),
                tier("project", Some(&project), &["model"]),
                tier("local", Some(&local), &["outputStyle"]),
            ]),
            json!({ "model": "fake-p", "outputStyle": "fake-l-style" }),
        ))
    };
    let failing = |_: &Path| Err("fake: the agent did not answer".to_string());

    let read = overview(&w, &w.env(), Some(&w.project), &good);
    let fallback = overview(&w, &w.env(), Some(&w.project), &failing);

    assert_eq!(read["provenance"], Value::Null);
    assert_eq!(fallback["provenance"], TEXT_FALLBACK);
    let want = BTreeSet::from([
        ("model".to_string(), "project".to_string()),
        ("outputStyle".to_string(), "local".to_string()),
        ("cleanupPeriodDays".to_string(), "user".to_string()),
    ]);
    assert_eq!(winners(&read), want);
    assert_eq!(winners(&fallback), want);
    let rows = &view(&fallback, "user").unwrap()["rows"];
    assert_eq!(row(rows, "model").unwrap()["overridden"], true);
    assert_eq!(row(rows, "outputStyle").unwrap()["overridden"], true);
    assert_eq!(row(rows, "cleanupPeriodDays").unwrap()["overridden"], false);
}

fn session(key: &str, cwd: &Path, agent: Option<&str>, state: &str) -> LiveSession {
    LiveSession {
        key: key.to_string(),
        cwd: cwd.to_string_lossy().into_owned(),
        resume_id: None,
        agent_session_id: None,
        profile_id: Some("fake-profile-1".to_string()),
        permission_mode: Some("plan".to_string()),
        state: state.to_string(),
        agent_id: agent.map(str::to_string),
        model: Some("fake-model-cli".to_string()),
    }
}

#[test]
fn command_line_level_from_the_live_session() {
    let w = World::new();
    let inside = w.project.join("sub");
    let other = w.root.join("work").join("other-project");
    fs::create_dir_all(&inside).unwrap();
    fs::create_dir_all(&other).unwrap();
    let profiles = vec![
        (
            "fake-profile-0".to_string(),
            "Fake other profile".to_string(),
        ),
        ("fake-profile-1".to_string(), "Fake profile".to_string()),
    ];
    let prov = |_: &Path| Ok(answer(json!([]), json!({})));
    let line = |live: &[LiveSession]| {
        let o = overview_live(&w, &w.env(), Some(&w.project), live, &profiles, &prov).unwrap();
        o["commandLine"].clone()
    };

    let want = json!({ "model": "fake-model-cli", "mode": "plan", "profile": "Fake profile" });
    assert_eq!(line(&[session("s-1", &w.project, None, "running")]), want);
    assert_eq!(line(&[session("s-2", &inside, None, "running")]), want);
    let mut bare = session("s-3", &w.project, None, "running");
    (bare.profile_id, bare.model, bare.permission_mode) = (None, None, None);
    assert_eq!(
        line(&[bare]),
        json!({ "model": null, "mode": null, "profile": null })
    );
    assert_eq!(
        line(&[session("s-4", &w.project, Some("fake-acp"), "running")]),
        Value::Null
    );
    assert_eq!(
        line(&[session("s-5", &other, None, "running")]),
        Value::Null
    );
    assert_eq!(
        line(&[session("s-6", &w.project, None, "closed")]),
        Value::Null
    );
    assert_eq!(line(&[]), Value::Null);
}

#[test]
fn config_dir_follows_the_agent_env() {
    let w = World::new();
    let agent_config = w.root.join("agent-config");
    put(
        &agent_config.join("settings.json"),
        "{ \"model\": \"fake-from-agent-env\" }\n",
    );
    put(&agent_config.join("agents/from-env.md"), AGENT);
    put(
        &w.config().join("settings.json"),
        "{ \"model\": \"fake-from-home\" }\n",
    );
    put(&w.config().join("agents/home-only.md"), AGENT);
    let env = w.env_with(&[("CLAUDE_CONFIG_DIR", &agent_config)]);
    let user_file = agent_config.join("settings.json");
    let prov = |_: &Path| {
        Ok(answer(
            json!([tier("user", Some(&user_file), &["model"])]),
            json!({ "model": "fake-from-agent-env" }),
        ))
    };

    for folder in [None, Some(w.project.as_path())] {
        let o = overview(&w, &env, folder, &prov);
        let user = level(&o, "user").unwrap();
        assert!(
            Path::new(user["root"].as_str().unwrap()).ends_with("agent-config"),
            "{user}"
        );
        assert_eq!(user["readOnly"], Value::Null);
        let agents: Vec<&Value> = items(&o, "user", "agent");
        assert_eq!(agents.len(), 1);
        assert_eq!(agents[0]["name"], "from-env");
        let eff = row(&o["effective"], "model").unwrap();
        assert_eq!(
            eff["value"],
            json!({ "kind": "plain", "value": "fake-from-agent-env" })
        );
        let text = serde_json::to_string(&o).unwrap();
        assert!(
            !text.contains("fake-from-home") && !text.contains("home-only"),
            "{text}"
        );
        let home_config = w.config();
        for l in list(&o["levels"]) {
            for i in list(&l["items"]) {
                assert!(
                    !Path::new(i["path"].as_str().unwrap()).starts_with(&home_config),
                    "{i}"
                );
            }
        }
    }
}

#[test]
fn another_config_dir_is_read_only() {
    let w = World::new();
    let own = w.config().join("settings.json");
    put(&own, "{ \"model\": \"fake-own\" }\n");
    let other = w.root.join("other-config").join("settings.json");
    put(&other, "{ \"model\": \"fake-other\" }\n");
    let pointing = |file: &Path| {
        answer(
            json!([tier("user", Some(file), &["model"])]),
            json!({ "model": "fake-own" }),
        )
    };

    let o = overview(&w, &w.env(), None, &|_: &Path| Ok(pointing(&other)));
    assert_eq!(
        level(&o, "user").unwrap()["readOnly"],
        TEXT_OTHER_CONFIG_DIR
    );
    let o = overview(&w, &w.env(), Some(&w.project), &|_: &Path| {
        Ok(pointing(&other))
    });
    assert_eq!(
        level(&o, "user").unwrap()["readOnly"],
        TEXT_OTHER_CONFIG_DIR
    );

    let o = overview(&w, &w.env(), None, &|_: &Path| Ok(pointing(&own)));
    assert_eq!(level(&o, "user").unwrap()["readOnly"], Value::Null);
}

#[test]
fn everywhere_resolves_at_a_scratch_folder() {
    let w = World::new();
    let user = w.config().join("settings.json");
    put(&user, "{ \"model\": \"fake-model-user\" }\n");
    let calls = RefCell::new(Vec::<PathBuf>::new());
    let fake_project = w.scratch.join(".claude").join("settings.json");
    let prov = |cwd: &Path| {
        calls.borrow_mut().push(cwd.to_path_buf());
        Ok(answer(
            json!([
                tier("user", Some(&user), &["model"]),
                tier("project", Some(&fake_project), &["outputStyle"]),
                tier("local", None, &["permissions.defaultMode"]),
            ]),
            json!({ "model": "fake-model-user", "outputStyle": "fake-style" }),
        ))
    };

    let o = overview(&w, &w.env(), None, &prov);

    assert_eq!(*calls.borrow(), vec![w.scratch.clone()]);
    assert!(calls.borrow().iter().all(|c| *c != w.home));
    assert_eq!(o["folder"], Value::Null);
    let names = level_names(&o);
    assert!(names.iter().any(|n| n == "user"), "{names:?}");
    assert!(
        names.iter().all(|n| n == "managed" || n == "user"),
        "{names:?}"
    );
    for v in list(&o["settings"]) {
        assert!(v["level"] == "managed" || v["level"] == "user", "{v}");
    }
    assert_eq!(
        winners(&o),
        BTreeSet::from([("model".to_string(), "user".to_string())])
    );
    assert_eq!(o["commandLine"], Value::Null);
}

#[test]
fn same_file_tiers_show_once() {
    let mut w = World::new();
    w.known = vec![w.home.clone()];
    let file = w.config().join("settings.json");
    put(&file, "{ \"model\": \"fake-model-home\" }\n");
    let prov = |_: &Path| {
        Ok(answer(
            json!([
                tier("user", Some(&file), &["model"]),
                tier("project", Some(&file), &["model"]),
            ]),
            json!({ "model": "fake-model-home" }),
        ))
    };

    let o = overview(&w, &w.env(), Some(&w.home), &prov);

    let project = level(&o, "project").unwrap();
    assert_eq!(project["readOnly"], TEXT_SAME_FILE);
    assert!(items(&o, "project", "settings").is_empty(), "{project}");
    assert_eq!(items(&o, "user", "settings").len(), 1);
    assert_eq!(level(&o, "user").unwrap()["readOnly"], Value::Null);
    for v in list(&o["settings"]) {
        if v["level"] == "project" {
            assert!(list(&v["rows"]).is_empty(), "{v}");
        }
    }
    let user_rows = &view(&o, "user").unwrap()["rows"];
    assert_eq!(row(user_rows, "model").unwrap()["overridden"], false);
    assert_eq!(
        winners(&o),
        BTreeSet::from([("model".to_string(), "user".to_string())])
    );
}

#[test]
fn env_model_outranks_model() {
    let w = World::new();
    let user = w.config().join("settings.json");
    let project = w.dot().join("settings.json");
    put(
        &user,
        "{ \"env\": { \"ANTHROPIC_MODEL\": \"fake-env-model\" } }\n",
    );
    put(&project, "{ \"model\": \"fake-model-project\" }\n");
    let prov = |_: &Path| {
        Ok(answer(
            json!([
                tier("user", Some(&user), &["env.ANTHROPIC_MODEL"]),
                tier("project", Some(&project), &["model"]),
            ]),
            json!({ "model": "fake-model-project", "envModel": "fake-env-model" }),
        ))
    };

    for o in [
        overview(&w, &w.env(), Some(&w.project), &prov),
        overview(&w, &w.env(), Some(&w.project), &|_: &Path| {
            Err("fake failure".to_string())
        }),
    ] {
        let eff = row(&o["effective"], "env.ANTHROPIC_MODEL").unwrap();
        assert_eq!(eff["level"], "user");
        assert_eq!(
            eff["value"],
            json!({ "kind": "plain", "value": "fake-env-model" })
        );
        let project_rows = &view(&o, "project").unwrap()["rows"];
        assert_eq!(row(project_rows, "model").unwrap()["overridden"], true);
        let user_rows = &view(&o, "user").unwrap()["rows"];
        assert_eq!(
            row(user_rows, "env.ANTHROPIC_MODEL").unwrap()["overridden"],
            false
        );
    }
}

#[test]
fn all_hooks_off_lists_every_level() {
    let w = World::new();
    let user = w.config().join("settings.json");
    let project = w.dot().join("settings.json");
    let local = w.dot().join("settings.local.json");
    put(&user, "{ \"disableAllHooks\": true }\n");
    put(&project, "{ \"disableAllHooks\": false }\n");
    put(&local, "{ \"disableAllHooks\": true }\n");
    let prov = |_: &Path| {
        Ok(answer(
            json!([
                tier("user", Some(&user), &["disableAllHooks"]),
                tier("project", Some(&project), &["disableAllHooks"]),
                tier("local", Some(&local), &["disableAllHooks"]),
            ]),
            json!({ "disableAllHooks": true }),
        ))
    };

    let o = overview(&w, &w.env(), Some(&w.project), &prov);
    let off: BTreeSet<String> = list(&o["allHooksOff"])
        .iter()
        .map(|l| l.as_str().unwrap().to_string())
        .collect();
    assert_eq!(off, set(&["local", "user"]));

    let o = overview(&w, &w.env(), None, &prov);
    assert_eq!(o["allHooksOff"], json!(["user"]));
}

#[test]
fn stamps_change_only_with_files() {
    let w = World::new();
    put(&w.config().join("settings.json"), "{}\n");
    put(&w.dot().join("settings.json"), "{}\n");
    let env = w.env();
    let calls = Cell::new(0);
    let prov = |_: &Path| -> Result<ConfigProvenance, String> {
        calls.set(calls.get() + 1);
        Err("fake: never asked".to_string())
    };
    let deps = OverviewDeps {
        env: &env,
        known: &w.known,
        ids: &w.state.ids,
        off: &w.state.off,
        live: &[],
        profiles: &[],
        scratch: &w.scratch,
        provenance: &prov,
        rulings: None,
    };
    let folder = w.project.to_string_lossy().into_owned();
    let stamps = || stamps_with(&deps, Some(folder.as_str())).unwrap();

    let first = stamps();
    assert_eq!(first, stamps());
    assert_eq!(
        first,
        peroun_config::scan::stamp(&peroun_config::locations::roots(
            &env,
            Some(w.project.as_path())
        ))
    );
    assert_eq!(
        stamps_with(&deps, None).unwrap(),
        peroun_config::scan::stamp(&peroun_config::locations::roots(&env, None))
    );
    put(&w.root.join("elsewhere/x.md"), AGENT);
    assert_eq!(stamps(), first);

    put(&w.dot().join("agents/a.md"), AGENT);
    let added = stamps();
    assert_ne!(added, first);
    fs::write(w.dot().join("agents/a.md"), format!("{AGENT}more\n")).unwrap();
    let grown = stamps();
    assert_ne!(grown, added);
    fs::remove_file(w.dot().join("agents/a.md")).unwrap();
    assert_ne!(stamps(), grown);
    assert_eq!(calls.get(), 0);
}
