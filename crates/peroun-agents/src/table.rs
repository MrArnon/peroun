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

pub fn command(_row: &AgentRow) -> String {
    String::new()
}

pub fn find(_row: &AgentRow, _path: &OsStr, _pathext: Option<&OsStr>) -> Option<PathBuf> {
    None
}
