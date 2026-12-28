use std::fs;

use peroun_config::Roots;
use peroun_config::stamps::stamps;

#[test]
fn lane_d_stubs() {
    let tmp = tempfile::tempdir().unwrap();
    let base = fs::canonicalize(tmp.path()).unwrap();
    let config = base.join("config");
    let project = base.join("work/fake-project");
    fs::create_dir_all(project.join(".claude")).unwrap();
    fs::create_dir_all(&config).unwrap();
    fs::write(config.join("settings.json"), "{}\n").unwrap();
    fs::write(project.join(".claude/settings.json"), "{}\n").unwrap();
    let roots = Roots {
        config,
        managed: Vec::new(),
        project: None,
    };
    assert!(stamps(&roots, std::slice::from_ref(&project)).is_empty());
    assert!(stamps(&roots, &[]).is_empty());
}
