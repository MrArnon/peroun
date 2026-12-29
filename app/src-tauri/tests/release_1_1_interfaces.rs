use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::time::Duration;

use peroun_edit::files::{MAX_COUNTED, MAX_NAME_BYTES};
use peroun_git::branch::{MAX_BRANCH_BYTES, MAX_BRANCHES_SHOWN};
use peroun_git::commit::COMMIT_MESSAGE_MAX;
use peroun_git::stage::MAX_STEP_PATHS;
use peroun_git::step::{LONG_STEP_TIME, STEP_OUTPUT_MAX, STEP_TIME};
use peroun_lib::editor::consent::MAX_SHOWN_NAMES;
use peroun_lib::session_folders::SESSION_FOLDERS_MAX;

const SPEC: &str = "docs/specs/2027-01-05-release-1-1.md";

fn repo(rel: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

// Each row of the spec's Limits table: the constants it names and the home it gives them.
fn limit_rows() -> Vec<(Vec<String>, String)> {
    let spec = repo(SPEC);
    let start = spec
        .find("\n### Limits\n")
        .expect("the spec has a Limits section");
    let rest = &spec[start + 1..];
    let end = rest[1..].find("\n#").map_or(rest.len(), |i| i + 1);
    let mut rows = Vec::new();
    for line in rest[..end].lines() {
        if !line.starts_with("| ") || line.starts_with("| What") || line.starts_with("| ---") {
            continue;
        }
        let last = line
            .trim()
            .trim_matches('|')
            .rsplit('|')
            .next()
            .unwrap_or("")
            .to_string();
        let names = last
            .split('`')
            .enumerate()
            .filter(|(i, part)| {
                i % 2 == 1
                    && !part.is_empty()
                    && part
                        .chars()
                        .all(|c| c.is_ascii_uppercase() || c == '_' || c.is_ascii_digit())
            })
            .map(|(_, part)| part.to_string())
            .collect();
        rows.push((names, last));
    }
    rows
}

fn names_homed_in(homes: &[&str]) -> BTreeSet<String> {
    limit_rows()
        .into_iter()
        .filter(|(_, home)| homes.iter().any(|h| home.contains(h)))
        .flat_map(|(names, _)| names)
        .collect()
}

// `pub const NAME: T = V;` in a source file, V with its digit separators removed.
fn const_value(text: &str, name: &str) -> Option<String> {
    let at = text.find(&format!("pub const {name}:"))?;
    let rest = &text[at..];
    let eq = rest.find('=')?;
    let semi = rest.find(';')?;
    Some(rest[eq + 1..semi].trim().replace('_', ""))
}

#[test]
fn release_limits_match_the_spec() {
    let core: BTreeSet<String> = [
        "MAX_STEP_PATHS",
        "STEP_TIME",
        "LONG_STEP_TIME",
        "STEP_OUTPUT_MAX",
        "COMMIT_MESSAGE_MAX",
        "MAX_BRANCHES_SHOWN",
        "MAX_BRANCH_BYTES",
        "MAX_SHOWN_NAMES",
        "SESSION_FOLDERS_MAX",
        "MAX_NAME_BYTES",
        "MAX_COUNTED",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    assert_eq!(
        names_homed_in(&["peroun-git/", "peroun-edit/", "app/src-tauri/"]),
        core
    );

    assert_eq!(MAX_STEP_PATHS, 2_000);
    assert_eq!(Duration::from(STEP_TIME), Duration::from_secs(120));
    assert_eq!(Duration::from(LONG_STEP_TIME), Duration::from_secs(600));
    assert_eq!(STEP_OUTPUT_MAX, 131_072);
    assert_eq!(COMMIT_MESSAGE_MAX, 65_536);
    assert_eq!(MAX_BRANCHES_SHOWN, 200);
    assert_eq!(MAX_BRANCH_BYTES, 255);
    assert_eq!(MAX_SHOWN_NAMES, 10);
    assert_eq!(SESSION_FOLDERS_MAX, 2_000);
    assert_eq!(MAX_NAME_BYTES, 255);
    assert_eq!(MAX_COUNTED, 10_000);

    let notify: BTreeSet<String> = [
        "NOTIFY_MSG_MAX",
        "NOTIFY_READ_MS",
        "NOTIFY_CONNECT_MS",
        "NOTIFY_RATE_MAX",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    assert_eq!(names_homed_in(&["peroun-notify/"]), notify);
    let lib = repo("crates/peroun-notify/src/lib.rs");
    for (name, value) in [
        ("NOTIFY_MSG_MAX", "256"),
        ("NOTIFY_READ_MS", "1000"),
        ("NOTIFY_CONNECT_MS", "200"),
        ("NOTIFY_RATE_MAX", "20"),
    ] {
        assert_eq!(
            const_value(&lib, name).as_deref(),
            Some(value),
            "peroun-notify's {name}"
        );
    }
    assert_eq!(
        names_homed_in(&["xtask/"]),
        BTreeSet::from(["LINUX_TARGET_VOLUME_MAX".to_string()])
    );
}

// The names inside lib.rs's `generate_handler!`, each as its last path segment.
fn handler_names(lib: &str) -> BTreeSet<String> {
    let start = lib
        .find("generate_handler!")
        .expect("lib.rs registers its commands");
    let rest = &lib[start..];
    let open = rest.find('[').expect("the handler's list opens");
    let close = rest[open..].find(']').expect("the handler's list closes") + open;
    rest[open + 1..close]
        .split(',')
        .map(|item| {
            item.trim()
                .rsplit("::")
                .next()
                .unwrap_or("")
                .trim()
                .to_string()
        })
        .filter(|name| !name.is_empty())
        .collect()
}

// The text before `fn <name>(` back to the blank line above it: its attributes.
fn attributes_of<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let at = text.find(&format!("fn {name}("))?;
    let start = text[..at].rfind("\n\n").unwrap_or(0);
    Some(&text[start..at])
}

const NEW_COMMANDS: [(&str, &[&str]); 8] = [
    (
        "app/src-tauri/src/editor/scm.rs",
        &[
            "git_stage",
            "git_unstage",
            "git_discard",
            "git_stage_hunk",
            "git_unstage_hunk",
            "git_discard_hunk",
            "git_repo_state",
            "git_commit",
            "git_branches",
            "git_switch",
            "git_create_branch",
            "git_push",
            "git_pull",
            "git_fetch",
            "git_step_cancel",
        ],
    ),
    (
        "app/src-tauri/src/editor/files.rs",
        &["files_create", "files_rename", "files_delete"],
    ),
    ("app/src-tauri/src/editor/save.rs", &["editor_save_as"]),
    (
        "app/src-tauri/src/agents/signin.rs",
        &[
            "agents_auth_status",
            "agents_sign_in",
            "agents_sign_in_terminal",
            "agents_sign_out",
            "agent_sign_in_terminal",
        ],
    ),
    (
        "app/src-tauri/src/session_folders.rs",
        &["session_folders_state"],
    ),
    (
        "app/src-tauri/src/config/notify_hooks.rs",
        &[
            "notify_hooks_preview",
            "notify_hooks_apply",
            "notify_hooks_state",
            "notify_others_set",
        ],
    ),
    (
        "app/src-tauri/src/agents/account.rs",
        &[
            "account_auth_status",
            "account_sign_in_choices",
            "account_sign_in",
            "account_sign_in_cancel",
            "account_sign_in_terminal",
            "account_sign_out",
        ],
    ),
    ("", &["profiles_default_get", "profiles_default_set"]),
];

// Where a command without a named home may live.
const ANY_HOME: [&str; 4] = [
    "app/src-tauri/src/agents/account.rs",
    "app/src-tauri/src/profiles.rs",
    "app/src-tauri/src/ipc.rs",
    "app/src-tauri/src/lib.rs",
];

fn read_if_there(rel: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel);
    fs::read_to_string(path).unwrap_or_default()
}

#[test]
fn new_commands_are_registered() {
    let lib = repo("app/src-tauri/src/lib.rs");
    let names = handler_names(&lib);
    for (module, commands) in NEW_COMMANDS {
        let text = if module.is_empty() {
            ANY_HOME
                .iter()
                .map(|m| read_if_there(m))
                .collect::<Vec<_>>()
                .join("\n\n")
        } else {
            format!("{}\n\n{lib}", repo(module))
        };
        for command in commands {
            assert!(
                names.contains(*command),
                "{command} is registered: {names:?}"
            );
            let head = attributes_of(&text, command)
                .unwrap_or_else(|| panic!("{command} is defined in {module:?}"));
            assert!(
                head.contains("tauri::command"),
                "{command} is a command: {head}"
            );
        }
    }
    let account = repo("app/src-tauri/src/agents/account.rs");
    assert!(
        account.contains("\"account-sign-in\""),
        "the sign-in event's name is in the account module"
    );
    for old in [
        "git_file_diff",
        "git_file_diff_side",
        "pty_list",
        "agents_describe",
    ] {
        assert!(names.contains(old), "{old} stays registered");
    }
}

fn dependency_line<'a>(manifest: &'a str, name: &str) -> Option<&'a str> {
    manifest.lines().find(|l| {
        l.trim_start().starts_with(&format!("{name} "))
            || l.trim_start().starts_with(&format!("{name}="))
    })
}

#[test]
fn manifests_name_their_new_crates() {
    let edit = repo("crates/peroun-edit/Cargo.toml");
    let trash = dependency_line(&edit, "trash").expect("peroun-edit depends on trash");
    assert!(trash.contains("\"5.4.2\""), "{trash}");
    assert!(
        !trash.contains("default-features"),
        "with its default features: {trash}"
    );

    let git = repo("crates/peroun-git/Cargo.toml");
    let ours = dependency_line(&git, "process-wrap").expect("peroun-git depends on process-wrap");
    assert!(ours.contains("11.1.0"), "{ours}");
}
