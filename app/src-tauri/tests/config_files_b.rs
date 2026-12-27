mod config_common;

use std::fs;

use config_common::*;
use peroun_config::locations::memory_dir;
use peroun_config::{ItemKind, Level};
use peroun_lib::config::files;
use peroun_lib::config::types::ConfigTarget;

#[test]
fn memory_takes_its_folder_at_the_user_level() {
    let w = World::new();
    let k = fs::canonicalize(&w.project).unwrap();
    let target = ConfigTarget {
        level: Level::User,
        folder: Some(s(&w.project)),
    };
    let preview = w
        .run(|deps| files::new_with(deps, &target, ItemKind::Memory, "fake-user-topic"))
        .unwrap_or_else(|e| panic!("new refused: {e}"));
    let preview = serde_json::to_value(preview).unwrap();
    assert_eq!(w.save(&held_id(&preview))["kind"], "saved");
    assert!(
        memory_dir(&w.config, &k)
            .join("fake-user-topic.md")
            .is_file()
    );
}
