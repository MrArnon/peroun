use std::fs;
use std::path::{Path, PathBuf};

use peroun_lib::{
    EntryFacts, OpenAction, PathRefusal, ResolvedPaths, entry_facts, has_bookmark_magic, is_inside,
    names_a_stream, open_action, resolve_path,
};

const FILE: EntryFacts = EntryFacts {
    is_file: true,
    executable: false,
    alias: false,
};

fn action(name: &str) -> OpenAction {
    open_action(Path::new(name), FILE)
}

#[test]
fn document_types_open_case_insensitively() {
    for name in [
        "notes.txt",
        "X.TXT",
        "README.md",
        "report.PDF",
        "photo.jpeg",
        "data.json",
        "Cargo.lock",
        "main.rs",
        "App.tsx",
        "style.css",
        "sheet.xlsx",
        "deck.pptx",
        "nb.ipynb",
        "pic.HEIC",
        "dir.with.dots/file.yaml",
    ] {
        assert_eq!(action(name), OpenAction::Open, "{name}");
    }
}

#[test]
fn everything_else_reveals() {
    for name in [
        "Makefile",
        "x.txt.",
        "x.txt ",
        "x.",
        ".bashrc",
        "page.html",
        "page.HTM",
        "p.xhtml",
        "img.svg",
        "a.mht",
        "a.webarchive",
        "a.js",
        "a.mjs",
        "a.py",
        "a.pyw",
        "a.sh",
        "a.exe",
        "a.rdp",
        "a.library-ms",
        "a.mobileconfig",
        "a.inetloc",
        "a.docm",
        "a.xlsm",
        "a.app",
        "a.command",
        "a.dmg",
        "a.lnk",
        "a.url",
        "a.txt.exe",
    ] {
        assert_eq!(action(name), OpenAction::Reveal, "{name}");
    }
}

#[test]
fn executables_directories_and_aliases_reveal() {
    let exec = EntryFacts {
        executable: true,
        ..FILE
    };
    let alias = EntryFacts {
        alias: true,
        ..FILE
    };
    let dir = EntryFacts {
        is_file: false,
        ..FILE
    };
    assert_eq!(
        open_action(Path::new("notes.txt"), exec),
        OpenAction::Reveal
    );
    assert_eq!(
        open_action(Path::new("notes.txt"), alias),
        OpenAction::Reveal
    );
    assert_eq!(open_action(Path::new("src.txt"), dir), OpenAction::Reveal);
    assert_eq!(
        open_action(Path::new("Thing.bundle"), dir),
        OpenAction::Reveal
    );
}

#[test]
fn alias_magic_file_reveals() {
    let tmp = tempfile::tempdir().unwrap();
    let alias = tmp.path().join("notes.txt");
    let mut bytes = b"book\0\0\0\0mark".to_vec();
    bytes.extend_from_slice(&[0; 64]);
    fs::write(&alias, bytes).unwrap();
    let plain = tmp.path().join("plain.txt");
    fs::write(&plain, "book mark").unwrap();
    let short = tmp.path().join("short.txt");
    fs::write(&short, "book").unwrap();
    assert!(has_bookmark_magic(&alias));
    assert!(!has_bookmark_magic(&plain) && !has_bookmark_magic(&short));
    let facts = entry_facts(&alias, &fs::metadata(&alias).unwrap());
    assert!(facts.alias);
    assert_eq!(open_action(&alias, facts), OpenAction::Reveal);
    let plain_facts = entry_facts(&plain, &fs::metadata(&plain).unwrap());
    assert_eq!(open_action(&plain, plain_facts), OpenAction::Open);
}

#[test]
fn stream_names_are_detected() {
    assert!(!names_a_stream(r"C:\work\notes.txt"));
    assert!(!names_a_stream(r"\\?\C:\work\notes.txt"));
    assert!(!names_a_stream(r"\\?\UNC\server\share\notes.txt"));
    assert!(names_a_stream(r"C:\work\notes.txt:x.exe:$DATA"));
    assert!(names_a_stream(r"\\?\C:\work\notes.txt:hidden"));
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
    assert!(resolve_path(&links, [], &[], None, cwd, "a.txt").is_err());
    assert!(resolve_path(&links, ["/somewhere/else"], &[], None, cwd, "a.txt").is_err());
    assert!(resolve_path(&links, [cwd], &[], None, "relative/dir", "a.txt").is_err());
    assert!(links.is_empty());
}

#[test]
fn only_resolved_paths_pass_the_check() {
    let (tmp, root) = layout();
    let links = ResolvedPaths::new(8);
    let cwd = root.to_str().unwrap();
    let shown = resolve_path(&links, [cwd], &[], None, cwd, "a.txt")
        .unwrap()
        .unwrap();
    assert_eq!(
        links.check(&shown),
        Ok(fs::canonicalize(root.join("a.txt")).unwrap())
    );
    let outside = fs::canonicalize(tmp.path().join("outside.txt")).unwrap();
    assert_eq!(
        links.check(outside.to_str().unwrap()),
        Err(PathRefusal::NotResolved)
    );
    assert_eq!(
        resolve_path(&links, [cwd], &[], None, cwd, "../outside.txt"),
        Ok(None)
    );
    assert_eq!(
        resolve_path(&links, [cwd], &[], None, cwd, "missing.txt"),
        Ok(None)
    );
    assert_eq!(links.len(), 1);
}

#[test]
fn check_refuses_a_removed_file() {
    let (_tmp, root) = layout();
    let links = ResolvedPaths::new(8);
    let cwd = root.to_str().unwrap();
    let shown = resolve_path(&links, [cwd], &[], None, cwd, "a.txt")
        .unwrap()
        .unwrap();
    fs::remove_file(root.join("a.txt")).unwrap();
    assert_eq!(links.check(&shown), Err(PathRefusal::NotFound));
}

#[cfg(unix)]
#[test]
fn check_refuses_a_file_swapped_for_a_link_outside() {
    let (tmp, root) = layout();
    let links = ResolvedPaths::new(8);
    let cwd = root.to_str().unwrap();
    let shown = resolve_path(&links, [cwd], &[], None, cwd, "a.txt")
        .unwrap()
        .unwrap();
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

#[cfg(target_os = "macos")]
#[test]
fn finder_alias_flag_reveals() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("notes.txt");
    fs::write(&file, "not a bookmark").unwrap();
    let mut info = [0u8; 32];
    info[8] = 0x80;
    let hex: String = info.iter().map(|b| format!("{b:02x}")).collect();
    let status = std::process::Command::new("/usr/bin/xattr")
        .args(["-wx", "com.apple.FinderInfo", &hex])
        .arg(&file)
        .status()
        .unwrap();
    assert!(status.success());
    let facts = entry_facts(&file, &fs::metadata(&file).unwrap());
    assert!(facts.alias);
    assert_eq!(open_action(&file, facts), OpenAction::Reveal);
}
