#[cfg(unix)]
#[test]
fn local_files_count_at_the_local_level() {
    use std::os::unix::fs::symlink;

    use peroun_config::scan::scan_counted;
    use peroun_config::{Level, Roots};

    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let (config, project) = (root.join("config"), root.join("fake-project"));
    let dot = project.join(".claude");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::create_dir_all(&dot).unwrap();
    symlink(root.join("gone-1"), project.join("CLAUDE.local.md")).unwrap();
    symlink(root.join("gone-2"), dot.join("settings.local.json")).unwrap();

    let (_, counts) = scan_counted(&Roots {
        config,
        managed: Vec::new(),
        project: Some(project),
    });
    let unreadable = |level| counts.get(&level).map_or(0, |c| c.unreadable);
    assert_eq!(unreadable(Level::Local), 2);
    assert_eq!(unreadable(Level::Project), 0);
}
