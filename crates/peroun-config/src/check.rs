//! The checks of a settings value or a Markdown item: problems, warnings, code keys and guards.

use serde_json::Value;

use crate::{ItemKind, Problem};

/// A key that runs code or skips a prompt: where it is, which key it is, and its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeKey {
    pub place: String,
    pub key: String,
    pub text: String,
}

pub fn settings(_value: &Value) -> (Vec<Problem>, Vec<String>) {
    (Vec::new(), Vec::new())
}

pub fn check_markdown(_kind: ItemKind, _name: &str, _text: &str) -> (Vec<Problem>, Vec<String>) {
    (Vec::new(), Vec::new())
}

pub fn code_keys(_value: &Value) -> Vec<CodeKey> {
    Vec::new()
}

pub fn markdown_code_keys(_kind: ItemKind, _text: &str) -> Vec<CodeKey> {
    Vec::new()
}

/// The keys of `new` added or changed against `old`.
pub fn new_code(_old: &[CodeKey], _new: &[CodeKey]) -> Vec<CodeKey> {
    Vec::new()
}

/// The key paths `new` sets to the bypass mode where `old` did not.
pub fn bypass_set(_old: Option<&Value>, _new: &Value) -> Vec<String> {
    Vec::new()
}

pub fn markdown_bypass_set(_old: Option<&str>, _new: &str) -> bool {
    false
}

pub fn guard_keys(_value: &Value) -> Vec<CodeKey> {
    Vec::new()
}

/// The guards of `old` that `new` removes or loosens.
pub fn lost_guards(_old: &[CodeKey], _new: &[CodeKey]) -> Vec<CodeKey> {
    Vec::new()
}
