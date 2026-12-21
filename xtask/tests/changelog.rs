use std::fs;
use std::path::Path;

use tempfile::TempDir;
use xtask::assemble_changelog;

const BASE: &str = "# Changelog\n\nAll notable changes are listed here.\n\n## [Unreleased]\n\n## [0.1.0] - 2026-01-01\n\n### Added\n\n- initial release\n";

fn fragment(dir: &Path, name: &str, body: &str) {
    fs::write(dir.join(name), body).unwrap();
}

fn pos(haystack: &str, needle: &str) -> usize {
    haystack
        .find(needle)
        .unwrap_or_else(|| panic!("{needle:?} not found in:\n{haystack}"))
}

#[test]
fn changelog_groups_fragments_in_order() {
    let tmp = TempDir::new().unwrap();
    fragment(tmp.path(), "z.security.md", "- patched a hole\n");
    fragment(tmp.path(), "m.removed.md", "- dropped legacy flag\n");
    fragment(tmp.path(), "k.fixed.md", "- fixed a crash\n");
    fragment(tmp.path(), "b.added.md", "- added b\n");
    fragment(tmp.path(), "a.added.md", "- added a\n");
    fragment(tmp.path(), "c.changed.md", "- changed c\n");

    let out = assemble_changelog(tmp.path(), "0.2.0", "2026-02-03", BASE);

    let added = pos(&out, "### Added\n\n- added a\n- added b\n");
    let changed = pos(&out, "### Changed\n\n- changed c\n");
    let fixed = pos(&out, "### Fixed\n\n- fixed a crash\n");
    let removed = pos(&out, "### Removed\n\n- dropped legacy flag\n");
    let security = pos(&out, "### Security\n\n- patched a hole\n");
    assert!(added < changed && changed < fixed && fixed < removed && removed < security);
}

#[test]
fn changelog_inserts_below_unreleased() {
    let tmp = TempDir::new().unwrap();
    fragment(tmp.path(), "feature.added.md", "- added x\n");
    fragment(tmp.path(), "bug.fixed.md", "- fixed y\n");

    let out = assemble_changelog(tmp.path(), "1.0.0", "2026-02-03", BASE);

    assert!(out.starts_with(
        "# Changelog\n\nAll notable changes are listed here.\n\n## [Unreleased]\n\n## [1.0.0] - 2026-02-03\n\n### Added\n\n- added x\n"
    ));
    assert_eq!(out.matches("## [Unreleased]").count(), 1);
    let new = pos(&out, "## [1.0.0] - 2026-02-03");
    let old = pos(&out, "## [0.1.0] - 2026-01-01");
    assert!(new < old);
    assert!(out.contains("- initial release\n"));
    assert!(!out.contains("### Changed"));
    assert!(!out.contains("### Removed"));
    assert!(!out.contains("### Security"));
}

#[test]
fn changelog_ignores_unknown_kind() {
    let tmp = TempDir::new().unwrap();
    fragment(tmp.path(), "good.added.md", "- kept entry\n");
    fragment(tmp.path(), "odd.weird.md", "- unknown kind entry\n");
    fragment(tmp.path(), "notes.txt", "- not a fragment entry\n");

    let out = assemble_changelog(tmp.path(), "0.3.0", "2026-03-04", BASE);

    assert!(out.contains("- kept entry\n"));
    assert!(!out.contains("unknown kind entry"));
    assert!(!out.contains("not a fragment entry"));
    assert!(!out.contains("Weird"));
}
