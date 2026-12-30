#[path = "helpers/account_harness.rs"]
mod harness;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, mpsc};
use std::time::Duration;

use harness::*;
use peroun_edit::files::{FileError, Trash};
use peroun_lib::agents::account::{delete_unsigned_with, delete_with, run_env_with, status_with};
use peroun_lib::{
    AccountSignIn, AppState, ListQuery, Profile, ProfileKind, ProfileStore, list_sessions,
};
use peroun_secrets::MemoryStore;
use serde_json::{Value, json};

// The isolation policy's names, as profiles_safety.rs lists them.
const CREDENTIALS: [&str; 32] = [
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_CUSTOM_HEADERS",
    "ANTHROPIC_FOUNDRY_API_KEY",
    "ANTHROPIC_FOUNDRY_AUTH_TOKEN",
    "ANTHROPIC_AWS_API_KEY",
    "AWS_BEARER_TOKEN_BEDROCK",
    "ANTHROPIC_IDENTITY_TOKEN",
    "ANTHROPIC_IDENTITY_TOKEN_FILE",
    "ANTHROPIC_FEDERATION_RULE_ID",
    "ANTHROPIC_ORGANIZATION_ID",
    "ANTHROPIC_WORKSPACE_ID",
    "ANTHROPIC_SERVICE_ACCOUNT_ID",
    "ANTHROPIC_SCOPE",
    "ANTHROPIC_PROFILE",
    "CLAUDE_CODE_OAUTH_TOKEN",
    "CLAUDE_CODE_OAUTH_REFRESH_TOKEN",
    "CLAUDE_CODE_OAUTH_TOKEN_FILE_DESCRIPTOR",
    "CLAUDE_CODE_SESSIONS_OAUTH_TOKEN",
    "CLAUDE_CODE_SESSION_ACCESS_TOKEN",
    "CLAUDE_CODE_SESSION_IDENTITY_TOKEN",
    "CLAUDE_CODE_API_KEY_FILE_DESCRIPTOR",
    "CLAUDE_CODE_GATEWAY_TOKEN_FILE_DESCRIPTOR",
    "CLAUDE_CODE_WEBSOCKET_AUTH_FILE_DESCRIPTOR",
    "CLAUDE_CODE_HFI_BEARER_TOKEN",
    "CLAUDE_CODE_HOST_CREDS_FILE",
    "CLAUDE_CODE_HOST_GATEWAY_KEY_HELPER",
    "CLAUDE_CODE_HOST_AUTH_ENV_VAR",
    "CLAUDE_CODE_CLIENT_CERT",
    "CLAUDE_CODE_CLIENT_KEY",
    "CLAUDE_CODE_CLIENT_KEY_PASSPHRASE",
    "CLAUDE_CODE_MARL_SORREL",
];

const SWITCHES: [&str; 9] = [
    "CLAUDE_CODE_USE_BEDROCK",
    "CLAUDE_CODE_USE_VERTEX",
    "CLAUDE_CODE_USE_FOUNDRY",
    "CLAUDE_CODE_USE_ANTHROPIC_AWS",
    "CLAUDE_CODE_USE_ANTHROPIC_GOOGLE_CLOUD",
    "CLAUDE_CODE_USE_MANTLE",
    "CLAUDE_CODE_USE_GATEWAY",
    "CLAUDE_CODE_USE_GATEWAY_AUTH",
    "CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST",
];

const ENDPOINTS: [&str; 10] = [
    "_CLAUDE_CODE_ASSUME_FIRST_PARTY_BASE_URL",
    "CLAUDE_CODE_HOST_GATEWAY",
    "ANTHROPIC_UNIX_SOCKET",
    "CLAUDE_CODE_RUNNER_MODEL_SOCKET",
    "ANTHROPIC_BEDROCK_BASE_URL",
    "ANTHROPIC_VERTEX_BASE_URL",
    "ANTHROPIC_FOUNDRY_BASE_URL",
    "ANTHROPIC_AWS_BASE_URL",
    "ANTHROPIC_GOOGLE_CLOUD_BASE_URL",
    "ANTHROPIC_BEDROCK_MANTLE_BASE_URL",
];

fn isolated_names() -> impl Iterator<Item = &'static str> {
    CREDENTIALS.into_iter().chain(SWITCHES).chain(ENDPOINTS)
}

fn app_dir(lab: &Lab) -> PathBuf {
    let app = lab.root.path().join("app");
    fs::create_dir_all(&app).unwrap();
    app
}

fn store_in(app: &Path) -> ProfileStore {
    ProfileStore::new(&app.join("profiles.json"), Box::new(MemoryStore::new()))
}

fn account(id: &str, sign_in: AccountSignIn) -> Profile {
    Profile {
        id: id.into(),
        name: "Fake account".into(),
        kind: ProfileKind::Account { sign_in },
        models: None,
        default_model: None,
        has_secret: false,
    }
}

fn gateway(id: &str) -> Profile {
    Profile {
        id: id.into(),
        name: "Fake gateway".into(),
        kind: ProfileKind::Gateway {
            base_url: "https://gateway.example.invalid/v1".into(),
        },
        models: None,
        default_model: None,
        has_secret: false,
    }
}

fn helper(dir: &Path) -> PathBuf {
    let h = dir.join("peroun-key");
    fs::write(&h, "").unwrap();
    h
}

fn same(a: &Path, b: &Path) -> bool {
    fs::canonicalize(a).ok().is_some() && fs::canonicalize(a).ok() == fs::canonicalize(b).ok()
}

fn value<'a>(env: &'a [(String, String)], name: &str) -> Vec<&'a str> {
    env.iter()
        .filter(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
        .collect()
}

fn unset_or_blank(env: &[(String, String)], name: &str) -> bool {
    value(env, name).iter().all(|v| v.is_empty())
}

fn saved_account(lab: &Lab, id: &str) -> (ProfileStore, PathBuf) {
    let store = store_in(&app_dir(lab));
    store
        .save(account(id, AccountSignIn::Subscription), None)
        .unwrap();
    let folder = store
        .config_dir_for(id)
        .expect("an account connection has its folder");
    (store, folder)
}

#[test]
fn an_account_folder_is_private_and_empty() {
    let lab = Lab::new();
    let app = app_dir(&lab);
    let (store, folder) = saved_account(&lab, "acct-fake-1");
    assert!(folder.is_dir(), "made at first use");
    assert!(
        same(&folder, &app.join("accounts").join("acct-fake-1")),
        "{folder:?}"
    );
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 0, "it starts empty");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&folder).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700, "{mode:o}");
    }
    assert_eq!(store.config_dir_for("acct-fake-1"), Some(folder.clone()));

    store
        .save(gateway("g-fake-1"), Some("FAKE_KEY_sample_0000".into()))
        .unwrap();
    for id in ["inherit", "g-fake-1", "acct-fake-unknown"] {
        assert_eq!(store.config_dir_for(id), None, "{id}");
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let elsewhere = lab.root.path().join("elsewhere");
        fs::create_dir_all(&elsewhere).unwrap();
        fs::set_permissions(&elsewhere, fs::Permissions::from_mode(0o755)).unwrap();
        std::os::unix::fs::symlink(&elsewhere, app.join("accounts").join("acct-fake-2")).unwrap();
        let saved = store.save(account("acct-fake-2", AccountSignIn::Organization), None);
        if saved.is_ok() {
            assert_eq!(
                store.config_dir_for("acct-fake-2"),
                None,
                "a link is refused"
            );
        }
        assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 0);
        let mode = fs::metadata(&elsewhere).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o755, "the link's target is left alone");
    }
}

// The owner's environment with every kind of routing and credential the account must not see.
fn owner_env_routed(lab: &Lab) -> Vec<(String, String)> {
    let mut env = lab.owner_env();
    let owner = lab.owner_config().display().to_string();
    for (k, v) in [
        ("ANTHROPIC_API_KEY", "FAKE_KEY_sample_0000"),
        ("ANTHROPIC_AUTH_TOKEN", "FAKE_TOKEN_sample_0000"),
        ("ANTHROPIC_CUSTOM_HEADERS", "X-Fake-Header: fake"),
        ("ANTHROPIC_BASE_URL", "https://gateway.example.invalid/v1"),
        ("CLAUDE_CODE_USE_BEDROCK", "1"),
        ("CLAUDE_CODE_OAUTH_TOKEN", "FAKE_OAUTH_sample_0000"),
        (
            "ANTHROPIC_BEDROCK_BASE_URL",
            "https://bedrock.example.invalid",
        ),
        ("CLAUDE_SECURESTORAGE_CONFIG_DIR", owner.as_str()),
    ] {
        env.push((k.to_string(), v.to_string()));
    }
    for name in peroun_paths::NESTED_SESSION_VARS {
        env.push((name.to_string(), "1".to_string()));
    }
    env
}

#[test]
fn account_runs_get_their_folder_and_blanks() {
    let lab = Lab::new();
    let (store, folder) = saved_account(&lab, "acct-fake-1");
    fs::write(
        lab.owner_config().join("settings.json"),
        json!({
            "env": { "ANTHROPIC_BASE_URL": "https://gateway.example.invalid/v1" },
            "apiKeyHelper": "/fake/bin/key-helper"
        })
        .to_string(),
    )
    .unwrap();
    let owner = owner_env_routed(&lab);

    let env = run_env_with(&store, "acct-fake-1", &owner).unwrap();
    let dirs = value(&env, "CLAUDE_CONFIG_DIR");
    assert_eq!(dirs.len(), 1, "{dirs:?}");
    assert!(same(Path::new(dirs[0]), &folder), "{dirs:?}");
    for name in isolated_names().chain(["ANTHROPIC_BASE_URL"]) {
        assert!(
            unset_or_blank(&env, name),
            "{name} reaches the account's runs"
        );
    }
    assert!(
        value(&env, "CLAUDE_SECURESTORAGE_CONFIG_DIR")
            .iter()
            .all(|v| same(Path::new(v), &folder)),
        "the owner's secure storage folder reaches the account's runs"
    );
    for name in peroun_paths::NESTED_SESSION_VARS {
        assert!(value(&env, name).is_empty(), "{name}");
    }
    assert_eq!(value(&env, "PEROUN_FAKE_LOGIN_DIR").len(), 1);

    lab.status_default();
    let parts = lab.parts(env, ruled_version(), Clock::real());
    let status = status_json(&status_with(&parts.deps()));
    assert_eq!(status["state"], "signedOut", "{status}");
    let run = lab.runs_of(&["auth", "status"]).pop().unwrap();
    let seen = run
        .env
        .get("CLAUDE_CONFIG_DIR")
        .expect("the program gets its folder");
    assert!(
        same(Path::new(seen), &folder),
        "the program ran with {seen}"
    );
    if let Some(secure) = run.env.get("CLAUDE_SECURESTORAGE_CONFIG_DIR") {
        assert!(same(Path::new(secure), &folder), "{secure}");
    }
    for name in isolated_names().chain(["ANTHROPIC_BASE_URL"]) {
        assert!(
            run.env.get(name).is_none_or(|v| v.is_empty()),
            "{name} reached the program"
        );
    }
    assert_eq!(
        fs::read_dir(&folder).unwrap().count(),
        0,
        "nothing of the owner's folder is copied in"
    );

    let inherit = run_env_with(&store, "inherit", &owner).unwrap();
    assert_eq!(
        value(&inherit, "ANTHROPIC_API_KEY"),
        ["FAKE_KEY_sample_0000"]
    );
    let owner_dir = lab.owner_config().display().to_string();
    assert_eq!(value(&inherit, "CLAUDE_CONFIG_DIR"), [owner_dir.as_str()]);
    for name in peroun_paths::NESTED_SESSION_VARS {
        assert!(value(&inherit, name).is_empty(), "{name}");
    }

    let settings = store
        .settings_for_start("acct-fake-1", &helper(lab.root.path()))
        .unwrap()
        .expect("an account connection starts with the isolation settings");
    for name in isolated_names() {
        assert_eq!(settings["env"][name], "", "{name}");
    }
    assert_eq!(settings["customHeadersHelper"], "");
    assert!(settings.get("apiKeyHelper").is_none(), "{settings}");
    let keys: Vec<&String> = settings.as_object().unwrap().keys().collect();
    assert!(
        keys.iter()
            .all(|k| *k == "env" || *k == "customHeadersHelper"),
        "{settings}"
    );
    for (name, v) in settings["env"].as_object().unwrap() {
        let allowed = v == "" || (name == "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC" && v == "1");
        assert!(allowed, "{name}={v}: nothing but the isolation policy");
    }
}

// Moves what it is given into its own folder, noting how many logouts had run by then.
struct FakeTrash {
    dir: PathBuf,
    runs: PathBuf,
    calls: Mutex<Vec<(PathBuf, usize)>>,
}

impl FakeTrash {
    fn new(lab: &Lab) -> FakeTrash {
        let dir = lab.root.path().join("fake-trash");
        fs::create_dir_all(&dir).unwrap();
        FakeTrash {
            dir,
            runs: lab.ctl.join("runs"),
            calls: Mutex::new(Vec::new()),
        }
    }

    fn calls(&self) -> Vec<(PathBuf, usize)> {
        self.calls.lock().unwrap().clone()
    }
}

impl Trash for FakeTrash {
    fn delete(&self, path: &Path) -> Result<(), FileError> {
        let logouts = fs::read_dir(&self.runs)
            .unwrap()
            .filter(|e| {
                let text = fs::read_to_string(e.as_ref().unwrap().path()).unwrap_or_default();
                text.contains("arg auth\narg logout\n")
            })
            .count();
        let n = self.calls.lock().unwrap().len();
        fs::rename(path, self.dir.join(format!("{n:02}-trashed"))).map_err(|_| FileError::Io)?;
        self.calls
            .lock()
            .unwrap()
            .push((path.to_path_buf(), logouts));
        Ok(())
    }
}

#[test]
fn deleting_signs_out_then_trashes() {
    let lab = Lab::new();
    let (store, folder) = saved_account(&lab, "acct-fake-1");
    lab.sign_in(&folder);
    let env = run_env_with(&store, "acct-fake-1", &lab.owner_env()).unwrap();
    let parts = lab.parts(env, ruled_version(), Clock::real());
    let deps = parts.deps();
    let trash = FakeTrash::new(&lab);
    let listed = |store: &ProfileStore| store.list().unwrap().iter().any(|p| p.id == "acct-fake-1");

    parts.consent.set(false);
    assert_eq!(delete_with(&store, "acct-fake-1", &deps, &trash), Ok(false));
    assert!(!parts.consent.asked().is_empty(), "deleting asks first");
    assert!(
        lab.runs_of(&["auth", "logout"]).is_empty(),
        "Cancel signs nothing out"
    );
    assert!(trash.calls().is_empty());
    assert!(folder.join(".credentials.json").is_file());
    assert!(listed(&store));

    parts.consent.set(true);
    lab.logout_exit(1);
    let failed = delete_with(&store, "acct-fake-1", &deps, &trash);
    assert!(failed.as_ref().is_err_and(|e| !e.is_empty()), "{failed:?}");
    assert_eq!(lab.runs_of(&["auth", "logout"]).len(), 1);
    assert!(
        trash.calls().is_empty(),
        "a failed sign-out keeps the folder"
    );
    assert!(folder.join(".credentials.json").is_file());

    lab.logout_exit(0);
    assert_eq!(delete_with(&store, "acct-fake-1", &deps, &trash), Ok(true));
    let logouts = lab.runs_of(&["auth", "logout"]);
    assert_eq!(logouts.len(), 2);
    let is_folder =
        |p: &Path| p == folder || p.ends_with(Path::new("accounts").join("acct-fake-1"));
    let seen = logouts[1].env.get("CLAUDE_CONFIG_DIR").unwrap();
    assert!(is_folder(Path::new(seen)), "the logout ran with {seen}");
    let calls = trash.calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0].1, 2, "the sign-out ran before the Trash");
    assert!(is_folder(&calls[0].0), "{calls:?}");
    assert!(!folder.exists());
    assert!(!listed(&store), "the connection is gone");
    assert_eq!(store.config_dir_for("acct-fake-1"), None);
}

const UNRULED: &str = "9.9.9 (fake unruled build)";

fn listed(store: &ProfileStore, id: &str) -> bool {
    store.list().unwrap().iter().any(|p| p.id == id)
}

#[test]
fn an_unruled_version_signs_out_then_deletes() {
    let lab = Lab::new();
    let (store, folder) = saved_account(&lab, "acct-fake-1");
    lab.sign_in(&folder);
    let env = run_env_with(&store, "acct-fake-1", &lab.owner_env()).unwrap();
    let parts = lab.parts(env, UNRULED, Clock::real());
    let deps = parts.deps();
    let trash = FakeTrash::new(&lab);

    lab.logout_exit(0);
    assert_eq!(delete_with(&store, "acct-fake-1", &deps, &trash), Ok(true));
    let logouts = lab.runs_of(&["auth", "logout"]);
    assert_eq!(logouts.len(), 1);
    let seen = logouts[0].env.get("CLAUDE_CONFIG_DIR").unwrap();
    assert!(
        same(Path::new(seen), &folder) || seen.ends_with("acct-fake-1"),
        "{seen}"
    );
    assert_eq!(
        parts.consent.asked().len(),
        1,
        "a sign-out that worked asks once"
    );
    let calls = trash.calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0].1, 1, "the sign-out ran before the Trash");
    assert!(!folder.exists());
    assert!(!listed(&store, "acct-fake-1"));
}

#[test]
fn an_unruled_sign_out_that_fails_asks_before_the_folder_goes() {
    let lab = Lab::new();
    let (store, folder) = saved_account(&lab, "acct-fake-1");
    lab.sign_in(&folder);
    let env = run_env_with(&store, "acct-fake-1", &lab.owner_env()).unwrap();
    let parts = lab.parts(env, UNRULED, Clock::real());
    let deps = parts.deps();
    let trash = FakeTrash::new(&lab);

    lab.logout_exit(1);
    assert_eq!(delete_with(&store, "acct-fake-1", &deps, &trash), Ok(true));
    assert_eq!(lab.runs_of(&["auth", "logout"]).len(), 1);
    let asked = parts.consent.asked();
    assert_eq!(asked.len(), 2, "{asked:?}");
    let (title, text) = &asked[1];
    assert!(title.contains("without signing out"), "{title}");
    assert!(
        text.contains("code 1"),
        "the question names what happened: {text}"
    );
    assert_eq!(trash.calls().len(), 1);
    assert!(!folder.exists());
    assert!(!listed(&store, "acct-fake-1"));
}

#[test]
fn a_ruled_sign_out_that_fails_names_what_happened() {
    let lab = Lab::new();
    let (store, folder) = saved_account(&lab, "acct-fake-1");
    lab.sign_in(&folder);
    let env = run_env_with(&store, "acct-fake-1", &lab.owner_env()).unwrap();
    let parts = lab.parts(env, ruled_version(), Clock::real());
    let trash = FakeTrash::new(&lab);

    lab.logout_exit(3);
    let failed = delete_with(&store, "acct-fake-1", &parts.deps(), &trash).unwrap_err();
    assert!(
        failed.contains("code 3") && failed.contains("kept"),
        "{failed}"
    );
    assert!(trash.calls().is_empty());
    assert!(folder.join(".credentials.json").is_file());
    assert!(listed(&store, "acct-fake-1"));
}

#[test]
fn a_connection_no_sign_out_can_run_for_is_deleted_after_two_questions() {
    let lab = Lab::new();
    let (store, folder) = saved_account(&lab, "acct-fake-1");
    lab.sign_in(&folder);
    let trash = FakeTrash::new(&lab);
    let why = "the agent program was not found";

    let cancel = RecordingConsent::answering(false);
    let kept = delete_unsigned_with(&store, "acct-fake-1", why, &cancel, &trash);
    assert_eq!(kept, Ok(false));
    assert!(trash.calls().is_empty());
    assert!(folder.join(".credentials.json").is_file());
    assert!(listed(&store, "acct-fake-1"));

    let yes = RecordingConsent::answering(true);
    let done = delete_unsigned_with(&store, "acct-fake-1", why, &yes, &trash);
    assert_eq!(done, Ok(true));
    let asked = yes.asked();
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert!(asked[1].1.contains(why), "{asked:?}");
    assert!(lab.runs().is_empty(), "no program runs");
    assert_eq!(trash.calls().len(), 1);
    assert!(!folder.exists());
    assert!(!listed(&store, "acct-fake-1"));
    assert_eq!(
        delete_unsigned_with(&store, "acct-fake-1", why, &yes, &trash),
        Err("Unknown profile".to_string())
    );
}

struct BrokenTrash;

impl Trash for BrokenTrash {
    fn delete(&self, _path: &Path) -> Result<(), FileError> {
        Err(FileError::Io)
    }
}

#[test]
fn only_an_account_is_deleted_and_a_failed_trash_keeps_it() {
    const NOT_ACCOUNT: &str = "Not an account connection";
    let lab = Lab::new();
    let (store, folder) = saved_account(&lab, "acct-fake-1");
    lab.sign_in(&folder);
    store.save(gateway("gw-fake-1"), None).unwrap();
    let yes = RecordingConsent::answering(true);
    let why = "the agent program was not found";

    assert_eq!(
        run_env_with(&store, "gw-fake-1", &lab.owner_env()),
        Err(NOT_ACCOUNT.to_string())
    );
    assert_eq!(
        delete_unsigned_with(&store, "gw-fake-1", why, &yes, &BrokenTrash),
        Err(NOT_ACCOUNT.to_string())
    );
    assert!(yes.asked().is_empty(), "{:?}", yes.asked());
    assert!(listed(&store, "gw-fake-1"));

    assert_eq!(
        delete_unsigned_with(&store, "acct-fake-1", why, &yes, &BrokenTrash),
        Err("Could not move the folder of Fake account to the Trash".to_string())
    );
    assert_eq!(yes.asked().len(), 2);
    assert!(folder.join(".credentials.json").is_file());
    assert!(listed(&store, "acct-fake-1"));
}

#[cfg(unix)]
#[test]
fn a_refused_folder_link_goes_to_the_trash_as_the_link() {
    let lab = Lab::new();
    let app = app_dir(&lab);
    let store = store_in(&app);
    let elsewhere = lab.root.path().join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    fs::write(elsewhere.join("kept.txt"), "fake").unwrap();
    store
        .save(account("acct-fake-1", AccountSignIn::Subscription), None)
        .unwrap();
    let link = app.join("accounts").join("acct-fake-1");
    if link.exists() {
        fs::remove_dir(&link).unwrap();
    }
    std::os::unix::fs::symlink(&elsewhere, &link).unwrap();
    assert_eq!(store.config_dir_for("acct-fake-1"), None);
    let trash = FakeTrash::new(&lab);
    let yes = RecordingConsent::answering(true);
    let why = "its folder cannot be used";
    assert_eq!(
        delete_unsigned_with(&store, "acct-fake-1", why, &yes, &trash),
        Ok(true)
    );
    assert_eq!(trash.calls().len(), 1);
    assert!(fs::symlink_metadata(&link).is_err(), "the link went");
    assert!(
        elsewhere.join("kept.txt").is_file(),
        "its target is left alone"
    );
    assert!(!listed(&store, "acct-fake-1"));
}

fn write_session(projects: &Path, id: &str) {
    let proj = projects.join("-tmp-fake-proj");
    fs::create_dir_all(&proj).unwrap();
    let content = format!(
        "{{\"type\":\"user\",\"sessionId\":\"{id}\",\"timestamp\":\"2026-03-01T10:00:00.000Z\",\"cwd\":\"/tmp/fake-proj\",\"message\":{{\"role\":\"user\",\"content\":\"fake prompt\"}}}}\n\
         {{\"type\":\"ai-title\",\"sessionId\":\"{id}\",\"aiTitle\":\"Fake {id}\"}}\n"
    );
    fs::write(proj.join(format!("{id}.jsonl")), content).unwrap();
}

#[test]
fn account_sessions_are_indexed_with_their_connection() {
    let lab = Lab::new();
    let (store, folder) = saved_account(&lab, "acct-fake-1");
    store
        .save(gateway("g-fake-1"), Some("FAKE_KEY_sample_0000".into()))
        .unwrap();
    let roots = store.account_roots();
    assert_eq!(roots.len(), 1, "{roots:?}");
    assert_eq!(roots[0].0, "acct-fake-1");
    assert!(
        roots[0].1 == folder.join("projects")
            || roots[0]
                .1
                .ends_with(Path::new("acct-fake-1").join("projects")),
        "{roots:?}"
    );

    let own = lab.owner_config().join("projects");
    write_session(&own, "s-own-1");
    write_session(&roots[0].1, "s-account-1");
    let mut all = vec![("inherit".to_string(), own)];
    all.extend(roots);
    let state = AppState::new(&lab.root.path().join("index.db"), &all).unwrap();
    let (tx, rx) = mpsc::channel();
    state.start_background(move |r| {
        let _ = tx.send(r);
    });
    rx.recv_timeout(Duration::from_secs(20)).unwrap();
    let rows = list_sessions(
        &state,
        ListQuery {
            repo: None,
            limit: 100,
            offset: 0,
            agent: None,
        },
    )
    .unwrap();
    let mut seen: Vec<(String, String)> = rows
        .iter()
        .map(|row| {
            let json = serde_json::to_value(row).unwrap();
            (
                row.id.clone(),
                json["connection"].as_str().unwrap_or("").to_string(),
            )
        })
        .collect();
    seen.sort();
    assert_eq!(
        seen,
        [
            ("s-account-1".to_string(), "acct-fake-1".to_string()),
            ("s-own-1".to_string(), "inherit".to_string()),
        ]
    );
}

#[test]
fn macos_refuses_the_kind_when_the_keychain_is_shared() {
    // The ruling found the keychain entry named per folder, so the kind is offered on every system.
    let lab = Lab::new();
    let store = store_in(&app_dir(&lab));
    let ids = ["acct-fake-1", "acct-fake-2"];
    let sign_in = |id: &str| {
        if id == ids[0] {
            AccountSignIn::Subscription
        } else {
            AccountSignIn::Organization
        }
    };
    for id in ids {
        let saved = store.save(account(id, sign_in(id)), None);
        assert_eq!(saved.err().as_deref(), None, "{id}");
    }
    let listed = store.list().unwrap();
    for id in ids {
        let kind = &listed.iter().find(|p| p.id == id).unwrap().kind;
        assert_eq!(
            *kind,
            ProfileKind::Account {
                sign_in: sign_in(id)
            }
        );
    }
    let folders: Vec<PathBuf> = ids
        .iter()
        .map(|id| store.config_dir_for(id).unwrap())
        .collect();
    assert_ne!(
        folders[0], folders[1],
        "each has its own folder, so its own keychain entry"
    );
    for (id, folder) in ids.iter().zip(&folders) {
        let env = run_env_with(&store, id, &lab.owner_env()).unwrap();
        let dirs = value(&env, "CLAUDE_CONFIG_DIR");
        assert!(
            dirs.len() == 1 && same(Path::new(dirs[0]), folder),
            "{id}: {dirs:?}"
        );
    }
}

fn stored_default(app: &Path) -> Value {
    let file: Value =
        serde_json::from_str(&fs::read_to_string(app.join("profiles.json")).unwrap()).unwrap();
    file.get("defaultId").cloned().unwrap_or(Value::Null)
}

#[test]
fn the_default_is_stored_and_survives() {
    let lab = Lab::new();
    let app = app_dir(&lab);
    let store = store_in(&app);
    assert_eq!(store.default_id(), "inherit", "absent: Use my settings");

    store
        .save(gateway("g-fake-1"), Some("FAKE_KEY_sample_0000".into()))
        .unwrap();
    store
        .save(account("acct-fake-1", AccountSignIn::Subscription), None)
        .unwrap();
    assert_eq!(store.default_id(), "inherit");
    assert_eq!(stored_default(&app), Value::Null);

    store.set_default_id("g-fake-1").unwrap();
    assert_eq!(store.default_id(), "g-fake-1");
    assert_eq!(stored_default(&app), json!("g-fake-1"));
    assert_eq!(
        store_in(&app).default_id(),
        "g-fake-1",
        "it survives a restart"
    );

    store
        .save(gateway("g-fake-2"), Some("FAKE_KEY_sample_0001".into()))
        .unwrap();
    assert_eq!(stored_default(&app), json!("g-fake-1"), "saving keeps it");
    assert!(store.list().unwrap().iter().any(|p| p.id == "g-fake-2"));

    store.set_default_id("acct-fake-1").unwrap();
    assert_eq!(store_in(&app).default_id(), "acct-fake-1");
    store.set_default_id("g-fake-1").unwrap();

    store.delete("g-fake-1").unwrap();
    assert_eq!(store.default_id(), "inherit", "its connection is gone");
    assert_eq!(store_in(&app).default_id(), "inherit");

    store.set_default_id("inherit").unwrap();
    assert_eq!(store_in(&app).default_id(), "inherit");
}

#[test]
fn the_first_sign_in_becomes_the_default() {
    let lab = Lab::new();
    let app = app_dir(&lab);
    let store = store_in(&app);
    for id in ["acct-fake-1", "acct-fake-2"] {
        store
            .save(account(id, AccountSignIn::Subscription), None)
            .unwrap();
    }
    store.default_on_sign_in("acct-fake-1").unwrap();
    assert_eq!(store.default_id(), "acct-fake-1");
    assert_eq!(stored_default(&app), json!("acct-fake-1"));
    store.default_on_sign_in("acct-fake-2").unwrap();
    assert_eq!(
        store.default_id(),
        "acct-fake-1",
        "a second sign-in changes nothing"
    );
    assert_eq!(store_in(&app).default_id(), "acct-fake-1");

    let other = Lab::new();
    let app = app_dir(&other);
    let store = store_in(&app);
    store
        .save(account("acct-fake-1", AccountSignIn::Organization), None)
        .unwrap();
    store.default_on_sign_in("inherit").unwrap();
    assert_eq!(
        stored_default(&app),
        json!("inherit"),
        "Use my settings was the first"
    );
    store.default_on_sign_in("acct-fake-1").unwrap();
    assert_eq!(store.default_id(), "inherit");

    let chosen = Lab::new();
    let app = app_dir(&chosen);
    let store = store_in(&app);
    store
        .save(gateway("g-fake-1"), Some("FAKE_KEY_sample_0000".into()))
        .unwrap();
    store
        .save(account("acct-fake-1", AccountSignIn::Subscription), None)
        .unwrap();
    store.set_default_id("g-fake-1").unwrap();
    store.default_on_sign_in("acct-fake-1").unwrap();
    assert_eq!(store.default_id(), "g-fake-1", "a stored default stays");
}
