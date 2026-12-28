//! The items and hooks installed plugins bring, read-only.

use std::path::Path;

use peroun_cli::PluginList;
use peroun_config::plugins::PluginRoot;

use super::overview::OverviewDeps;
use super::types::PluginItems;

/// The plugin folders a listing names for a folder, and how many lie outside it.
pub fn roots_of(
    _list: &PluginList,
    _folder: Option<&Path>,
    _config: &Path,
) -> (Vec<PluginRoot>, usize) {
    (Vec::new(), 0)
}

/// The `plg-<n>` ids issued for the app's run, each naming a canonical file and its plugin.
#[derive(Default)]
pub struct PluginFiles {}

pub fn plugin_items_with(
    _deps: &OverviewDeps<'_>,
    _files: &PluginFiles,
    _list: &dyn Fn(&Path) -> Result<PluginList, String>,
    _folder: Option<&str>,
) -> Result<PluginItems, String> {
    Ok(PluginItems {
        items: Vec::new(),
        hooks: Vec::new(),
        status: None,
    })
}

/// The read-only line of a file a plugin brings.
pub fn read_only_line(_files: &PluginFiles, _path: &Path) -> Option<String> {
    None
}
