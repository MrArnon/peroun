#[path = "helpers/runs_lab.rs"]
mod runs_lab;

use std::path::{Path, PathBuf};

use runs_lab::*;
use serde_json::Value;

const SUBSCRIPTION: &str = "acct-fake-sub-1";
const CODEX: &str = "agent-fake-codex-1";

struct Four {
    default: String,
    codex: Option<String>,
    copilot: String,
    gemini: String,
    codex_folder: Option<PathBuf>,
}

// The four starts, none waited on before the next.
fn four(lab: &Lab) -> Four {
    lab.subscription(SUBSCRIPTION);
    let codex_folder = cfg!(not(windows)).then(|| lab.agent_connection(CODEX, "codex-acp"));
    let default = lab.start_default(SUBSCRIPTION);
    let codex = lab.start("codex-acp", Some(CODEX));
    let copilot = lab.start("copilot", Some("inherit")).unwrap();
    let gemini = lab.start("gemini", Some("inherit")).unwrap();
    let codex = if cfg!(windows) {
        assert_eq!(codex, Err(NO_SYSTEM.to_string()));
        None
    } else {
        Some(codex.unwrap())
    };
    Four {
        default,
        codex,
        copilot,
        gemini,
        codex_folder,
    }
}

impl Four {
    fn keys(&self) -> Vec<&str> {
        let mut keys = vec![
            self.default.as_str(),
            self.copilot.as_str(),
            self.gemini.as_str(),
        ];
        keys.extend(self.codex.as_deref());
        keys
    }
}

fn under(root: &Path, params: &Value) {
    let program = Path::new(params["agent"]["program"].as_str().unwrap());
    let program = std::fs::canonicalize(program).unwrap();
    assert!(
        program.starts_with(std::fs::canonicalize(root).unwrap()),
        "{program:?} is not a temporary fake"
    );
}

#[test]
fn four_starts_are_live_together() {
    let lab = Lab::new();
    let four = four(&lab);
    let keys = four.keys();
    assert_eq!(keys.len(), if cfg!(windows) { 3 } else { 4 });
    assert!(lab.ready(&keys), "{:?}", lab.host.list());
    let live = lab.host.list();
    for key in &keys {
        assert!(
            live.iter().any(|s| s.key == *key && s.state == "ready"),
            "{key} is not live beside the others"
        );
    }
    for key in [&four.copilot, &four.gemini] {
        under(&lab.root, &lab.start_of(key));
    }
    if let Some(key) = &four.codex {
        under(&lab.root, &lab.start_of(key));
    }
    assert!(lab.start_of(&four.default).get("agent").is_none());
    lab.host.shutdown();
}

#[test]
fn only_the_folder_connection_carries_env() {
    let lab = Lab::new();
    let four = four(&lab);
    assert!(lab.ready(&four.keys()));
    for key in [&four.copilot, &four.gemini] {
        let params = lab.start_of(key);
        assert!(carries_none(&params), "{params}");
        assert!(!params.to_string().contains("CODEX_HOME"), "{params}");
        if let Some(folder) = &four.codex_folder {
            assert!(
                !params.to_string().contains(&*folder.to_string_lossy()),
                "{params}"
            );
        }
    }
    let default = lab.start_of(&four.default);
    assert!(carries_none(&default), "{default}");
    assert!(!default.to_string().contains("CODEX_HOME"), "{default}");

    if let (Some(key), Some(folder)) = (&four.codex, &four.codex_folder) {
        let params = lab.start_of(key);
        let env = params["env"].as_object().expect("an env object");
        assert_eq!(env.len(), 1, "{params}");
        assert!(
            same(Path::new(env["CODEX_HOME"].as_str().unwrap()), folder),
            "{params}"
        );
        let unset = strings(&params["unset"]);
        for name in plain_clear_env("codex-acp") {
            assert!(unset.iter().any(|n| n == name), "{name}: {params}");
        }
        assert!(!unset.iter().any(|n| n == "CODEX_HOME"), "{params}");
        assert_eq!(
            strings(&params["unsetPrefixes"]),
            Vec::<String>::new(),
            "{params}"
        );
        assert_eq!(params["connection"], CODEX, "{params}");
        assert!(!params.to_string().contains(OWNER_KEY), "{params}");
        assert!(!params.to_string().contains(OWNER_GH), "{params}");
    }
    lab.host.shutdown();
}

#[test]
fn each_session_keeps_its_own_profile() {
    let lab = Lab::new();
    let four = four(&lab);
    assert!(lab.ready(&four.keys()));
    assert_eq!(
        lab.host.session_profile(&four.default).as_deref(),
        Some(SUBSCRIPTION)
    );
    if let Some(key) = &four.codex {
        assert_eq!(lab.host.session_profile(key).as_deref(), Some(CODEX));
    }
    for key in [&four.copilot, &four.gemini] {
        let profile = lab.host.session_profile(key);
        assert!(
            matches!(profile.as_deref(), None | Some("inherit")),
            "{key}: {profile:?}"
        );
    }
    lab.host.shutdown();
}

#[cfg(not(windows))]
#[test]
fn two_folder_connections_carry_two_folders() {
    let lab = Lab::new();
    let ids = ["agent-fake-codex-1", "agent-fake-codex-2"];
    let folders: Vec<PathBuf> = ids
        .iter()
        .map(|id| lab.agent_connection(id, "codex-acp"))
        .collect();
    assert!(!same(&folders[0], &folders[1]));
    let keys: Vec<String> = ids
        .iter()
        .map(|id| lab.start("codex-acp", Some(id)).unwrap())
        .collect();
    assert!(lab.ready(&[&keys[0], &keys[1]]));
    for (i, key) in keys.iter().enumerate() {
        let params = lab.start_of(key);
        let home = params["env"]["CODEX_HOME"].as_str().unwrap();
        assert!(same(Path::new(home), &folders[i]), "{params}");
        assert_eq!(params["connection"], ids[i], "{params}");
        let other = folders[1 - i].to_string_lossy().into_owned();
        assert!(!params.to_string().contains(&other), "{params}");
        under(&lab.root, &params);
        assert_eq!(lab.host.session_profile(key).as_deref(), Some(ids[i]));
    }
    lab.host.shutdown();
}
