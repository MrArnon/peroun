mod config_common;

use std::path::Path;

use config_common::*;
use peroun_cli::PluginList;
use peroun_lib::config::overview::OverviewDeps;
use peroun_lib::config::plugin_items::{PluginFiles, plugin_items_with, read_only_line};
use peroun_lib::config::types::ConfigProvenance;

#[test]
fn lane_c_stubs() {
    let w = World::new();
    let plugin = w
        .config
        .join("plugins/cache/fake-market/fake-plugin/1.0.0/agents/fake-agent.md");
    put(&plugin, "Fake plugin agent.\n");
    let never = |_: &Path| -> Result<ConfigProvenance, String> { Err("fake: never".to_string()) };
    let deps = OverviewDeps {
        env: &w.env,
        known: &w.known,
        ids: &w.state.ids,
        off: &w.state.off,
        live: &[],
        profiles: &[],
        scratch: &w.base,
        provenance: &never,
        rulings: None,
    };
    let files = PluginFiles::default();
    let list = |_: &Path| -> Result<PluginList, String> { Err("fake: no listing".to_string()) };
    let folder = s(&w.project);
    for at in [Some(folder.as_str()), None] {
        let items = plugin_items_with(&deps, &files, &list, at).unwrap();
        assert!(items.items.is_empty(), "{at:?}");
        assert!(items.hooks.is_empty(), "{at:?}");
    }
    assert_eq!(read_only_line(&files, &plugin), None);
    assert_eq!(read_only_line(&w.state.plugin_files, &plugin), None);
}
