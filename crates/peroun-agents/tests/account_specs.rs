use std::collections::BTreeSet;

use peroun_agents::rows::rows;
use peroun_agents::table::{AccountSpec, Answer, FixedConfig, SignOut, row};
use peroun_paths::Os;

const CODEX_CLEAR: [&str; 12] = [
    "OPENAI_API_KEY",
    "CODEX_API_KEY",
    "CODEX_ACCESS_TOKEN",
    "CODEX_CA_CERTIFICATE",
    "SSL_CERT_FILE",
    "CODEX_PATH",
    "CODEX_CONFIG",
    "MODEL_PROVIDER",
    "DEFAULT_AUTH_REQUEST",
    "INITIAL_AGENT_MODE",
    "NO_BROWSER",
    "APP_SERVER_LOGS",
];

const KIMI_CLEAR: [&str; 22] = [
    "KIMI_API_KEY",
    "KIMI_BASE_URL",
    "KIMI_CODE_BASE_URL",
    "KIMI_CODE_OAUTH_HOST",
    "KIMI_OAUTH_HOST",
    "KIMI_CODE_CUSTOM_HEADERS",
    "KIMI_CODE_REGION_MARKER",
    "KIMI_MODEL_*",
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_BASE_URL",
    "OPENAI_API_KEY",
    "OPENAI_BASE_URL",
    "AWS_BEARER_TOKEN_BEDROCK",
    "AWS_REGION",
    "AWS_DEFAULT_REGION",
    "AWS_PROFILE",
    "AWS_BEDROCK_BASE_URL",
    "GOOGLE_API_KEY",
    "VERTEXAI_API_KEY",
    "GOOGLE_CLOUD_PROJECT",
    "GOOGLE_CLOUD_LOCATION",
    "GOOGLE_APPLICATION_CREDENTIALS",
];

fn spec_of(id: &str) -> &'static AccountSpec {
    row(id)
        .unwrap_or_else(|| panic!("{id} is a row"))
        .account
        .unwrap_or_else(|| panic!("{id} carries an account spec"))
}

fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| s.to_string()).collect()
}

fn on_linux_and_macos(id: &str, spec: &AccountSpec) {
    assert_eq!(spec.systems.len(), 2, "{id}: {:?}", spec.systems);
    for os in [Os::Linux, Os::Macos] {
        assert!(spec.systems.contains(&os), "{id} passed on {os:?}");
    }
    assert!(
        !spec.systems.contains(&Os::Windows),
        "{id}: no Windows probe"
    );
}

#[test]
fn two_rows_carry_specs() {
    let codex = spec_of("codex-acp");
    assert_eq!(codex.program, Some("codex"));
    assert_eq!(codex.home_var, "CODEX_HOME");
    assert_eq!(codex.sign_in, ["login", "--device-auth"]);
    assert_eq!(codex.status.args, ["login", "status"]);
    assert_eq!(
        codex.status.signed_in,
        Answer {
            exit: 0,
            line: None
        }
    );
    assert_eq!(
        codex.status.signed_out,
        Answer {
            exit: 1,
            line: Some("Not logged in")
        }
    );
    assert_eq!(codex.sign_out, SignOut::Args(&["logout"]));
    assert_eq!(set(codex.clear_env), set(&CODEX_CLEAR));
    assert_eq!(codex.clear_env.len(), CODEX_CLEAR.len(), "no name twice");
    assert!(codex.fixed_env.is_empty(), "{:?}", codex.fixed_env);
    let FixedConfig { file, key, value } = codex
        .fixed_config
        .expect("codex-acp forces file storage by a config key");
    assert_eq!(file, "config.toml");
    assert_eq!(key, "cli_auth_credentials_store");
    assert!(
        value == "file" || value == "\"file\"",
        "the key's value is file: {value}"
    );
    on_linux_and_macos("codex-acp", codex);

    let kimi = spec_of("kimi");
    assert_eq!(kimi.program, None);
    assert_eq!(kimi.home_var, "KIMI_CODE_HOME");
    assert_eq!(kimi.sign_in, ["login"]);
    assert_eq!(kimi.status.args, ["provider", "list"]);
    assert_eq!(
        kimi.status.signed_in,
        Answer {
            exit: 0,
            line: Some("managed:kimi-code  type=kimi")
        }
    );
    assert_eq!(
        kimi.status.signed_out,
        Answer {
            exit: 0,
            line: Some("No providers configured.")
        }
    );
    assert_eq!(kimi.sign_out, SignOut::ClearFolder);
    assert_eq!(set(kimi.clear_env), set(&KIMI_CLEAR));
    assert_eq!(kimi.clear_env.len(), KIMI_CLEAR.len(), "no name twice");
    assert!(kimi.fixed_env.is_empty(), "{:?}", kimi.fixed_env);
    assert_eq!(kimi.fixed_config, None);
    on_linux_and_macos("kimi", kimi);
}

#[test]
fn the_five_others_carry_none() {
    let all = rows();
    assert_eq!(all.len(), 7);
    for id in ["gemini", "copilot", "opencode", "qwen", "vibe-acp"] {
        let r = row(id).unwrap_or_else(|| panic!("{id} is a row"));
        assert!(r.account.is_none(), "{id} has no folder of its own");
    }
    let with: Vec<&str> = all
        .iter()
        .filter(|r| r.account.is_some())
        .map(|r| r.id)
        .collect();
    assert_eq!(with, ["codex-acp", "kimi"]);
}

fn owner_place(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    upper == "HOME" || upper == "USERPROFILE" || upper.starts_with("XDG_")
}

#[test]
fn no_spec_names_home_or_xdg() {
    let specs: Vec<(&str, &AccountSpec)> = rows()
        .iter()
        .filter_map(|r| r.account.map(|a| (r.id, a)))
        .collect();
    assert!(!specs.is_empty());
    for (id, spec) in specs {
        assert!(!owner_place(spec.home_var), "{id}: {}", spec.home_var);
        assert!(!spec.home_var.is_empty() && !spec.home_var.contains('*'));
        for entry in spec.clear_env {
            let entry: &str = entry;
            let name = entry.strip_suffix('*').unwrap_or(entry);
            assert!(!name.is_empty(), "{id}: an empty entry");
            assert!(!name.contains('*'), "{id}: `*` only ends a prefix: {entry}");
            assert!(!owner_place(name), "{id} clears {entry}");
            if entry.ends_with('*') {
                for kept in ["HOME", "USERPROFILE", "XDG_CONFIG_HOME", spec.home_var] {
                    assert!(!kept.starts_with(name), "{id}: {entry} would clear {kept}");
                }
            } else {
                assert_ne!(entry, spec.home_var, "{id}: the folder's variable is set");
            }
        }
        for (name, _) in spec.fixed_env {
            assert!(!owner_place(name), "{id} sets {name}");
            assert_ne!(*name, spec.home_var, "{id}");
        }
        if let Some(fixed) = spec.fixed_config {
            assert!(
                !fixed.file.contains('/') && !fixed.file.contains('\\') && fixed.file != "..",
                "{id}: the file is in the folder itself: {}",
                fixed.file
            );
        }
    }
}
