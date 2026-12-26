use std::ffi::OsStr;
use std::path::PathBuf;

use serde::Serialize;

use crate::settings::AgentSettings;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Launch {
    pub agent_id: String,
    pub name: String,
    pub program: PathBuf,
    pub args: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resolved {
    Ready(Launch),
    NeedsConsent(Launch),
    NotFound { hint: String },
    Refused { reason: String },
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentInfo {
    pub id: String,
    pub name: String,
    pub command: String,
    pub found: Option<String>,
    pub chosen: Option<String>,
    pub hint: Option<String>,
    pub licence: Option<String>,
    pub custom: bool,
    pub consented: bool,
}

pub fn resolve(_s: &AgentSettings, _id: &str, _path: &OsStr, _pathext: Option<&OsStr>) -> Resolved {
    Resolved::Unknown
}

pub fn infos(_s: &AgentSettings, _path: &OsStr, _pathext: Option<&OsStr>) -> Vec<AgentInfo> {
    Vec::new()
}
