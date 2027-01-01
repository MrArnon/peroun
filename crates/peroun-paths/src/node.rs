//! Finding Node.js and grading its version.

use std::path::PathBuf;

use crate::Env;

/// The oldest major the sidecar runs on.
pub const NODE_MIN_MAJOR: u32 = 22;

/// `(major, minor, patch)`.
pub type NodeVersion = (u32, u32, u32);

/// `(year, month, day)`.
pub type Day = (i32, u32, u32);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Discovery {
    pub path: Option<PathBuf>,
    pub searched: Vec<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeState {
    Ok,
    Missing,
    TooOld,
    PastEndOfLife,
    EndingSoon,
    Unreadable,
}

impl NodeState {
    pub fn as_str(self) -> &'static str {
        match self {
            NodeState::Ok => "ok",
            NodeState::Missing => "missing",
            NodeState::TooOld => "tooOld",
            NodeState::PastEndOfLife => "pastEndOfLife",
            NodeState::EndingSoon => "endingSoon",
            NodeState::Unreadable => "unreadable",
        }
    }
}

/// The version managers' and installers' folders looked in after PATH.
pub fn node_dirs(_env: &Env) -> Vec<PathBuf> {
    Vec::new()
}

pub fn discover(_env: &Env) -> Discovery {
    Discovery::default()
}

/// Reads `node --version`'s answer.
pub fn parse_version(_line: &str) -> Option<NodeVersion> {
    None
}

/// The last day a major gets security fixes.
pub fn end_of_life(_major: u32) -> Option<Day> {
    None
}

pub fn grade(version: Option<NodeVersion>, found: bool, _today: Day) -> NodeState {
    match (found, version) {
        (false, _) => NodeState::Missing,
        (true, None) => NodeState::Unreadable,
        (true, Some(_)) => NodeState::Ok,
    }
}
