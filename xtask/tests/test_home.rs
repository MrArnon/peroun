use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use xtask::check::test_home_env;

const NINE: [&str; 9] = [
    "HOME",
    "USERPROFILE",
    "CLAUDE_CONFIG_DIR",
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
    "XDG_CACHE_HOME",
    "XDG_STATE_HOME",
    "APPDATA",
    "LOCALAPPDATA",
];

const KEPT: [&str; 3] = ["CARGO_HOME", "RUSTUP_HOME", "RUSTUP_TOOLCHAIN"];

// The lines of `text` within `reach` lines of a line holding `marker`.
fn near(text: &str, marker: &str, reach: usize) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.contains(marker))
        .map(|(i, _)| {
            let from = i.saturating_sub(reach);
            let to = (i + reach + 1).min(lines.len());
            lines[from..to].join("\n")
        })
        .collect()
}

#[test]
fn tests_run_with_their_own_home() {
    let root = Path::new("/fake-root/peroun");
    let vars = test_home_env(root, 4242);
    let names: BTreeSet<&str> = vars.iter().map(|(n, _)| *n).collect();
    assert_eq!(names, BTreeSet::from(NINE), "{vars:?}");
    assert_eq!(vars.len(), NINE.len(), "each variable once: {vars:?}");
    let folder: PathBuf = root.join("target").join("test-home").join("4242");
    for (name, value) in &vars {
        assert_eq!(value, &folder, "{name}");
    }
    for name in KEPT {
        assert!(!names.contains(name), "{name} is inherited unchanged");
    }

    let one = test_home_env(root, 1);
    let two = test_home_env(root, 2);
    assert_ne!(one[0].1, two[0].1, "each process has its own folder");
    assert!(one.iter().all(|(_, v)| v.ends_with("test-home/1")));
    assert!(two.iter().all(|(_, v)| v.ends_with("test-home/2")));

    let source = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/check.rs"))
        .expect("xtask/src/check.rs reads");
    for marker in ["\"nextest\"", "test:run"] {
        let places = near(&source, marker, 25);
        assert!(!places.is_empty(), "check.rs names the {marker} step");
        assert!(
            places.iter().any(|p| p.contains("test_home")),
            "the {marker} step runs with the test home's variables"
        );
    }
}
