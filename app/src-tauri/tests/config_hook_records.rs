use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use peroun_config::hooks::hooks_of;
use peroun_config::{ItemKind, Level};
use peroun_lib::config::hooks::{hook_remove_with, hook_set_on_with};
use peroun_lib::config::types::{
    CodeChange, ConfigDeps, ConfigEntry, ConfigSaved, ConfigState, Consent, NoKeys, Preview,
    Written,
};
use peroun_lib::config::write::save_with;
use peroun_lib::viewer::access::ViewerState;
use peroun_paths::{Env, Os};

const SETTINGS: &str = r#"{
  "hooks": {
    "Stop": [ { "hooks": [ { "type": "command", "command": "echo fake-a" } ] } ]
  }
}
"#;

fn host_os() -> Os {
    if cfg!(target_os = "macos") {
        Os::Macos
    } else if cfg!(windows) {
        Os::Windows
    } else {
        Os::Linux
    }
}

fn quiet(_: &Written) {}

struct Yes;

impl Consent for Yes {
    fn confirm_code(&self, _changes: &[CodeChange]) -> bool {
        true
    }
    fn confirm_secret(&self, _names: &[String]) -> bool {
        true
    }
    fn confirm_run(&self, _command: &str, _shell: &str) -> bool {
        false
    }
}

struct Rig {
    _tmp: tempfile::TempDir,
    k: PathBuf,
    env: Env,
    known: Vec<PathBuf>,
    state: ConfigState,
    viewer: ViewerState,
}

impl Rig {
    fn new() -> Rig {
        let tmp = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap();
        let home = root.join("home");
        fs::create_dir_all(home.join(".claude")).unwrap();
        let k = root.join("alpha-project");
        fs::create_dir_all(k.join(".claude")).unwrap();
        let app = root.join("app-data");
        fs::create_dir_all(&app).unwrap();
        let env = Env {
            os: host_os(),
            home,
            vars: HashMap::new(),
            path: Vec::new(),
        };
        let state = ConfigState::new(app.join("config-backups"), app.join("agent-config.json"));
        Rig {
            _tmp: tmp,
            known: vec![k.clone()],
            k,
            env,
            state,
            viewer: ViewerState::default(),
        }
    }

    fn deps(&self) -> ConfigDeps<'_> {
        ConfigDeps {
            env: &self.env,
            known: &self.known,
            state: &self.state,
            viewer: &self.viewer,
            consent: &Yes,
            live: &[],
            announce: &quiet,
            now_ms: 1_800_000_000_000,
            keys: &NoKeys,
        }
    }

    fn settings(&self) -> PathBuf {
        self.k.join(".claude").join("settings.json")
    }

    fn save(&self, preview: Result<Preview, String>) -> Result<ConfigSaved, String> {
        let v = serde_json::to_value(preview.unwrap_or_else(|e| panic!("{e}"))).unwrap();
        let id = v["previewId"].as_str().unwrap_or_else(|| panic!("{v}"));
        save_with(&self.deps(), id)
    }

    // The id of the turned-off record of the only hook.
    fn turn_off(&self) -> String {
        fs::write(self.settings(), SETTINGS).unwrap();
        let item = self.state.ids.issue(ConfigEntry {
            path: fs::canonicalize(self.settings()).unwrap(),
            level: Level::Project,
            kind: ItemKind::Settings,
            folder: Some(self.k.clone()),
        });
        let value = serde_json::from_str(SETTINGS).unwrap();
        let key = hooks_of(Level::Project, Some(&self.k), &value)[0]
            .key
            .clone();
        let off = hook_set_on_with(&self.deps(), &format!("{item}/{key}"), false);
        assert!(matches!(self.save(off), Ok(ConfigSaved::Saved { .. })));
        format!("{item}/off-{key}")
    }

    fn records(&self) -> usize {
        self.state.off.rows(Level::Project, Some(&self.k)).len()
    }
}

fn files_under(dir: &Path) -> usize {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .filter_map(Result::ok)
        .map(|e| match e.path().is_dir() {
            true => files_under(&e.path()),
            false => 1,
        })
        .sum()
}

#[test]
fn removing_a_record_leaves_the_file_alone() {
    let rig = Rig::new();
    let off = rig.turn_off();
    let bytes = b"{ \"model\": \"fake-model\" }\r\n";
    fs::write(rig.settings(), bytes).unwrap();
    let backups = files_under(rig.state.backups.dir());
    let saved = rig.save(hook_remove_with(&rig.deps(), &off));
    assert!(matches!(saved, Ok(ConfigSaved::Saved { .. })), "{saved:?}");
    assert_eq!(fs::read(rig.settings()).unwrap(), bytes);
    assert_eq!(files_under(rig.state.backups.dir()), backups);
    assert_eq!(rig.records(), 0);
}

#[test]
fn removing_a_record_creates_no_file() {
    let rig = Rig::new();
    let off = rig.turn_off();
    fs::remove_file(rig.settings()).unwrap();
    let saved = rig.save(hook_remove_with(&rig.deps(), &off));
    assert!(matches!(saved, Ok(ConfigSaved::Saved { .. })), "{saved:?}");
    assert!(!rig.settings().exists());
    assert_eq!(rig.records(), 0);
}

#[cfg(unix)]
#[test]
fn a_record_that_cannot_be_dropped_is_said() {
    use std::os::unix::fs::PermissionsExt;
    let rig = Rig::new();
    let off = rig.turn_off();
    let on = hook_set_on_with(&rig.deps(), &off, true);
    let app = rig.state.backups.dir().parent().unwrap().to_path_buf();
    fs::set_permissions(&app, fs::Permissions::from_mode(0o500)).unwrap();
    let saved = rig.save(on);
    fs::set_permissions(&app, fs::Permissions::from_mode(0o700)).unwrap();
    let line = saved.expect_err("the failed drop answers a line");
    assert!(line.contains("could not drop its record"), "{line}");
    assert!(
        fs::read_to_string(rig.settings())
            .unwrap()
            .contains("echo fake-a")
    );
    assert_eq!(rig.records(), 1);
}
