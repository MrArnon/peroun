use std::fs;
use std::path::Path;

use xtask::check::nextest_invocations;

fn source(rel: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

// The lines of `text` within `reach` lines of the first line holding `marker`.
fn near<'a>(text: &'a str, marker: &str, reach: usize) -> Vec<&'a str> {
    let lines: Vec<&str> = text.lines().collect();
    let at = lines
        .iter()
        .position(|l| l.contains(marker))
        .unwrap_or_else(|| panic!("check.rs names {marker}"));
    lines[at.saturating_sub(reach)..(at + reach + 1).min(lines.len())].to_vec()
}

#[test]
fn page_policy_run_is_in_the_gate() {
    let check = source("src/check.rs");
    let run = near(&check, "binary(page_policy)", 30).join("\n");
    for needle in [
        "nextest",
        "\"-p\"",
        "\"peroun\"",
        "tauri/custom-protocol",
        "--no-tests=pass",
        "--locked",
        "TAURI_CONFIG",
        "frontendDist",
        "index.html",
        "test_home",
    ] {
        assert!(
            run.contains(needle),
            "the page policy run names {needle}:\n{run}"
        );
    }
    let config = near(&check, "frontendDist", 6).join("\n");
    assert!(
        config.contains("\"build\""),
        "TAURI_CONFIG sets the build key: {config}"
    );
    for word in ["devUrl", "beforeBuildCommand", "dist\""] {
        assert!(
            !config.contains(word),
            "TAURI_CONFIG names only the page: {config}"
        );
    }
    assert!(
        check.matches("binary(page_policy)").count() == 1,
        "one page policy run"
    );

    let runs: Vec<Vec<String>> = nextest_invocations()
        .iter()
        .map(|run| run.iter().map(|a| a.to_string()).collect())
        .collect();
    assert_eq!(
        runs.len(),
        2,
        "the two test runs stay as they are: {runs:?}"
    );
    for args in &runs {
        let text = args.join(" ");
        assert!(!text.contains("custom-protocol"), "{text}");
        assert!(!text.contains("page_policy"), "{text}");
    }
    let coverage = source("src/llvm_cov.rs");
    for word in ["page_policy", "custom-protocol", "TAURI_CONFIG"] {
        assert!(
            !coverage.contains(word),
            "the coverage runs leave out {word}"
        );
    }
}
