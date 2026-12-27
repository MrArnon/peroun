use std::ffi::OsStr;
use std::path::PathBuf;

use crate::rows::rows;

pub const AGENT_PATHEXT: &str = ".COM;.EXE;.BAT;.CMD";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AgentRow {
    pub id: &'static str,
    pub programs: &'static [&'static str],
    pub args: &'static [&'static str],
    pub hint: &'static str,
    pub licence: &'static str,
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

/// On Windows callers pass `AGENT_PATHEXT`, never the environment's `PATHEXT`.
pub fn find(row: &AgentRow, path: &OsStr, pathext: Option<&OsStr>) -> Option<PathBuf> {
    peroun_paths::find_program(row.programs, path, pathext)
}
