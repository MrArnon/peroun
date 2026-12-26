use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::NOT_AVAILABLE;

pub const SETTINGS_FILE: &str = "agents.json";
pub const MAX_SETTINGS_BYTES: u64 = 1_048_576;
pub const MAX_CUSTOM: usize = 32;
pub const MAX_CONSENTED: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomAgent {
    pub id: String,
    pub name: String,
    pub program: PathBuf,
    pub args: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSettings {
    pub chosen: BTreeMap<String, PathBuf>,
    pub custom: Vec<CustomAgent>,
    /// Ids handed out so far; the next is `custom-<n + 1>`.
    #[serde(default)]
    pub next_custom: u32,
    pub consented: BTreeSet<PathBuf>,
}

impl AgentSettings {
    /// The settings and a notice for the user when the file could not be read.
    pub fn load(_folder: &Path) -> Result<(AgentSettings, Option<String>), String> {
        Ok((AgentSettings::default(), None))
    }

    pub fn save(&self, _folder: &Path) -> Result<(), String> {
        Err(NOT_AVAILABLE.to_string())
    }

    pub fn is_consented(&self, _program: &Path) -> bool {
        false
    }

    pub fn consent(&mut self, _program: &Path) -> Result<(), String> {
        Err(NOT_AVAILABLE.to_string())
    }

    pub fn forget(&mut self, _program: &Path) {}
}

pub fn canonical(_program: &Path) -> Option<PathBuf> {
    None
}
