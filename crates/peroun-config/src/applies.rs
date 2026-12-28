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
    Keybindings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Applies {
    Now,
    Restart,
    NewSession,
}

pub fn applies(c: Category) -> Applies {
    match c {
        Category::Permissions
        | Category::Environment
        | Category::Hooks
        | Category::OutputStyle
        | Category::Keybindings => Applies::Now,
        Category::Model | Category::Agents => Applies::NewSession,
        Category::Instructions
        | Category::Memory
        | Category::Commands
        | Category::Skills
        | Category::OutputStyles
        | Category::StatusLine
        | Category::Other => Applies::Restart,
    }
}

/// The categories a settings change from `old` to `new` touches.
pub fn changed(old: &Value, new: &Value) -> Vec<Category> {
    let empty = serde_json::Map::new();
    let old = old.as_object().unwrap_or(&empty);
    let new = new.as_object().unwrap_or(&empty);
    let mut found = Vec::new();
    for key in old.keys().chain(new.keys()) {
        let (a, b) = (old.get(key), new.get(key));
        if a == b {
            continue;
        }
        match key.as_str() {
            "permissions" => found.push(Category::Permissions),
            "env" => {
                found.push(Category::Environment);
                let model = |v: Option<&Value>| v.and_then(|v| v.get("ANTHROPIC_MODEL")).cloned();
                if model(a) != model(b) {
                    found.push(Category::Model);
                }
            }
            "model" => found.push(Category::Model),
            "statusLine" => found.push(Category::StatusLine),
            "outputStyle" => found.push(Category::OutputStyle),
            "hooks" | "disableAllHooks" => found.push(Category::Hooks),
            _ => found.push(Category::Other),
        }
    }
    found.sort_by_key(|c| *c as u8);
    found.dedup();
    found
}
