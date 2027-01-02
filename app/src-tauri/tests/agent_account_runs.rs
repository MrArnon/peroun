#[path = "helpers/runs_lab.rs"]
mod runs_lab;

use peroun_lib::agent::connection_start::launch_env;
use runs_lab::*;

#[cfg(not(windows))]
use std::fs;
#[cfg(not(windows))]
use std::path::Path;

#[cfg(not(windows))]
use peroun_lib::agent::connection_start::refuse_on_connection;

#[cfg(not(windows))]
fn fixed_line(folder: &Path, row_id: &str) -> String {
    let fixed = peroun_agents::table::row(row_id)
        .unwrap()
        .account
        .unwrap()
        .fixed_config
        .expect("the row writes a fixed config");
    fs::read_to_string(folder.join(fixed.file)).expect("the fixed config was written")
}

#[cfg(not(windows))]
fn assert_fixed_key_first(folder: &Path) {
    let fixed = peroun_agents::table::row("codex-acp")
        .unwrap()
        .account
        .unwrap()
        .fixed_config
        .unwrap();
    let text = fixed_line(folder, "codex-acp");
    let first = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('#'))
        .unwrap_or_else(|| panic!("an empty fixed config: {text:?}"));
    let (key, value) = first.split_once('=').unwrap_or_else(|| panic!("{first:?}"));
    assert_eq!(key.trim(), fixed.key, "{text:?}");
    assert_eq!(value.trim(), "\"file\"", "{text:?}");
}

#[cfg(not(windows))]
#[test]
fn a_run_on_a_connection_gets_its_env() {
    let lab = Lab::new();
    let codex = lab.agent_connection("agent-fake-codex-1", "codex-acp");
    let req = request(
        &lab.work(),
        Some("codex-acp"),
        Some("agent-fake-codex-1"),
        None,
    );
    let env = launch_env(Some(&lab.store), &req)
        .unwrap()
        .expect("a connection's run carries its environment");
    let spec = peroun_agents::table::row("codex-acp")
        .unwrap()
        .account
        .unwrap();
    assert_eq!(env.set.len(), 1 + spec.fixed_env.len(), "{env:?}");
    assert_eq!(env.set[0].0, spec.home_var, "{env:?}");
    assert_eq!(spec.home_var, "CODEX_HOME");
    assert!(same(Path::new(&env.set[0].1), &codex), "{env:?}");
    for name in plain_clear_env("codex-acp") {
        assert!(
            env.unset.iter().any(|n| n == name),
            "{name} not cleared: {env:?}"
        );
    }
    assert!(!env.unset.iter().any(|n| n == spec.home_var), "{env:?}");
    assert!(env.unset_prefixes.is_empty(), "{env:?}");
    assert_fixed_key_first(&codex);

    let kimi = lab.agent_connection("agent-fake-kimi-1", "kimi");
    let req = request(&lab.work(), Some("kimi"), Some("agent-fake-kimi-1"), None);
    let env = launch_env(Some(&lab.store), &req)
        .unwrap()
        .expect("kimi's env");
    assert_eq!(env.set[0].0, "KIMI_CODE_HOME", "{env:?}");
    assert!(same(Path::new(&env.set[0].1), &kimi), "{env:?}");
    assert_eq!(
        env.unset_prefixes,
        vec!["KIMI_MODEL_".to_string()],
        "{env:?}"
    );
    for name in plain_clear_env("kimi") {
        assert!(
            env.unset.iter().any(|n| n == name),
            "{name} not cleared: {env:?}"
        );
    }

    let key = lab.start("codex-acp", Some("agent-fake-codex-1")).unwrap();
    assert!(lab.ready(&[&key]));
    let params = lab.start_of(&key);
    let sent = params["env"].as_object().expect("an env object");
    assert_eq!(sent.len(), 1, "{params}");
    assert!(
        same(Path::new(sent["CODEX_HOME"].as_str().unwrap()), &codex),
        "{params}"
    );
    let unset = strings(&params["unset"]);
    for name in plain_clear_env("codex-acp") {
        assert!(unset.iter().any(|n| n == name), "{name} not sent: {params}");
    }
    assert!(strings(&params["unsetPrefixes"]).is_empty(), "{params}");
    assert_eq!(params["connection"], "agent-fake-codex-1", "{params}");
    let program = Path::new(params["agent"]["program"].as_str().unwrap());
    assert!(same(program, &lab.programs["codex-acp"]), "{params}");
    assert!(!params.to_string().contains(OWNER_KEY), "{params}");
    assert_eq!(
        lab.host.session_profile(&key).as_deref(),
        Some("agent-fake-codex-1")
    );
    lab.host.shutdown();
}

#[cfg(not(windows))]
#[test]
fn a_connection_of_another_agent_is_refused() {
    let lab = Lab::new();
    lab.agent_connection("agent-fake-kimi-1", "kimi");
    lab.subscription("acct-fake-1");
    let ask = |agent: &str, profile: &str| {
        launch_env(
            Some(&lab.store),
            &request(&lab.work(), Some(agent), Some(profile), None),
        )
    };
    assert_eq!(
        ask("codex-acp", "agent-fake-kimi-1"),
        Err(OTHER_AGENT.to_string())
    );
    assert_eq!(
        ask("codex-acp", "acct-fake-1"),
        Err(DEFAULT_ONLY.to_string())
    );
    assert_eq!(
        lab.start("codex-acp", Some("agent-fake-kimi-1")),
        Err(OTHER_AGENT.to_string())
    );
    assert_eq!(
        lab.start("codex-acp", Some("acct-fake-1")),
        Err(DEFAULT_ONLY.to_string())
    );
    assert_eq!(
        lab.start("copilot", Some("agent-fake-kimi-1")),
        Err(DEFAULT_ONLY.to_string()),
        "a row with no folder of its own takes no connection"
    );
    assert!(lab.sent("session/start").is_empty());
    assert!(lab.host.list().is_empty());
    lab.host.shutdown();
}

#[test]
fn use_my_settings_passes_no_env() {
    let lab = Lab::new();
    let work = lab.work();
    for agent in ["codex-acp", "copilot", "gemini"] {
        for profile in [None, Some("inherit")] {
            let req = request(&work, Some(agent), profile, None);
            assert_eq!(
                launch_env(Some(&lab.store), &req),
                Ok(None),
                "{agent} {profile:?}"
            );
            assert_eq!(launch_env(None, &req), Ok(None), "{agent} {profile:?}");
        }
    }
    let keys = [
        lab.start("codex-acp", Some("inherit")).unwrap(),
        lab.start("copilot", Some("inherit")).unwrap(),
        lab.start("gemini", None).unwrap(),
    ];
    assert!(lab.ready(&[&keys[0], &keys[1], &keys[2]]));
    for key in &keys {
        let params = lab.start_of(key);
        assert!(carries_none(&params), "{params}");
        assert!(params["agent"].is_object(), "{params}");
    }
    lab.host.shutdown();
}

#[cfg(not(windows))]
#[test]
fn a_deleted_connection_is_refused_on_resume() {
    let lab = Lab::new();
    lab.agent_connection("agent-fake-kept-1", "codex-acp");
    // A folder left behind with no record: the connection was deleted.
    fs::create_dir_all(lab.folder_of("agent-fake-gone-1")).unwrap();
    let resume = Some("fake-acp-resume-1");
    let req = request(
        &lab.work(),
        Some("codex-acp"),
        Some("agent-fake-gone-1"),
        resume,
    );
    assert_eq!(launch_env(Some(&lab.store), &req), Err(DELETED.to_string()));
    assert_eq!(
        lab.start_with(
            "codex-acp",
            Some("agent-fake-gone-1"),
            resume,
            Some(&lab.store)
        ),
        Err(DELETED.to_string()),
        "a resume never falls back to the owner's setup"
    );
    assert_eq!(
        lab.start("codex-acp", Some("agent-fake-gone-1")),
        Err(DELETED.to_string())
    );
    assert!(lab.sent("session/start").is_empty());
    assert!(lab.host.list().is_empty());
    lab.host.shutdown();
}

#[cfg(not(windows))]
#[test]
fn no_store_is_a_deleted_connection() {
    let lab = Lab::new();
    lab.agent_connection("agent-fake-codex-1", "codex-acp");
    let req = request(
        &lab.work(),
        Some("codex-acp"),
        Some("agent-fake-codex-1"),
        None,
    );
    assert!(matches!(launch_env(Some(&lab.store), &req), Ok(Some(_))));
    assert_eq!(launch_env(None, &req), Err(DELETED.to_string()));
    assert_eq!(
        lab.start_with("codex-acp", Some("agent-fake-codex-1"), None, None),
        Err(DELETED.to_string())
    );
    assert_eq!(
        lab.start_with(
            "codex-acp",
            Some("agent-fake-codex-1"),
            Some("fake-acp-resume-1"),
            None
        ),
        Err(DELETED.to_string())
    );
    assert!(lab.sent("session/start").is_empty());
    assert!(lab.host.list().is_empty());
    lab.host.shutdown();
}

#[cfg(not(windows))]
fn fn_body<'a>(text: &'a str, name: &str) -> &'a str {
    let at = text
        .find(&format!("fn {name}("))
        .or_else(|| text.find(&format!("fn {name}<")))
        .unwrap_or_else(|| panic!("no fn {name}"));
    let end = text[at..].find("\n}\n").map_or(text.len(), |i| at + i);
    &text[at..end]
}

#[cfg(not(windows))]
#[test]
fn a_session_on_a_connection_refuses_the_agent_s_own_sign_in() {
    let lab = Lab::new();
    lab.agent_connection("agent-fake-codex-1", "codex-acp");
    let on_connection = lab.start("codex-acp", Some("agent-fake-codex-1")).unwrap();
    let own = lab.start("copilot", Some("inherit")).unwrap();
    let default = lab
        .host
        .start(
            request(&lab.work(), None, None, None),
            Path::new(FAKE_CLAUDE),
            None,
        )
        .unwrap();
    assert!(lab.ready(&[&on_connection, &own, &default]));
    assert_eq!(
        refuse_on_connection(&lab.host, &lab.store, &on_connection),
        Err(SIGN_IN_HERE.to_string())
    );
    assert_eq!(refuse_on_connection(&lab.host, &lab.store, &own), Ok(()));
    assert_eq!(
        refuse_on_connection(&lab.host, &lab.store, &default),
        Ok(())
    );
    lab.host.shutdown();

    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for (file, name) in [
        ("agent/acp.rs", "agent_authenticate"),
        ("agents/signin.rs", "agent_sign_in_terminal"),
    ] {
        let text = fs::read_to_string(src.join(file)).unwrap();
        assert!(
            fn_body(&text, name).contains("refuse_on_connection("),
            "{name} asks refuse_on_connection first"
        );
    }
}

#[cfg(not(windows))]
#[test]
fn the_default_is_never_the_kind() {
    let lab = Lab::new();
    lab.agent_connection("agent-fake-codex-1", "codex-acp");
    let req = request(&lab.work(), None, Some("agent-fake-codex-1"), None);
    assert_eq!(
        launch_env(Some(&lab.store), &req),
        Err(OTHER_AGENT.to_string())
    );
    assert_eq!(
        lab.store
            .settings_for_start("agent-fake-codex-1", &lab.helper()),
        Err(OTHER_AGENT.to_string())
    );
    assert_eq!(lab.store.config_dir_for("agent-fake-codex-1"), None);
    assert!(
        lab.store
            .account_roots()
            .iter()
            .all(|(id, _)| id != "agent-fake-codex-1")
    );
    lab.host.shutdown();
}

#[cfg(not(windows))]
#[test]
fn a_bad_fixed_config_refuses_the_run() {
    let lab = Lab::new();
    let folder = lab.agent_connection("agent-fake-codex-1", "codex-acp");
    let fixed = peroun_agents::table::row("codex-acp")
        .unwrap()
        .account
        .unwrap()
        .fixed_config
        .unwrap();
    let file = folder.join(fixed.file);
    let key = fixed.key;
    let req = request(
        &lab.work(),
        Some("codex-acp"),
        Some("agent-fake-codex-1"),
        None,
    );
    for bad in [
        format!("model = \"fake-model\"\n[fake_table]\n{key} = \"keyring\"\n"),
        "profile = \"fake-profile\"\n".to_string(),
        format!("\"{key}\" = \"keyring\"\n"),
    ] {
        fs::write(&file, &bad).unwrap();
        assert_eq!(
            launch_env(Some(&lab.store), &req),
            Err(NOT_SAFE.to_string()),
            "{bad:?}"
        );
        fs::write(&file, &bad).unwrap();
        assert_eq!(
            lab.start("codex-acp", Some("agent-fake-codex-1")),
            Err(NOT_SAFE.to_string()),
            "{bad:?}"
        );
    }

    let outside = lab.root.join("outside.toml");
    fs::write(&outside, "fake = \"outside\"\n").unwrap();
    fs::remove_file(&file).unwrap();
    std::os::unix::fs::symlink(&outside, &file).unwrap();
    assert!(launch_env(Some(&lab.store), &req).is_err(), "a linked file");
    assert!(lab.start("codex-acp", Some("agent-fake-codex-1")).is_err());
    assert_eq!(
        fs::read_to_string(&outside).unwrap(),
        "fake = \"outside\"\n"
    );

    assert!(lab.sent("session/start").is_empty());
    assert!(lab.host.list().is_empty());
    lab.host.shutdown();
}

#[cfg(windows)]
#[test]
fn windows_refuses_the_kind() {
    let lab = Lab::new();
    let work = lab.work();
    for agent in ["codex-acp", "kimi"] {
        let req = request(&work, Some(agent), Some("agent-fake-1"), None);
        assert_eq!(
            launch_env(Some(&lab.store), &req),
            Err(NO_SYSTEM.to_string()),
            "{agent}"
        );
        assert_eq!(
            launch_env(None, &req),
            Err(NO_SYSTEM.to_string()),
            "{agent}"
        );
        assert_eq!(
            lab.start(agent, Some("agent-fake-1")),
            Err(NO_SYSTEM.to_string()),
            "{agent}"
        );
    }
    assert_eq!(
        lab.start("copilot", Some("agent-fake-1")),
        Err(DEFAULT_ONLY.to_string())
    );
    assert!(lab.sent("session/start").is_empty());
    assert!(lab.host.list().is_empty());
    lab.host.shutdown();
}
