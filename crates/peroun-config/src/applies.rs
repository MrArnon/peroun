//! What a change is about, and when a running session sees it.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    Instructions,
    Memory,
    Permissions,
    Environment,
    Model,
    StatusLine,
    OutputStyle,
    Hooks,
    Agents,
    Commands,
    Skills,
    OutputStyles,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Applies {
    Now,
    Restart,
    NewSession,
}

pub fn applies(_c: Category) -> Applies {
    Applies::Restart
}

/// The categories a settings change from `old` to `new` touches.
pub fn changed(_old: &Value, _new: &Value) -> Vec<Category> {
    vec![Category::Other]
}
