use std::fs;
use std::path::{Path, PathBuf};

use peroun_lib::{OpenAction, PathRefusal, ResolvedPaths, is_inside, open_action, resolve_path};

#[test]
fn plain_documents_open() {
    for name in [
        "notes.txt",
        "README.md",
        "report.PDF",
        "photo.jpeg",
        "Makefile",
        "data.json",
    ] {
        assert_eq!(
            open_action(Path::new(name), true, false),
            OpenAction::Open,
            "{name}"
        );
    }
}

#[test]
fn risky_extensions_reveal_case_insensitively() {
    for name in [
        "a.app",
        "a.sh",
        "a.PY",
        "a.Js",
        "a.mjs",
        "a.exe",
        "a.BAT",
        "a.ps1",
        "a.jar",
        "a.command",
        "a.desktop",
        "a.AppImage",
        "a.dmg",
        "a.lnk",
        "a.url",
        "a.webloc",
        "a.scpt",
        "a.workflow",
        "a.hta",
        "a.wsf",
        "a.cpl",
        "a.tar.sh",
        "run.exe.",
        "run.exe ",
    ] {
        assert_eq!(
            open_action(Path::new(name), true, false),
            OpenAction::Reveal,
            "{name}"
        );
    }
}

#[test]
fn executables_directories_and_specials_reveal() {
    assert_eq!(
        open_action(Path::new("tool"), true, true),
        OpenAction::Reveal
    );
    assert_eq!(
        open_action(Path::new("notes.txt"), true, true),
        OpenAction::Reveal
    );
    assert_eq!(
        open_action(Path::new("src"), false, false),
        OpenAction::Reveal
    );
    assert_eq!(
        open_action(Path::new("Thing.bundle"), false, false),
        OpenAction::Reveal
    );
}

#[test]
fn containment_compares_components() {
    let base = Path::new("/a/b");
    assert!(is_inside(Path::new("/a/b"), base));
    assert!(is_inside(Path::new("/a/b/c.txt"), base));
    assert!(!is_inside(Path::new("/a/bc"), base));
    assert!(!is_inside(Path::new("/a/bc/d.txt"), base));
    assert!(!is_inside(Path::new("/a"), base));
}

#[cfg(windows)]
#[test]
fn containment_accepts_verbatim_and_plain_forms() {
    let root = Path::new(r"\\?\C:\work\repo");
    assert!(is_inside(Path::new(r"\\?\C:\work\repo\a.txt"), root));
    assert!(is_inside(Path::new(r"C:\work\repo\a.txt"), root));
    assert!(!is_inside(Path::new(r"\\?\C:\work\repository\a.txt"), root));
}

fn layout() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("a.txt"), "a").unwrap();
    fs::write(tmp.path().join("outside.txt"), "out").unwrap();
    (tmp, root)
}

#[test]
fn resolve_requires_a_session_folder() {
    let (_tmp, root) = layout();
    let links = ResolvedPaths::new(8);
    let cwd = root.to_str().unwrap();
    assert!(resolve_path(&links, [], cwd, "a.txt").is_err());
    assert!(resolve_path(&links, ["/somewhere/else"], cwd, "a.txt").is_err());
    assert!(resolve_path(&links, [cwd], "relative/dir", "a.txt").is_err());
    assert!(links.is_empty());
}

#[test]
fn only_resolved_paths_pass_the_check() {
    let (tmp, root) = layout();
    let links = ResolvedPaths::new(8);
    let cwd = root.to_str().unwrap();
    let shown = resolve_path(&links, [cwd], cwd, "a.txt").unwrap().unwrap();
    assert_eq!(
        links.check(&shown),
        Ok(fs::canonicalize(root.join("a.txt")).unwrap())
    );
    let outside = fs::canonicalize(tmp.path().join("outside.txt")).unwrap();
    assert_eq!(
        links.check(outside.to_str().unwrap()),
        Err(PathRefusal::NotResolved)
    );
    assert_eq!(resolve_path(&links, [cwd], cwd, "../outside.txt"), Ok(None));
    assert_eq!(resolve_path(&links, [cwd], cwd, "missing.txt"), Ok(None));
    assert_eq!(links.len(), 1);
}

#[test]
fn check_refuses_a_removed_file() {
    let (_tmp, root) = layout();
    let links = ResolvedPaths::new(8);
    let cwd = root.to_str().unwrap();
    let shown = resolve_path(&links, [cwd], cwd, "a.txt").unwrap().unwrap();
    fs::remove_file(root.join("a.txt")).unwrap();
    assert_eq!(links.check(&shown), Err(PathRefusal::NotFound));
}

#[cfg(unix)]
#[test]
fn check_refuses_a_file_swapped_for_a_link_outside() {
    let (tmp, root) = layout();
    let links = ResolvedPaths::new(8);
    let cwd = root.to_str().unwrap();
    let shown = resolve_path(&links, [cwd], cwd, "a.txt").unwrap().unwrap();
    fs::remove_file(root.join("a.txt")).unwrap();
    std::os::unix::fs::symlink(tmp.path().join("outside.txt"), root.join("a.txt")).unwrap();
    assert_eq!(links.check(&shown), Err(PathRefusal::Outside));
}

#[test]
fn resolved_set_is_bounded() {
    let (_tmp, root) = layout();
    let links = ResolvedPaths::new(2);
    let real_root = fs::canonicalize(&root).unwrap();
    for name in ["a.txt", "b.txt", "c.txt"] {
        fs::write(root.join(name), name).unwrap();
        let path = real_root.join(name).to_str().unwrap().to_string();
        links.remember(path, real_root.clone());
    }
    assert_eq!(links.len(), 2);
    let first = real_root.join("a.txt");
    assert_eq!(
        links.check(first.to_str().unwrap()),
        Err(PathRefusal::NotResolved)
    );
    assert!(
        links
            .check(real_root.join("c.txt").to_str().unwrap())
            .is_ok()
    );
}

#[test]
fn refusals_carry_no_path_text() {
    for e in [
        PathRefusal::NotResolved,
        PathRefusal::Outside,
        PathRefusal::NotFound,
    ] {
        let text = e.to_string();
        assert!(!text.contains('/') && !text.contains('\\'), "{text}");
    }
}

#[test]
fn webview_gets_no_opener_or_shell_permissions() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities");
    for entry in fs::read_dir(dir).unwrap() {
        let text = fs::read_to_string(entry.unwrap().path()).unwrap();
        assert!(!text.contains("opener:"), "opener permission granted");
        assert!(!text.contains("shell:"), "shell permission granted");
    }
}
