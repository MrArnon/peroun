#[path = "helpers/agent_account_lab.rs"]
mod lab;

use std::fs;
use std::path::Path;

use lab::*;
use peroun_lib::agents::agent_account::{
    command_env, connection_env, sign_in_tab_spec, sign_out_with, status_with, tab_env,
    write_fixed_config,
};

const CODEX: &str = "conn-fake-codex";
const KIMI: &str = "conn-fake-kimi";

fn codex_lab() -> Option<Lab> {
    let lab = Lab::new();
    if refused_here(&lab, "codex-acp") {
        return None;
    }
    lab.save(CODEX, "codex-acp").unwrap();
    lab.signed_in_file(CODEX);
    lab.answer("codex", &["login", "status"], CODEX_SIGNED_IN, 0);
    lab.answer("codex", &["logout"], "Successfully logged out\n", 0);
    Some(lab)
}

fn the_folder_is_named(env: &[(String, String)], var: &str, folder: &Path) {
    let seen = value(env, var);
    assert_eq!(seen.len(), 1, "{var}: {seen:?}");
    assert!(same(Path::new(seen[0]), folder), "{var}={}", seen[0]);
}

fn run_gets_the_connection_env(lab: &Lab, run: &Run, agent: &str, folder: &Path) {
    let spec = spec_of(agent);
    let home = run
        .env
        .get(spec.home_var)
        .unwrap_or_else(|| panic!("{} reaches {run:?}", spec.home_var));
    assert!(same(Path::new(home), folder), "{}={home}", spec.home_var);
    for name in seeded_names(spec) {
        assert!(
            run.blank(&name),
            "{name} reached {} {:?}",
            run.program,
            run.args
        );
    }
    assert_eq!(
        run.env.get("PEROUN_FAKE_OWNER").map(String::as_str),
        Some("FAKE-owner-kept"),
        "the owner's other variables pass"
    );
    if agent == "codex-acp" {
        assert_eq!(run.program, "codex", "the companion runs");
        assert!(lab.runs().iter().all(|r| r.program != "codex-acp"));
    }
}

fn tab_gets_the_connection_env(env: &[(String, String)], agent: &str, folder: &Path) {
    let spec = spec_of(agent);
    the_folder_is_named(env, spec.home_var, folder);
    for name in plain_names(spec) {
        assert_eq!(value(env, &name), [""], "{name} is blanked in the tab");
    }
    if agent == "kimi" {
        assert_eq!(value(env, KIMI_PREFIX_SEEDED), [""], "the prefixed name");
    }
}

#[test]
fn every_call_gets_the_connection_env() {
    let Some(lab) = codex_lab() else { return };
    let folder = lab.folder(CODEX);
    let deps = lab.deps("codex-acp", CODEX, true);

    assert_eq!(state_of(&status_with(&deps)), "signedIn");
    let status = lab.wait_run("codex", &["login", "status"]);
    run_gets_the_connection_env(&lab, &status, "codex-acp", &folder);

    let tab = sign_in_tab_spec(&deps);
    assert_eq!(tab.args, ["login", "--device-auth"]);
    tab_gets_the_connection_env(&tab.env, "codex-acp", &folder);

    let answer = sign_out_with(&deps, "Fake codex-acp", &nobody);
    assert_eq!(
        serde_json::to_value(&answer).unwrap()["done"],
        true,
        "{}",
        text_of(&answer)
    );
    let logout = lab.wait_run("codex", &["logout"]);
    run_gets_the_connection_env(&lab, &logout, "codex-acp", &folder);

    lab.save(KIMI, "kimi").unwrap();
    lab.signed_in_file(KIMI);
    lab.answer("kimi", &["provider", "list"], KIMI_SIGNED_IN, 0);
    let kimi = lab.folder(KIMI);
    let deps = lab.deps("kimi", KIMI, true);
    assert_eq!(state_of(&status_with(&deps)), "signedIn");
    let status = lab.wait_run("kimi", &["provider", "list"]);
    run_gets_the_connection_env(&lab, &status, "kimi", &kimi);
    assert!(
        status.blank(KIMI_PREFIX_SEEDED),
        "a prefixed name never passes"
    );
    let tab = sign_in_tab_spec(&deps);
    assert_eq!(tab.args, ["login"]);
    tab_gets_the_connection_env(&tab.env, "kimi", &kimi);

    let spec = spec_of("kimi");
    let env = connection_env(&kimi, spec, &lab.owner_env);
    assert_eq!(
        env.set[0].0, spec.home_var,
        "the folder's variable comes first"
    );
    assert!(same(Path::new(&env.set[0].1), &kimi));
    for name in plain_names(spec) {
        assert!(env.unset.contains(&name), "{name} is unset: {env:?}");
    }
    assert!(env.unset.iter().any(|n| n == KIMI_PREFIX_SEEDED), "{env:?}");
    assert_eq!(env.unset_prefixes, ["KIMI_MODEL_"]);
    assert!(!env.unset.iter().any(|n| n == spec.home_var));

    let mut owner = lab.owner_env.clone();
    owner.push((
        spec.home_var.to_string(),
        "/nonexistent/fake-owner-folder".into(),
    ));
    let run = command_env(&connection_env(&kimi, spec, &owner), &owner);
    the_folder_is_named(&run, spec.home_var, &kimi);
    for name in seeded_names(spec) {
        assert!(value(&run, &name).is_empty(), "{name} is left out of a run");
    }
    assert_eq!(value(&run, "PEROUN_FAKE_OWNER"), ["FAKE-owner-kept"]);

    let tab = tab_env(&env);
    tab_gets_the_connection_env(&tab, "kimi", &kimi);
    assert!(
        value(&tab, "PEROUN_FAKE_OWNER").is_empty(),
        "only the connection's variables"
    );
}

#[test]
fn nested_session_variables_never_pass() {
    let Some(mut lab) = codex_lab() else { return };
    for name in peroun_paths::NESTED_SESSION_VARS {
        lab.owner_env.push((name.to_string(), "1".to_string()));
    }
    let folder = lab.folder(CODEX);
    let deps = lab.deps("codex-acp", CODEX, true);
    let env = connection_env(&folder, deps.spec, &lab.owner_env);
    let run = command_env(&env, &lab.owner_env);

    let _ = status_with(&deps);
    let _ = sign_out_with(&deps, "Fake codex-acp", &nobody);
    let runs = [
        lab.wait_run("codex", &["login", "status"]),
        lab.wait_run("codex", &["logout"]),
    ];
    for name in peroun_paths::NESTED_SESSION_VARS {
        assert!(value(&run, name).is_empty(), "{name} in command_env");
        for seen in &runs {
            assert!(
                !seen.env.contains_key(&name.to_string()),
                "{name} reached {:?}",
                seen.args
            );
        }
    }
}

fn has_the_key(text: &str) -> bool {
    text.lines().any(|l| l == KEY_LINE)
}

#[test]
fn the_fixed_config_is_written_first() {
    let Some(lab) = codex_lab() else { return };
    let folder = lab.folder(CODEX);
    let deps = lab.deps("codex-acp", CODEX, true);
    let config = folder.join(CONFIG);
    assert!(!config.exists(), "saving writes no config");

    let _ = status_with(&deps);
    let status = lab.wait_run("codex", &["login", "status"]);
    assert!(
        status.config.as_deref().is_some_and(has_the_key),
        "the status run found {:?}",
        status.config
    );

    fs::remove_file(&config).unwrap();
    let tab = sign_in_tab_spec(&deps);
    assert_eq!(tab.args, ["login", "--device-auth"]);
    assert!(
        lab.config_text(CODEX).as_deref().is_some_and(has_the_key),
        "before the tab"
    );

    fs::remove_file(&config).unwrap();
    let _ = sign_out_with(&deps, "Fake codex-acp", &nobody);
    let logout = lab.wait_run("codex", &["logout"]);
    assert!(
        logout.config.as_deref().is_some_and(has_the_key),
        "the sign-out run found {:?}",
        logout.config
    );

    fs::remove_file(&config).unwrap();
    assert_eq!(write_fixed_config(&folder, deps.spec), Ok(()));
    assert_eq!(
        lab.config_text(CODEX).as_deref(),
        Some(&*format!("{KEY_LINE}\n"))
    );

    lab.save(KIMI, "kimi").unwrap();
    let kimi = lab.folder(KIMI);
    assert_eq!(write_fixed_config(&kimi, spec_of("kimi")), Ok(()));
    assert_eq!(
        fs::read_dir(&kimi).unwrap().count(),
        0,
        "kimi has no fixed config"
    );
}

#[cfg(unix)]
#[test]
fn a_linked_config_is_refused() {
    let Some(lab) = codex_lab() else { return };
    let folder = lab.folder(CODEX);
    let elsewhere = lab.root.path().join("elsewhere.toml");
    let kept = "model = \"fake-model\"\n";
    fs::write(&elsewhere, kept).unwrap();
    std::os::unix::fs::symlink(&elsewhere, folder.join(CONFIG)).unwrap();
    let deps = lab.deps("codex-acp", CODEX, true);

    let refused = write_fixed_config(&folder, deps.spec);
    assert!(
        refused.as_ref().is_err_and(|e| !e.is_empty()),
        "{refused:?}"
    );
    assert_ne!(state_of(&status_with(&deps)), "signedIn");
    let out = sign_out_with(&deps, "Fake codex-acp", &nobody);
    assert_eq!(
        serde_json::to_value(&out).unwrap()["done"],
        false,
        "{}",
        text_of(&out)
    );
    assert!(lab.runs().is_empty(), "nothing runs: {:?}", lab.runs());
    assert_eq!(
        fs::read_to_string(&elsewhere).unwrap(),
        kept,
        "its target is left alone"
    );
}

const TABLE: &str = "[projects.\"/tmp/fake-project\"]\ntrust_level = \"trusted\"\n";

#[test]
fn only_the_key_changes() {
    let Some(lab) = codex_lab() else { return };
    let folder = lab.folder(CODEX);
    let spec = spec_of("codex-acp");
    let write = |text: &str| {
        fs::write(folder.join(CONFIG), text).unwrap();
        assert_eq!(write_fixed_config(&folder, spec), Ok(()), "{text:?}");
        lab.config_text(CODEX).unwrap()
    };

    let root = format!("model = \"fake-model\"\n# a fake comment\n\n{TABLE}");
    assert_eq!(write(&root), format!("{KEY_LINE}\n{root}"), "put first");
    assert_eq!(
        write(TABLE),
        format!("{KEY_LINE}\n{TABLE}"),
        "before the first table"
    );

    for old in [
        "cli_auth_credentials_store = \"keyring\"",
        "cli_auth_credentials_store=\"auto\"",
        KEY_LINE,
    ] {
        let before = format!("model = \"fake-model\"\n{old}\nsandbox = \"fake\"\n{TABLE}");
        let after = format!("model = \"fake-model\"\n{KEY_LINE}\nsandbox = \"fake\"\n{TABLE}");
        assert_eq!(write(&before), after, "{old} is replaced where it stands");
    }

    let deps = lab.deps("codex-acp", CODEX, true);
    fs::write(folder.join(CONFIG), &root).unwrap();
    let _ = status_with(&deps);
    assert_eq!(
        lab.wait_run("codex", &["login", "status"]).config,
        Some(format!("{KEY_LINE}\n{root}")),
        "the run sees the file with only the key added"
    );
}

#[cfg(unix)]
#[test]
fn the_config_is_private() {
    use std::os::unix::fs::PermissionsExt;
    let Some(lab) = codex_lab() else { return };
    let folder = lab.folder(CODEX);
    let spec = spec_of("codex-acp");
    let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;

    assert_eq!(write_fixed_config(&folder, spec), Ok(()));
    assert_eq!(mode(&folder.join(CONFIG)), 0o600, "a new file");
    assert_eq!(mode(&folder), 0o700, "the folder");

    fs::set_permissions(folder.join(CONFIG), fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(write_fixed_config(&folder, spec), Ok(()));
    assert_eq!(mode(&folder.join(CONFIG)), 0o600, "a file left readable");
}

// Each file's shape could let the key or a profile decide the store elsewhere.
const UNSAFE_FILES: [(&str, &str); 8] = [
    (
        "a quoted key",
        "\"cli_auth_credentials_store\" = \"keyring\"\n",
    ),
    (
        "a dotted key",
        "features.cli_auth_credentials_store = \"keyring\"\n",
    ),
    (
        "the key in a table",
        "[fake]\ncli_auth_credentials_store = \"keyring\"\n",
    ),
    ("a root profile", "profile = \"fake-profile\"\n"),
    ("a quoted root profile", "\"profile\" = \"fake-profile\"\n"),
    (
        "a multi-line string before the first header",
        "notes = \"\"\"\n[fake]\n\"\"\"\n",
    ),
    (
        "an indented profiles header",
        "  [profiles.fake]\ncli_auth_credentials_store = \"keyring\"\n",
    ),
    (
        "a root key with an escape",
        "\"cli_auth_credentials_\\u0073tore\" = \"keyring\"\n",
    ),
];

#[test]
fn a_quoted_or_profiled_key_is_refused() {
    let Some(lab) = codex_lab() else { return };
    let folder = lab.folder(CODEX);
    let deps = lab.deps("codex-acp", CODEX, true);
    for (what, text) in UNSAFE_FILES {
        fs::write(folder.join(CONFIG), text).unwrap();
        assert_eq!(
            write_fixed_config(&folder, deps.spec),
            Err(UNSAFE.to_string()),
            "{what}: {text:?}"
        );
        fs::write(folder.join(CONFIG), text).unwrap();
        let status = status_with(&deps);
        assert_ne!(
            state_of(&status),
            "signedIn",
            "{what}: {}",
            text_of(&status)
        );
        fs::write(folder.join(CONFIG), text).unwrap();
        let _ = sign_out_with(&deps, "Fake codex-acp", &nobody);
        fs::write(folder.join(CONFIG), text).unwrap();
        let _ = sign_in_tab_spec(&deps);
        assert!(
            lab.runs().is_empty(),
            "{what}: nothing runs: {:?}",
            lab.runs()
        );
    }

    fs::write(folder.join(CONFIG), format!("model = \"fake\"\n{TABLE}")).unwrap();
    assert_eq!(
        write_fixed_config(&folder, deps.spec),
        Ok(()),
        "a plain file passes"
    );
}
