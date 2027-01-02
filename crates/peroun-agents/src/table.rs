use std::ffi::OsStr;
use std::path::PathBuf;

use peroun_paths::Os;

use crate::rows::rows;

pub const AGENT_PATHEXT: &str = ".COM;.EXE;.BAT;.CMD";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AgentRow {
    pub id: &'static str,
    pub programs: &'static [&'static str],
    pub args: &'static [&'static str],
    pub hint: &'static str,
    pub licence: &'static str,
    pub account: Option<&'static AccountSpec>,
}

/// How a row signs in to a folder of its own, where the probe passed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccountSpec {
    /// The companion that signs in; None: the row's own program.
    pub program: Option<&'static str>,
    pub home_var: &'static str,
    pub sign_in: &'static [&'static str],
    pub status: StatusProbe,
    pub sign_out: SignOut,
    /// A name, or a prefix ending in `*`.
    pub clear_env: &'static [&'static str],
    pub fixed_env: &'static [(&'static str, &'static str)],
    pub fixed_config: Option<FixedConfig>,
    pub systems: &'static [Os],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatusProbe {
    pub args: &'static [&'static str],
    pub signed_in: Answer,
    pub signed_out: Answer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answer {
    pub exit: i32,
    /// A line that begins with this, once cleaned; None matches any output.
    pub line: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignOut {
    Args(&'static [&'static str]),
    ClearFolder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FixedConfig {
    pub file: &'static str,
    pub key: &'static str,
    pub value: &'static str,
}

pub fn account_on(row: &AgentRow, os: Os) -> Option<&'static AccountSpec> {
    row.account.filter(|spec| spec.systems.contains(&os))
}

pub fn row(id: &str) -> Option<&'static AgentRow> {
    rows().iter().find(|row| row.id == id)
}

/// The first program and the arguments, as the owner would type them.
pub fn command(row: &AgentRow) -> String {
    let mut words: Vec<&str> = row.programs.first().copied().into_iter().collect();
    words.extend_from_slice(row.args);
    words.join(" ")
}

/// On Windows callers pass `AGENT_PATHEXT`, never the environment's `PATHEXT`, and only names
/// with one of its extensions count: the bare file is one the sidecar cannot start.
pub fn find(row: &AgentRow, path: &OsStr, pathext: Option<&OsStr>) -> Option<PathBuf> {
    let extensions = if cfg!(windows) {
        windows_extensions(pathext)
    } else {
        vec![String::new()]
    };
    peroun_paths::find_program_as(row.programs, path, &extensions)
}

pub fn windows_extensions(pathext: Option<&OsStr>) -> Vec<String> {
    pathext
        .and_then(OsStr::to_str)
        .unwrap_or(AGENT_PATHEXT)
        .split(';')
        .filter(|ext| !ext.is_empty())
        .map(str::to_string)
        .collect()
}
