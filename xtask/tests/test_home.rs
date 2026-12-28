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

// The other agents' homes, system files and config file, each inside the test home.
const OTHERS: [&str; 11] = [
    "CODEX_HOME",
    "COPILOT_HOME",
    "VIBE_HOME",
    "OPENCODE_CONFIG",
    "GEMINI_CLI_HOME",
    "GEMINI_CLI_SYSTEM_SETTINGS_PATH",
    "GEMINI_CLI_SYSTEM_DEFAULTS_PATH",
    "QWEN_HOME",
    "QWEN_CODE_SYSTEM_SETTINGS_PATH",
    "QWEN_CODE_SYSTEM_DEFAULTS_PATH",
    "KIMI_CODE_HOME",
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
    let want: BTreeSet<&str> = NINE.iter().chain(OTHERS.iter()).copied().collect();
    assert_eq!(names, want, "{vars:?}");
    assert_eq!(vars.len(), want.len(), "each variable once: {vars:?}");
    let folder: PathBuf = root.join("target").join("test-home").join("4242");
    for (name, value) in &vars {
        if NINE.contains(name) {
            assert_eq!(value, &folder, "{name}");
        } else {
            assert!(
                value.starts_with(&folder),
                "{name} points into the test home: {value:?}"
            );
        }
    }
    for name in KEPT {
        assert!(!names.contains(name), "{name} is inherited unchanged");
    }

    let one = test_home_env(root, 1);
    let two = test_home_env(root, 2);
    assert_ne!(one[0].1, two[0].1, "each process has its own folder");
    let home = |vars: &[(&str, PathBuf)], n: &str| -> bool {
        let folder = root.join("target").join("test-home").join(n);
        vars.iter().all(|(name, v)| {
            if NINE.contains(name) {
                v.ends_with(format!("test-home/{n}"))
            } else {
                v.starts_with(&folder)
            }
        })
    };
    assert!(home(&one, "1"), "{one:?}");
    assert!(home(&two, "2"), "{two:?}");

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
