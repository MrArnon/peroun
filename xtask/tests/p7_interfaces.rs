use std::process::Command;

use xtask::check::step_names;

const NEW_STEPS: [&str; 4] = ["references", "image pins", "unsafe code", "brand files"];

#[test]
fn gate_lists_the_new_steps() {
    let full = step_names(false);
    let fast = step_names(true);
    for step in NEW_STEPS {
        assert!(full.contains(&step), "the full gate runs {step}: {full:?}");
        assert!(fast.contains(&step), "the fast gate runs {step}: {fast:?}");
    }
    assert!(full.contains(&"notices"), "{full:?}");
    assert!(full.contains(&"coverage"), "{full:?}");
    assert!(!fast.contains(&"coverage"), "{fast:?}");
}

#[test]
fn apt_repo_is_a_command() {
    let out = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("help")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("xtask runs");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        text.lines().any(|line| line
            .trim_start()
            .starts_with("apt-repo <version> <folder> <out> [--date D]")),
        "the usage text lists apt-repo:\n{text}"
    );
}
