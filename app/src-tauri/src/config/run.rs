//! Test-runs of a hook command.

use std::path::{Path, PathBuf};
use std::time::Duration;

use peroun_paths::Env;

use super::types::{ConfigDeps, HookRun};
use crate::NOT_AVAILABLE;

/// The shell the agent runs hooks with; the command goes last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shell {
    pub program: PathBuf,
    pub args: Vec<String>,
}

pub fn hook_shell(_env: &Env) -> Result<Shell, &'static str> {
    Err(NOT_AVAILABLE)
}

/// The child's whole environment, from `source`.
pub fn run_vars(_source: &[(String, String)]) -> Vec<(String, String)> {
    Vec::new()
}

pub struct RunInput<'a> {
    pub command: &'a str,
    pub event: &'a str,
    pub sample: &'a str,
    pub vars: Vec<(String, String)>,
    /// Values masked in the outputs.
    pub mask: Vec<String>,
    pub shell: &'a Shell,
    pub temp: &'a Path,
    pub limit: Duration,
}

pub fn run_with(_input: RunInput<'_>) -> Result<HookRun, String> {
    Err(NOT_AVAILABLE.to_string())
}

/// `None` when the owner cancelled the confirmation.
pub fn hook_run_with(
    _deps: &ConfigDeps<'_>,
    _temp: &Path,
    _hook_id: &str,
    _sample: &str,
) -> Result<Option<HookRun>, String> {
    Err(NOT_AVAILABLE.to_string())
}
