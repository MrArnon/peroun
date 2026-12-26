use tempfile::TempDir;
use xtask::lsp::{INSTALLS, Install, Installer, run};

fn is_semver_like(version: &str) -> bool {
    let parts: Vec<&str> = version.split('.').collect();
    parts.len() >= 2
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

fn loose(version: &str) -> bool {
    let v = version.trim();
    v.is_empty()
        || v != version
        || v == "*"
        || v.eq_ignore_ascii_case("latest")
        || v.chars().any(|c| "^~<>=*|, ".contains(c))
        || v.split('.').any(|p| p.eq_ignore_ascii_case("x"))
}

fn describe(entry: &Install) -> String {
    format!("{} {}@{}", entry.group, entry.package, entry.version)
}

#[test]
fn lsp_installs_are_pinned() {
    assert!(!INSTALLS.is_empty());
    for entry in INSTALLS {
        assert!(!entry.group.is_empty(), "{}", describe(entry));
        assert!(!entry.package.is_empty(), "{}", describe(entry));
        assert!(
            !loose(entry.version),
            "{} has no exact version",
            describe(entry)
        );
        if matches!(entry.installer, Installer::Npm | Installer::Dotnet) {
            assert!(
                is_semver_like(entry.version),
                "{} is not digits and dots",
                describe(entry)
            );
        }
    }

    for row in peroun_lsp::languages::rows() {
        assert!(
            INSTALLS.iter().any(|entry| entry.group == row.group),
            "group {} has no install entry",
            row.group
        );
    }

    let python: Vec<&Install> = INSTALLS.iter().filter(|e| e.group == "python").collect();
    assert_eq!(python.len(), 1, "python entries");
    assert!(matches!(python[0].installer, Installer::Npm));
    assert_eq!(python[0].package, "basedpyright");
    assert_eq!(python[0].version, "1.40.2");
}

#[test]
fn unknown_groups_are_refused() {
    let root = TempDir::new().unwrap();
    let err = run(root.path(), &["--install", "cobol"]).expect_err("cobol was accepted");
    assert!(
        err.contains("cobol"),
        "error does not name the group: {err}"
    );
    assert!(
        !root.path().join("target/lsp-servers/cobol").exists(),
        "a folder was made for an unknown group"
    );
}
