use std::fs;
use std::path::Path;

use peroun_config::Level;
use peroun_config::imports::{ImportRead, follow, import_specs};
use peroun_config::plugins::{PluginRoot, scan_plugin};
use peroun_config::scan::skill_files;

#[test]
fn lane_c_stubs() {
    let tmp = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(tmp.path()).unwrap();
    let folder = base.join("config/plugins/cache/fake-market/fake-plugin/1.0.0");
    fs::create_dir_all(folder.join("agents")).unwrap();
    fs::write(folder.join("agents/fake-agent.md"), "Fake agent.\n").unwrap();
    let scanned = scan_plugin(&PluginRoot {
        id: "fake-plugin@fake-market".to_string(),
        level: Level::User,
        folder: folder.clone(),
    });
    assert!(scanned.items.is_empty());
    assert!(scanned.hooks.is_empty());
    assert!(scanned.problems.is_empty());
    assert_eq!(scanned.truncated, 0);

    let skill = base.join("config/skills/fake-skill");
    fs::create_dir_all(skill.join("scripts")).unwrap();
    fs::write(skill.join("SKILL.md"), "Fake skill.\n").unwrap();
    fs::write(skill.join("scripts/fake.sh"), "echo fake\n").unwrap();
    let (files, cut) = skill_files(&skill, &base.join("config"));
    assert!(files.is_empty());
    assert_eq!(cut, 0);

    assert!(import_specs("@fake-notes.md\nSee @docs/fake.md too.\n").is_empty());
    let read = |_: &Path| ImportRead::Text("Fake import.\n".to_string());
    let file = base.join("work/fake-project/CLAUDE.md");
    assert!(follow(&file, &base.join("home"), &read).is_empty());
}
