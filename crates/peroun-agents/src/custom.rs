use std::path::PathBuf;

use crate::NOT_AVAILABLE;
use crate::settings::AgentSettings;

pub const MAX_CUSTOM_NAME_CHARS: usize = 100;
pub const MAX_CUSTOM_ARGS: usize = 32;
pub const MAX_CUSTOM_ARG_CHARS: usize = 1_024;

pub fn has_hidden(_text: &str) -> bool {
    false
}

pub fn validate_custom(_name: &str, _args: &[String]) -> Result<(), String> {
    Err(NOT_AVAILABLE.to_string())
}

pub fn add_custom(
    _s: &mut AgentSettings,
    _name: &str,
    _program: PathBuf,
    _args: Vec<String>,
) -> Result<String, String> {
    Err(NOT_AVAILABLE.to_string())
}

pub fn update_custom(
    _s: &mut AgentSettings,
    _id: &str,
    _name: &str,
    _args: Vec<String>,
) -> Result<(), String> {
    Err(NOT_AVAILABLE.to_string())
}

pub fn remove_custom(_s: &mut AgentSettings, _id: &str) {}
