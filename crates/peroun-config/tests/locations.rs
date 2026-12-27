use std::collections::HashMap;
use std::path::{Path, PathBuf};

use peroun_config::locations::{managed_dirs, memory_dir, roots};
use peroun_paths::{Env, Os};

fn env_with(os: Os, home: &Path, vars: &[(&str, &str)]) -> Env {
    Env {
        os,
        home: home.to_path_buf(),
        vars: vars
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect::<HashMap<_, _>>(),
        path: Vec::new(),
    }
}

// Windows folders are compared with either separator, so the test reads the same on every host.
fn windows_text(paths: &[PathBuf]) -> Vec<String> {
    paths
        .iter()
        .map(|p| p.to_string_lossy().replace('/', "\\"))
        .collect()
}

#[test]
fn roots_follow_the_config_dir() {
    let home = Path::new("/fake-home/alpha");
    let custom = Path::new("/fake-config/elsewhere");
    let project = Path::new("/fake-work/../fake-work/beta");

    let set = env_with(
        Os::Linux,
        home,
        &[("CLAUDE_CONFIG_DIR", "/fake-config/elsewhere")],
    );
    let r = roots(&set, Some(project));
    assert_eq!(r.config, custom);
    assert_eq!(
        r.project.as_deref(),
        Some(project),
        "the project is kept as given"
    );
    assert_eq!(r.managed, managed_dirs(&set));
    assert_eq!(r.config, peroun_paths::claude_home(&set));

    let empty = env_with(Os::Macos, home, &[("CLAUDE_CONFIG_DIR", "")]);
    let r = roots(&empty, None);
    assert_eq!(r.config, home.join(".claude"));
    assert_eq!(r.project, None);
    assert_eq!(r.managed, managed_dirs(&empty));

    let unset = env_with(Os::Linux, home, &[]);
    let r = roots(&unset, Some(project));
    assert_eq!(r.config, home.join(".claude"));
    assert_eq!(r.config, peroun_paths::claude_home(&unset));
    assert_eq!(r.project, Some(project.to_path_buf()));
}

#[test]
fn managed_folders_per_system() {
    let home = Path::new("/fake-home/alpha");
    let mac = managed_dirs(&env_with(Os::Macos, home, &[]));
    assert_eq!(
        mac,
        vec![PathBuf::from("/Library/Application Support/ClaudeCode")]
    );
    let linux = managed_dirs(&env_with(Os::Linux, home, &[]));
    assert_eq!(linux, vec![PathBuf::from("/etc/claude-code")]);

    let set = env_with(
        Os::Windows,
        home,
        &[
            ("ProgramFiles", "D:\\Fake Programs"),
            ("ProgramData", "D:\\FakeData"),
        ],
    );
    assert_eq!(
        windows_text(&managed_dirs(&set)),
        ["D:\\Fake Programs\\ClaudeCode", "D:\\FakeData\\ClaudeCode",]
    );

    let cased = env_with(
        Os::Windows,
        home,
        &[
            ("PROGRAMFILES", "E:\\Fake Upper"),
            ("programdata", "E:\\fake lower"),
        ],
    );
    assert_eq!(
        windows_text(&managed_dirs(&cased)),
        ["E:\\Fake Upper\\ClaudeCode", "E:\\fake lower\\ClaudeCode",]
    );

    let unset = env_with(Os::Windows, home, &[]);
    assert_eq!(
        windows_text(&managed_dirs(&unset)),
        [
            "C:\\Program Files\\ClaudeCode",
            "C:\\ProgramData\\ClaudeCode",
        ]
    );
}

fn slug_of(dir: &Path, config: &Path) -> String {
    let rest = dir
        .strip_prefix(config.join("projects"))
        .unwrap_or_else(|_| panic!("{} is under <config>/projects", dir.display()));
    let parts: Vec<String> = rest
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    assert_eq!(parts.len(), 2, "<slug>/memory: {parts:?}");
    assert_eq!(parts[1], "memory");
    parts[0].clone()
}

#[test]
fn memory_dir_uses_the_slug() {
    let config = Path::new("/fake-config/dot-claude");
    let dir = memory_dir(config, Path::new("/private/tmp/alpha/beta-project"));
    assert_eq!(
        dir,
        config
            .join("projects")
            .join("-private-tmp-alpha-beta-project")
            .join("memory")
    );

    let windows = memory_dir(config, Path::new("C:\\Users\\fake\\my_proj.v2"));
    assert_eq!(slug_of(&windows, config), "C--Users-fake-my-proj-v2");

    let as_given = memory_dir(config, Path::new("/tmp/alpha"));
    assert_eq!(
        slug_of(&as_given, config),
        "-tmp-alpha",
        "no link is resolved here"
    );

    let wide = memory_dir(config, Path::new("/fake work/caf\u{e9} 1"));
    assert_eq!(slug_of(&wide, config), "-fake-work-caf--1");
}
