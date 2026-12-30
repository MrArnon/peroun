use std::fs;
use std::process::Command;

struct Release<'a> {
    tag: &'a str,
    prerelease: bool,
    draft: bool,
}

const fn pre(tag: &str) -> Release<'_> {
    Release {
        tag,
        prerelease: true,
        draft: false,
    }
}

const fn full(tag: &str) -> Release<'_> {
    Release {
        tag,
        prerelease: false,
        draft: false,
    }
}

struct Outcome {
    marked: String,
    warnings: String,
}

fn mark_latest(releases: &[Release<'_>], latest: &str, ancestors: &[&str], head: &str) -> Outcome {
    let dir = tempfile::tempdir().unwrap();
    let list: Vec<serde_json::Value> = releases
        .iter()
        .map(|r| {
            serde_json::json!({
                "tagName": r.tag,
                "isPrerelease": r.prerelease,
                "isDraft": r.draft,
            })
        })
        .collect();
    let releases_file = dir.path().join("releases.json");
    fs::write(&releases_file, serde_json::to_string(&list).unwrap()).unwrap();
    let ancestors_file = dir.path().join("ancestors.txt");
    fs::write(&ancestors_file, ancestors.join("\n")).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("mark-latest")
        .arg("--releases")
        .arg(&releases_file)
        .args(["--latest", latest])
        .arg("--ancestors")
        .arg(&ancestors_file)
        .args(["--changelog-version", head])
        .output()
        .unwrap();
    let warnings = String::from_utf8(out.stderr).unwrap();
    assert!(out.status.success(), "{warnings}");
    Outcome {
        marked: String::from_utf8(out.stdout).unwrap().trim().to_string(),
        warnings,
    }
}

#[test]
fn an_older_merged_prerelease_is_not_marked_over_a_newer_latest() {
    let out = mark_latest(
        &[full("v1.1.0"), pre("v1.0.1")],
        "v1.1.0",
        &["v1.0.1", "v1.1.0"],
        "1.1.0",
    );
    assert_eq!(out.marked, "");
}

#[test]
fn an_equal_version_is_not_marked() {
    let out = mark_latest(&[pre("v1.0.0")], "v1.0.0", &["v1.0.0"], "1.0.0");
    assert_eq!(out.marked, "");
}

#[test]
fn the_first_latest_is_marked_with_none_yet() {
    let out = mark_latest(
        &[pre("v1.0.0"), pre("v0.12.0")],
        "none",
        &["v0.12.0", "v1.0.0"],
        "1.0.0",
    );
    assert_eq!(out.marked, "v1.0.0");
}

#[test]
fn a_newer_merged_prerelease_is_marked() {
    let out = mark_latest(
        &[pre("v1.1.0"), full("v1.0.0")],
        "v1.0.0",
        &["v1.0.0", "v1.1.0"],
        "1.1.0",
    );
    assert_eq!(out.marked, "v1.1.0");
    assert_eq!(out.warnings, "");
}

#[test]
fn versions_compare_as_numbers() {
    let out = mark_latest(
        &[pre("v1.10.0"), pre("v1.9.0")],
        "v1.8.0",
        &["v1.9.0", "v1.10.0"],
        "1.10.0",
    );
    assert_eq!(out.marked, "v1.10.0");
    let out = mark_latest(&[pre("v1.10.0")], "v1.9.0", &["v1.10.0"], "1.10.0");
    assert_eq!(out.marked, "v1.10.0");
    let out = mark_latest(&[pre("v1.9.0")], "v1.10.0", &["v1.9.0"], "1.10.0");
    assert_eq!(out.marked, "");
}

#[test]
fn drafts_are_skipped() {
    let draft = Release {
        tag: "v2.0.0",
        prerelease: true,
        draft: true,
    };
    let out = mark_latest(
        &[draft, pre("v1.1.0")],
        "v1.0.0",
        &["v1.1.0", "v2.0.0"],
        "2.0.0",
    );
    assert_eq!(out.marked, "v1.1.0");
}

#[test]
fn tags_off_main_are_skipped() {
    let out = mark_latest(
        &[pre("v1.2.0"), pre("v1.1.0")],
        "v1.0.0",
        &["v1.0.0", "v1.1.0"],
        "1.1.0",
    );
    assert_eq!(out.marked, "v1.1.0");
    let out = mark_latest(&[pre("v1.2.0")], "v1.0.0", &["v1.0.0"], "1.1.0");
    assert_eq!(out.marked, "");
    assert_eq!(out.warnings, "");
}

#[test]
fn a_squash_merged_tag_gets_the_warning() {
    let out = mark_latest(
        &[pre("v1.1.0"), full("v1.0.0")],
        "v1.0.0",
        &["v1.0.0"],
        "1.1.0",
    );
    assert_eq!(out.marked, "");
    assert_eq!(out.warnings.lines().count(), 1, "{}", out.warnings);
    assert!(out.warnings.contains("v1.1.0"), "{}", out.warnings);
}

#[test]
fn only_plain_version_tags_count() {
    let out = mark_latest(
        &[pre("v1.2.0-rc.1"), pre("apt"), pre("v1.2"), pre("1.2.0")],
        "v1.0.0",
        &["v1.2.0-rc.1", "apt", "v1.2", "1.2.0"],
        "1.2.0",
    );
    assert_eq!(out.marked, "");
}
