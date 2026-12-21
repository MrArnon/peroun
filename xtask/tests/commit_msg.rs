use xtask::check_commit_msg;

const SIGNOFF: &str = "Signed-off-by: Ada Example <ada@example.com>";

#[test]
fn commit_msg_accepts_conventional_with_signoff() {
    let scoped = format!(
        "feat(P1-T02): add quality gate\n\nLonger body text.\n\n{SIGNOFF}\n\nCo-Authored-By: Helper <noreply@example.com>\n"
    );
    assert_eq!(check_commit_msg(&scoped), Ok(()));

    let unscoped = format!("fix: handle CRLF\n\n{SIGNOFF}\n");
    assert_eq!(check_commit_msg(&unscoped), Ok(()));

    for kind in [
        "feat", "fix", "docs", "test", "refactor", "perf", "build", "ci", "chore", "revert",
    ] {
        let msg = format!("{kind}(core): do a thing\n\n{SIGNOFF}\n");
        assert_eq!(check_commit_msg(&msg), Ok(()), "type {kind}");
    }

    let with_comments =
        format!("chore: tidy\n\n{SIGNOFF}\n# Please enter the commit message\n# more\n");
    assert_eq!(check_commit_msg(&with_comments), Ok(()));

    let crlf = format!("docs: update readme\r\n\r\n{SIGNOFF}\r\n");
    assert_eq!(check_commit_msg(&crlf), Ok(()));
}

#[test]
fn commit_msg_rejects_missing_signoff() {
    assert!(check_commit_msg("feat(P1-T02): add quality gate\n\nBody only.\n").is_err());
    assert!(check_commit_msg("fix: something\n").is_err());
    let commented = format!("fix: something\n\n# {SIGNOFF}\n");
    assert!(check_commit_msg(&commented).is_err());
}

#[test]
fn commit_msg_rejects_unknown_type() {
    for first in [
        "wip: half done",
        "feature(core): add",
        "Update stuff",
        "feat add thing",
        "feat:",
        ": no type",
    ] {
        let msg = format!("{first}\n\n{SIGNOFF}\n");
        assert!(check_commit_msg(&msg).is_err(), "first line {first:?}");
    }
}

#[test]
fn commit_msg_rejects_long_summary() {
    let ok_summary = "a".repeat(72);
    let ok = format!("feat(core): {ok_summary}\n\n{SIGNOFF}\n");
    assert_eq!(check_commit_msg(&ok), Ok(()));

    let long_summary = "a".repeat(73);
    let long = format!("feat(core): {long_summary}\n\n{SIGNOFF}\n");
    assert!(check_commit_msg(&long).is_err());
}

#[test]
fn commit_msg_accepts_git_merge_and_revert() {
    assert_eq!(check_commit_msg("Merge branch 'topic' into main\n"), Ok(()));
    assert_eq!(
        check_commit_msg("Merge pull request #12 from org/topic\n\nSome text\n"),
        Ok(())
    );
    assert_eq!(
        check_commit_msg("Revert \"feat(core): add thing\"\n\nThis reverts commit 0123abc.\n"),
        Ok(())
    );
}
