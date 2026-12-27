use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};

use peroun_agents::custom::add_custom;
use peroun_agents::resolve::{Launch, Resolved, resolve};
use peroun_agents::settings::AgentSettings;
use peroun_agents::table::{AGENT_PATHEXT, find, row};
use tempfile::TempDir;

fn program(dir: &Path, name: &str) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    let file = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    let path = dir.join(file);
    fs::write(&path, b"#!/bin/sh\nexit 0\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    path
}

fn pathext() -> Option<&'static OsStr> {
    cfg!(windows).then(|| OsStr::new(AGENT_PATHEXT))
}

fn path_of(dirs: &[&Path]) -> OsString {
    std::env::join_paths(dirs).unwrap()
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

fn gemini_launch(program: PathBuf) -> Launch {
    Launch {
        agent_id: "gemini".to_string(),
        name: "gemini --acp".to_string(),
        program,
        args: strings(&["--acp"]),
    }
}

fn launch_of(resolved: Resolved) -> Launch {
    match resolved {
        Resolved::Ready(launch) | Resolved::NeedsConsent(launch) => launch,
        other => panic!("{other:?}"),
    }
}

#[test]
fn chosen_programs_replace_the_found_one() {
    let tmp = TempDir::new().unwrap();
    let (on_path, elsewhere) = (tmp.path().join("bin"), tmp.path().join("chosen"));
    program(&on_path, "gemini");
    let chosen = program(&elsewhere, "fake-gemini-build");
    let path = path_of(&[&on_path]);
    let found = find(row("gemini").unwrap(), &path, pathext()).unwrap();

    let mut s = AgentSettings::default();
    assert_eq!(
        launch_of(resolve(&s, "gemini", &path, pathext())),
        gemini_launch(found.clone())
    );

    s.chosen.insert("gemini".to_string(), chosen.clone());
    assert_eq!(
        launch_of(resolve(&s, "gemini", &path, pathext())),
        gemini_launch(chosen.clone())
    );
    assert_eq!(
        launch_of(resolve(&s, "gemini", OsStr::new(""), pathext())),
        gemini_launch(chosen.clone())
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&chosen, fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(
            launch_of(resolve(&s, "gemini", &path, pathext())),
            gemini_launch(found.clone())
        );
        fs::set_permissions(&chosen, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fs::remove_file(&chosen).unwrap();
    assert_eq!(
        launch_of(resolve(&s, "gemini", &path, pathext())),
        gemini_launch(found)
    );
    assert_eq!(
        resolve(&s, "gemini", OsStr::new(""), pathext()),
        Resolved::NotFound {
            hint: "npm".to_string()
        }
    );
}

#[test]
fn forget_drops_consent() {
    let tmp = TempDir::new().unwrap();
    let bin = tmp.path().join("bin");
    program(&bin, "gemini");
    let path = path_of(&[&bin]);
    let mut s = AgentSettings::default();
    let launch = launch_of(resolve(&s, "gemini", &path, pathext()));
    s.consent(&launch.program).unwrap();
    assert_eq!(
        resolve(&s, "gemini", &path, pathext()),
        Resolved::Ready(launch.clone())
    );

    s.forget(&launch.program);
    assert!(s.consented.is_empty());
    assert_eq!(
        resolve(&s, "gemini", &path, pathext()),
        Resolved::NeedsConsent(launch)
    );
}

#[test]
fn resolve_answers() {
    let tmp = TempDir::new().unwrap();
    let bin = tmp.path().join("bin");
    program(&bin, "gemini");
    program(&bin, "copilot");
    let path = path_of(&[&bin]);
    let mut s = AgentSettings::default();

    let gemini = find(row("gemini").unwrap(), &path, pathext()).unwrap();
    assert_eq!(
        resolve(&s, "gemini", &path, pathext()),
        Resolved::NeedsConsent(gemini_launch(gemini.clone()))
    );
    s.consent(&gemini).unwrap();
    assert_eq!(
        resolve(&s, "gemini", &path, pathext()),
        Resolved::Ready(gemini_launch(gemini))
    );

    let copilot = find(row("copilot").unwrap(), &path, pathext()).unwrap();
    assert_eq!(
        resolve(&s, "copilot", &path, pathext()),
        Resolved::NeedsConsent(Launch {
            agent_id: "copilot".to_string(),
            name: "copilot --acp --stdio".to_string(),
            program: copilot,
            args: strings(&["--acp", "--stdio"]),
        })
    );

    assert_eq!(
        resolve(&s, "qwen", &path, pathext()),
        Resolved::NotFound {
            hint: "npm".to_string()
        }
    );
    assert_eq!(
        resolve(&s, "vibe-acp", &path, pathext()),
        Resolved::NotFound {
            hint: "uv".to_string()
        }
    );

    let mine = program(&tmp.path().join("own"), "fake-own-agent");
    let id = add_custom(
        &mut s,
        "My agent",
        mine.clone(),
        strings(&["--acp", "fake value"]),
    )
    .unwrap();
    let launch = Launch {
        agent_id: id.clone(),
        name: "My agent".to_string(),
        program: mine.clone(),
        args: strings(&["--acp", "fake value"]),
    };
    assert_eq!(
        resolve(&s, &id, &path, pathext()),
        Resolved::NeedsConsent(launch.clone())
    );
    s.consent(&mine).unwrap();
    assert_eq!(
        resolve(&s, &id, OsStr::new(""), pathext()),
        Resolved::Ready(launch)
    );

    fs::remove_file(&mine).unwrap();
    assert_eq!(
        resolve(&s, &id, &path, pathext()),
        Resolved::NotFound {
            hint: String::new()
        }
    );

    for unknown in ["", "no-such-agent", "custom-99", "goose"] {
        assert_eq!(
            resolve(&s, unknown, &path, pathext()),
            Resolved::Unknown,
            "{unknown}"
        );
    }
}
