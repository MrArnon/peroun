//! The items, hooks and problems of one installed plugin's folder.

use std::path::PathBuf;

use crate::Level;
use crate::hooks::Hook;
use crate::scan::Found;

/// A plugin as its listing names it: its id, the level it is installed at, and its folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginRoot {
    pub id: String,
    pub level: Level,
    pub folder: PathBuf,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PluginScan {
    pub items: Vec<Found>,
    pub hooks: Vec<Hook>,
    pub problems: Vec<String>,
    pub truncated: usize,
}

pub fn scan_plugin(_root: &PluginRoot) -> PluginScan {
    PluginScan::default()
}
