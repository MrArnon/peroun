//! A settings file's text, parsed with the spans of its values, and edits that keep the rest of
//! the text as it was.

use serde_json::Value;

use crate::{NOT_AVAILABLE, Problem};

#[derive(Debug, Clone, PartialEq)]
pub struct Doc {
    text: String,
    value: Value,
    duplicate: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    Set(Vec<String>, Value),
    Remove(Vec<String>),
    Insert(Vec<String>, usize, Value),
    RemoveAt(Vec<String>, usize),
    Move(Vec<String>, usize, usize),
}

pub fn parse(_text: &str) -> Result<Doc, ParseError> {
    Err(ParseError {
        line: 1,
        column: 1,
        message: NOT_AVAILABLE.to_string(),
    })
}

pub fn apply(_text: &str, _edits: &[Edit]) -> Result<String, Problem> {
    Err(Problem {
        path: String::new(),
        message: NOT_AVAILABLE.to_string(),
    })
}

impl Doc {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn value(&self) -> &Value {
        &self.value
    }

    /// The first key the text sets twice in one object, as a key path.
    pub fn duplicate_key(&self) -> Option<String> {
        self.duplicate.clone()
    }
}
