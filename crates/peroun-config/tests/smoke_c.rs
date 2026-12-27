// The stubs of lane C; its first test author deletes this file.
#![allow(unused_imports)]

use std::path::PathBuf;

use peroun_config::scan::*;
use peroun_config::*;

fn found(level: Level, name: &str) -> Found {
    Found {
        level,
        kind: ItemKind::Agent,
        name: name.to_string(),
        path: PathBuf::from(format!("/fake/{name}.md")),
        description: None,
        problem: None,
        outside: false,
    }
}

#[test]
fn smoke_c_scan_stubs() {
    let roots = Roots {
        config: PathBuf::from("/fake-config/dot-claude"),
        managed: vec![PathBuf::from("/fake-managed")],
        project: Some(PathBuf::from("/fake-work/alpha")),
    };
    let got = scan(&roots);
    assert!(got.items.is_empty());
    assert_eq!((got.truncated, got.unreadable), (0, 0));
    assert_eq!(stamp(&roots), "");
    let items = [
        found(Level::User, "fake-a"),
        found(Level::Project, "fake-a"),
    ];
    let shadows = shadowed(&items);
    assert_eq!(shadows.len(), 2);
    assert!(shadows.iter().all(Option::is_none));
}
