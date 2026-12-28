use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use peroun_config::others::{AGENT_FILES, Notation, masked_lines, other_files, system_root};
use peroun_paths::{Env, Os};

fn this_os() -> Os {
    if cfg!(target_os = "macos") {
        Os::Macos
    } else if cfg!(windows) {
        Os::Windows
    } else {
        Os::Linux
    }
}

fn env_at(home: PathBuf, vars: &[(&str, &str)]) -> Env {
    Env {
        os: this_os(),
        home,
        vars: vars
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect::<HashMap<_, _>>(),
        path: Vec::new(),
    }
}

#[test]
fn lane_e_stubs() {
    assert!(AGENT_FILES.is_empty());

    let tmp = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(tmp.path()).unwrap();
    let home = base.join("home");
    let project = base.join("work/fake-project");
    let system = base.join("system");
    for dir in [home.join(".codex"), project.clone(), system.clone()] {
        fs::create_dir_all(dir).unwrap();
    }
    fs::write(home.join(".codex/config.toml"), "model = \"fake\"\n").unwrap();
    fs::write(project.join("AGENTS.md"), "Fake agents notes.\n").unwrap();
    let env = env_at(home, &[]);
    assert!(other_files(&env, &system, Some(&project)).is_empty());
    assert!(other_files(&env, &system, None).is_empty());

    let text = "api_key = \"fake-value-1234\"\nmodel = \"fake-model\"\n";
    let (shown, masked) = masked_lines(text, Notation::Toml);
    assert_eq!(masked, 1);
    assert!(!shown.contains("fake-value-1234"), "{shown}");
    assert!(!shown.contains("fake-model"), "{shown}");
}

#[test]
fn system_root_is_the_systems_folder() {
    let fake = if cfg!(windows) {
        "C:\\FakeProgramData"
    } else {
        "/fake/program-data"
    };
    let env = env_at(PathBuf::from("/fake/home"), &[("PROGRAMDATA", fake)]);
    let want = if cfg!(windows) {
        PathBuf::from(fake)
    } else if cfg!(target_os = "macos") {
        PathBuf::from("/Library/Application Support")
    } else {
        PathBuf::from("/etc")
    };
    assert_eq!(system_root(&env), want);
}
