//! The items each level holds, found on disk.

use std::path::PathBuf;

use crate::{ItemKind, Level, Roots};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub level: Level,
    pub kind: ItemKind,
    pub name: String,
    pub path: PathBuf,
    pub description: Option<String>,
    pub problem: Option<String>,
    /// The file links outside its level's folder.
    pub outside: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scan {
    pub items: Vec<Found>,
    pub truncated: usize,
    pub unreadable: usize,
}

pub fn scan(_roots: &Roots) -> Scan {
    Scan::default()
}

/// For each item, the level of the item of the same kind and name that the agent uses instead.
pub fn shadowed(items: &[Found]) -> Vec<Option<Level>> {
    vec![None; items.len()]
}

/// A fingerprint of the sizes and modification times of what [`scan`] reads, as hex SHA-256.
pub fn stamp(_roots: &Roots) -> String {
    String::new()
}
