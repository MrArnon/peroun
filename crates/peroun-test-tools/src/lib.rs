//! Helpers for tests that start the owner's programs, kept apart from everything they own.

pub mod agent_env;

use std::ffi::OsString;
use std::path::Path;

/// The key variables a keyless environment leaves unset.
const KEY_VARS: [&str; 2] = ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"];

#[derive(Debug, Clone, Copy)]
pub struct IsolationOptions {
    /// Whether the agent gets the made-up key; a test that signs in another way sets it false.
    pub key: bool,
}

impl Default for IsolationOptions {
    fn default() -> Self {
        Self { key: true }
    }
}

/// As [`agent_env::isolated_agent_env`], the same folders and checks, with the key as `options` say.
pub fn isolated_agent_env_with(root: &Path, options: IsolationOptions) -> Vec<(String, OsString)> {
    let env = agent_env::isolated_agent_env(root);
    if options.key {
        return env;
    }
    env.into_iter()
        .filter(|(name, _)| !KEY_VARS.contains(&name.as_str()))
        .collect()
}
