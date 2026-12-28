use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use peroun_lib::config::overview::{OverviewDeps, overview_with};
use peroun_lib::config::types::{ConfigProvenance, ConfigState};
use peroun_paths::{Env, Os};
use serde_json::{Value, json};

struct World {
    _dir: tempfile::TempDir,
    root: PathBuf,
    home: PathBuf,
    project: PathBuf,
    scratch: PathBuf,
    state: ConfigState,
}

impl World {
    fn new() -> World {
        let dir = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(dir.path()).unwrap();
        let (home, project, scratch) = (
            root.join("home"),
            root.join("work").join("fake-project"),
            root.join("scratch"),
        );
        for d in [&home, &project, &scratch] {
            fs::create_dir_all(d).unwrap();
        }
        let state = ConfigState::new(root.join("backups"), root.join("agent-config.json"));
        World {
            _dir: dir,
            root,
            home,
            project,
            scratch,
            state,
        }
    }

    fn config(&self) -> PathBuf {
        self.home.join(".claude")
    }

    fn overview(
        &self,
        folder: Option<&Path>,
        provenance: &dyn Fn(&Path) -> Result<ConfigProvenance, String>,
    ) -> Value {
        let os = if cfg!(target_os = "macos") {
            Os::Macos
        } else if cfg!(windows) {
            Os::Windows
        } else {
            Os::Linux
        };
        let env = Env {
            os,
            home: self.home.clone(),
            vars: HashMap::new(),
            path: Vec::new(),
        };
        let known = vec![self.project.clone()];
        let deps = OverviewDeps {
            env: &env,
            known: &known,
            ids: &self.state.ids,
            off: &self.state.off,
            live: &[],
            profiles: &[],
            scratch: &self.scratch,
            provenance,
            rulings: None,
        };
        let folder = folder.map(|f| f.to_string_lossy().into_owned());
        serde_json::to_value(overview_with(&deps, folder.as_deref()).unwrap()).unwrap()
    }
}

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[cfg(unix)]
#[test]
fn one_file_listed_twice_keeps_an_id_per_row() {
    use std::collections::HashSet;
    use std::os::unix::fs::symlink;
    let w = World::new();
    let dot = w.project.join(".claude");
    put(
        &dot.join("settings.json"),
        "{ \"model\": \"fake-model\" }\n",
    );
    symlink(dot.join("settings.json"), dot.join("settings.local.json")).unwrap();
    put(&dot.join("CLAUDE.md"), "fake instructions\n");
    symlink(dot.join("CLAUDE.md"), w.project.join("CLAUDE.md")).unwrap();

    let o = w.overview(Some(&w.project), &|_: &Path| Err("fake".into()));
    let ids: Vec<&str> = o["levels"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|l| l["items"].as_array().unwrap())
        .map(|i| i["id"].as_str().unwrap())
        .collect();
    let unique: HashSet<&str> = ids.iter().copied().collect();
    assert_eq!(unique.len(), ids.len(), "{ids:?}");
    let settings = |level: &str| {
        o["settings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["level"] == level)
            .unwrap()["itemId"]
            .clone()
    };
    assert_ne!(settings("project"), settings("local"));
    let local = settings("local");
    let entry = w.state.ids.entry(local.as_str().unwrap()).unwrap();
    assert_eq!(entry.path, dot.join("settings.local.json"));
}

#[test]
fn another_config_dir_takes_values_from_the_agent() {
    let w = World::new();
    put(
        &w.config().join("settings.json"),
        "{ \"model\": \"fake-config-model\", \"theme\": \"fake-dark\" }\n",
    );
    let other = w.root.join("other-config").join("settings.json");
    put(&other, "{ \"model\": \"fake-agent-model\" }\n");
    let path = other.to_string_lossy().into_owned();
    let prov = |_: &Path| {
        Ok(serde_json::from_value::<ConfigProvenance>(json!({
            "tiers": [{ "source": "user", "path": path, "keys": ["model", "theme"] }],
            "effective": {
                "model": "fake-agent-model", "envModel": null, "defaultMode": null,
                "outputStyle": null, "disableAllHooks": false, "managedHooksOnly": false,
                "managedRulesOnly": false
            },
            "error": null
        }))
        .unwrap())
    };

    let o = w.overview(None, &prov);
    let effective = o["effective"].as_array().unwrap();
    let model = effective.iter().find(|r| r["path"] == "model").unwrap();
    assert_eq!(model["value"]["value"], "fake-agent-model");
    assert!(
        effective.iter().all(|r| r["path"] != "theme"),
        "{effective:?}"
    );
}
