use std::path::PathBuf;

use peroun_test_tools::agent_env::isolated_agent_env;
use peroun_test_tools::{IsolationOptions, isolated_agent_env_with};

fn root() -> PathBuf {
    std::env::temp_dir().join(format!("peroun-keyless-{}", std::process::id()))
}

#[test]
fn a_keyless_env_keeps_the_folders_and_drops_the_key() {
    let root = root();
    let full = isolated_agent_env(&root);
    let keyless = isolated_agent_env_with(&root, IsolationOptions { key: false });
    assert!(
        keyless
            .iter()
            .all(|(name, _)| name != "ANTHROPIC_API_KEY" && name != "ANTHROPIC_AUTH_TOKEN")
    );
    let others: Vec<_> = full
        .iter()
        .filter(|(name, _)| name != "ANTHROPIC_API_KEY" && name != "ANTHROPIC_AUTH_TOKEN")
        .cloned()
        .collect();
    assert_eq!(keyless, others);
}

#[test]
fn the_default_keeps_the_key() {
    let root = root();
    assert_eq!(
        isolated_agent_env_with(&root, IsolationOptions::default()),
        isolated_agent_env(&root)
    );
}
