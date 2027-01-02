//! Other agents: their settings, consent to run their programs, and their listed sessions.

pub mod account;
pub mod agent_account;
pub mod consent;
pub mod history;
pub mod own_sign_in;
pub mod settings;
pub mod signin;
pub mod types;

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use peroun_agents::settings::AgentSettings;

pub struct AgentsState {
    /// The app's config folder, where the settings file lives.
    pub folder: PathBuf,
    pub settings: Mutex<AgentSettings>,
    /// Said once in Settings when the settings file could not be read.
    pub notice: Mutex<Option<String>>,
}

impl AgentsState {
    pub fn load(folder: PathBuf) -> AgentsState {
        let (settings, notice) =
            AgentSettings::load(&folder).unwrap_or_else(|e| (AgentSettings::default(), Some(e)));
        AgentsState {
            folder,
            settings: Mutex::new(settings),
            notice: Mutex::new(notice),
        }
    }
}

pub trait AgentConsent: Send + Sync {
    /// The start dialog; true for "Start". `program` is the canonical path consent records.
    fn ask_start(&self, command: &str, program: &Path, launch: &Path) -> bool;
    /// The custom agent dialog; true for "Add" (or "Save" when editing).
    fn ask_add(&self, command_line: &str, editing: bool, secret_warning: bool) -> bool;
    /// The core's file dialog for a program; None when cancelled.
    fn pick_program(&self) -> Option<PathBuf>;
}
