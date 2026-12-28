mod config_common;

use std::path::Path;

use config_common::*;
use peroun_lib::config::others::{OtherIds, other_agents_with, other_text_with};
use peroun_lib::config::overview::OverviewDeps;
use peroun_lib::config::types::ConfigProvenance;

const NOT_AVAILABLE: &str = "Not available yet";

#[test]
fn lane_e_stubs() {
    let w = World::new();
    let system = w.base.join("system");
    std::fs::create_dir_all(&system).unwrap();
    put(&w.home.join(".codex/config.toml"), "model = \"fake\"\n");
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
    let ids = OtherIds::default();
    let installed = |_: &str| true;
    let folder = s(&w.project);
    for at in [Some(folder.as_str()), None] {
        let agents = other_agents_with(&deps, &ids, &system, &installed, at).unwrap();
        assert!(agents.agents.is_empty(), "{at:?}");
    }
    for id in ["oth-1", "cfg-1", ""] {
        assert_eq!(
            other_text_with(&ids, id).err(),
            Some(NOT_AVAILABLE.to_string())
        );
        assert_eq!(
            other_text_with(&w.state.other_ids, id).err(),
            Some(NOT_AVAILABLE.to_string())
        );
    }
}
