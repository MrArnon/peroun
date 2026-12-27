//! The hooks of a settings value, and the edits that add, change or remove one.

use std::path::Path;

use serde_json::Value;

use crate::{Edit, Level, Problem};

/// The hook events the agent knows, in its own order.
pub const HOOK_EVENTS: &[&str] = &[
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "PostToolBatch",
    "Notification",
    "UserPromptSubmit",
    "UserPromptExpansion",
    "SessionStart",
    "SessionEnd",
    "Stop",
    "StopFailure",
    "Interrupt",
    "SubagentStart",
    "SubagentStop",
    "PreCompact",
    "PostCompact",
    "PreModelSwitch",
    "PostModelSwitch",
    "PermissionRequest",
    "PermissionDenied",
    "Setup",
    "TeammateIdle",
    "TaskCreated",
    "TaskCompleted",
    "Elicitation",
    "ElicitationResult",
    "ConfigChange",
    "WorktreeCreate",
    "WorktreeRemove",
    "InstructionsLoaded",
    "CwdChanged",
    "FileChanged",
    "DirectoryAdded",
    "MessageDisplay",
    "PreSkillShellCommand",
];

#[derive(Debug, Clone, PartialEq)]
pub struct Hook {
    /// Names the hook across reads: its level, folder, event, matcher and command.
    pub key: String,
    /// Which of the hooks with the same key this is, from 0.
    pub occurrence: usize,
    pub event: String,
    pub matcher: Option<String>,
    pub kind: String,
    pub command: Option<String>,
    pub timeout: Option<u32>,
    pub group: usize,
    pub index: usize,
    pub json: Value,
    pub editable: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HookChange {
    Add {
        event: String,
        matcher: Option<String>,
        json: Value,
    },
    Replace {
        json: Value,
    },
    Remove,
    Restore {
        event: String,
        matcher: Option<String>,
        json: Value,
    },
}

pub fn hooks_of(_level: Level, _folder: Option<&Path>, _value: &Value) -> Vec<Hook> {
    Vec::new()
}

pub fn hook_edits(
    _value: &Value,
    _hook: Option<&Hook>,
    _change: HookChange,
) -> Result<Vec<Edit>, Problem> {
    Ok(Vec::new())
}
