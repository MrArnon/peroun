use std::fs;
use std::path::Path;
use std::process::Command;

use xtask::brand::{FAVICON_LINK, scan};
use xtask::references::Finding;

const MARK: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 16 16\">\n\
                    <path d=\"M2 2h12v12H2z\"/>\n</svg>\n";

fn page(head: &str) -> String {
    format!("<!doctype html>\n<html>\n<head>\n{head}\n</head>\n<body></body>\n</html>\n")
}

fn repo(overrides: &[(&str, String)]) -> tempfile::TempDir {
    let mut files: Vec<(String, String)> = vec![
        ("brand/mark.svg".into(), MARK.into()),
        ("app/ui/public/favicon.svg".into(), MARK.into()),
        ("app/ui/index.html".into(), page(FAVICON_LINK)),
        ("app/ui/demo.html".into(), page(FAVICON_LINK)),
    ];
    for (path, text) in overrides {
        files.retain(|(p, _)| p != path);
        files.push(((*path).into(), text.clone()));
    }
    let dir = tempfile::tempdir().unwrap();
    for (path, text) in &files {
        let full = dir.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, text).unwrap();
    }
    for args in [&["init", "-q"][..], &["add", "-A"][..]] {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir.path())
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?} failed");
    }
    dir
}

fn findings(overrides: &[(&str, String)]) -> Vec<Finding> {
    let dir = repo(overrides);
    scan(dir.path()).unwrap()
}

fn rules(found: &[Finding]) -> Vec<&str> {
    found.iter().map(|f| f.rule.as_str()).collect()
}

#[test]
fn favicon_is_the_mark() {
    assert_eq!(findings(&[]), vec![]);

    let crlf = MARK.replace('\n', "\r\n");
    assert_eq!(
        findings(&[("app/ui/public/favicon.svg", crlf.clone())]),
        vec![]
    );
    assert_eq!(findings(&[("brand/mark.svg", crlf)]), vec![]);

    let changed = MARK.replace("M2 2", "M3 2");
    let found = findings(&[("app/ui/public/favicon.svg", changed)]);
    assert_eq!(rules(&found), vec!["favicon is not the brand mark"]);
}

#[test]
fn template_files_are_found() {
    let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\"/>\n".to_string();
    for path in ["app/ui/public/vite.svg", "docs/react.svg"] {
        let found = findings(&[(path, svg.clone())]);
        assert_eq!(rules(&found), vec!["template file"], "{path}");
        assert_eq!(found[0].path, path);
    }

    let head = format!("{FAVICON_LINK}\n<link rel=\"mask-icon\" href=\"/tauri.svg\" />");
    let found = findings(&[("app/ui/index.html", page(&head))]);
    assert_eq!(rules(&found), vec!["template file"]);
    assert_eq!(found[0].path, "app/ui/index.html");
    assert_eq!(found[0].line, 5);
}

#[test]
fn html_links_the_favicon() {
    let found = findings(&[("app/ui/index.html", page("<title>Sample</title>"))]);
    assert_eq!(rules(&found), vec!["no favicon link"]);
    assert_eq!(found[0].path, "app/ui/index.html");
    assert_eq!(
        findings(&[("app/ui/index.html", page(FAVICON_LINK))]),
        vec![]
    );
}

#[test]
fn the_repository_has_no_template_files() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let found = scan(root).unwrap();
    assert!(found.is_empty(), "{found:?}");
}
