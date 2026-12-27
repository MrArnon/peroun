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

#[cfg(windows)]
#[test]
fn memory_is_found_from_a_verbatim_project_path() {
    use peroun_config::locations::memory_dir;
    use peroun_config::scan::scan;
    use peroun_config::{ItemKind, Roots};

    let dir = tempfile::tempdir().unwrap();
    let verbatim = std::fs::canonicalize(dir.path()).unwrap();
    let text = verbatim.to_string_lossy().to_string();
    assert!(text.starts_with(r"\\?\"), "{text}");
    let root = std::path::PathBuf::from(&text[4..]);
    let (config, project) = (root.join("config"), root.join("fake-project"));
    std::fs::create_dir_all(&project).unwrap();
    let memory = memory_dir(&config, &project);
    std::fs::create_dir_all(&memory).unwrap();
    std::fs::write(memory.join("MEMORY.md"), "Fake memory.\n").unwrap();

    for given in [project.clone(), verbatim.join("fake-project")] {
        let found = scan(&Roots {
            config: config.clone(),
            managed: Vec::new(),
            project: Some(given.clone()),
        });
        let names: Vec<&str> = found
            .items
            .iter()
            .filter(|f| f.kind == ItemKind::Memory)
            .map(|f| f.name.as_str())
            .collect();
        assert_eq!(names, ["MEMORY"], "{}", given.display());
    }
}
