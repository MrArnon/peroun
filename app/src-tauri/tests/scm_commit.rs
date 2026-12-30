#[path = "../../../crates/peroun-git/tests/scm_support/mod.rs"]
mod scm_support;

use std::path::Path;

use peroun_edit::files::SystemTrash;
use peroun_git::commit::COMMIT_MESSAGE_MAX;
use peroun_git::step::StepCancel;
use peroun_lib::editor::consent::FakeConsent;
use peroun_lib::editor::scm::{
    FailCode, GitStep, StepDeps, git_branches_with, git_commit_with, git_create_branch_with,
    git_pull_with, git_push_with, git_repo_state_with, git_switch_with,
};
use scm_support::{Sandbox, fixture_list, hook};

fn with<T>(s: &Sandbox, repo: &Path, f: impl FnOnce(&StepDeps<'_>) -> T) -> T {
    let known = vec![repo.to_path_buf()];
    let consent = FakeConsent::answering(true);
    let cancel = StepCancel::default();
    let deps = StepDeps {
        known: &known,
        git: &s.git,
        consent: &consent,
        trash: &SystemTrash,
        cancel: &cancel,
    };
    f(&deps)
}

fn cwd(repo: &Path) -> String {
    repo.to_string_lossy().into_owned()
}

fn kind(step: &GitStep) -> &'static str {
    match step {
        GitStep::Done { .. } => "done",
        GitStep::Failed { .. } => "failed",
        GitStep::Cancelled => "cancelled",
    }
}

// Peroun's own refusal: an error, or a failed step carrying the line.
fn refused(result: Result<GitStep, String>, line: Option<&str>, what: &str) {
    let text = match result {
        Err(e) => e,
        Ok(GitStep::Failed { reason, .. }) => reason,
        Ok(other) => panic!("{what}: expected a refusal, got {}", kind(&other)),
    };
    if let Some(line) = line {
        assert!(text.contains(line), "{what}: {text:?} lacks {line:?}");
    }
}

fn summary(result: Result<GitStep, String>) -> Option<String> {
    match result {
        Ok(GitStep::Done { summary, .. }) => summary,
        Ok(GitStep::Failed { reason, output, .. }) => panic!("failed: {reason}\n{output}"),
        Ok(other) => panic!("expected done, got {}", kind(&other)),
        Err(e) => panic!("refused: {e}"),
    }
}

struct Failure {
    code: FailCode,
    reason: String,
    hook: Option<String>,
    output: String,
}

fn failure(result: Result<GitStep, String>, what: &str) -> Failure {
    match result {
        Ok(GitStep::Failed {
            code,
            reason,
            hook,
            output,
        }) => Failure {
            code,
            reason,
            hook,
            output,
        },
        Ok(other) => panic!("{what}: expected a failure, got {}", kind(&other)),
        Err(e) => panic!("{what}: refused before git ran: {e}"),
    }
}

fn staged(s: &Sandbox, repo: &Path, file: &str) {
    std::fs::write(repo.join(file), format!("{file}\n")).unwrap();
    s.ok(repo, &["add", "-A"]);
}

fn one_commit(s: &Sandbox) -> std::path::PathBuf {
    let repo = s.repo("repo");
    s.commit_file(&repo, "a.txt", "a\n", "first");
    repo
}

fn current(s: &Sandbox, repo: &Path) -> String {
    s.ok(repo, &["symbolic-ref", "--short", "HEAD"])
}

#[test]
fn an_empty_message_is_refused() {
    let s = Sandbox::new();
    let repo = one_commit(&s);
    staged(&s, &repo, "b.txt");
    let before = s.head(&repo);
    for message in ["", "   ", "\n\n\t \r\n"] {
        for amend in [false, true] {
            let result = with(&s, &repo, |d| {
                git_commit_with(d, &cwd(&repo), message, amend)
            });
            refused(
                result,
                Some("Write a commit message"),
                &format!("{message:?}"),
            );
        }
    }
    assert_eq!(s.head(&repo), before);
}

#[test]
fn a_commit_waits_for_another_git_operation_and_a_first_amend_is_refused() {
    let s = Sandbox::new();
    let repo = one_commit(&s);
    staged(&s, &repo, "b.txt");
    let before = s.head(&repo);
    let git = repo.join(".git");
    for (marker, folder, line) in [
        (
            "rebase-merge",
            true,
            "A rebase is in progress; finish it in a terminal",
        ),
        (
            "CHERRY_PICK_HEAD",
            false,
            "A cherry-pick is in progress; finish it in a terminal",
        ),
        (
            "REVERT_HEAD",
            false,
            "A revert is in progress; finish it in a terminal",
        ),
        (
            "BISECT_LOG",
            false,
            "A bisect is in progress; finish it in a terminal",
        ),
    ] {
        let path = git.join(marker);
        if folder {
            std::fs::create_dir_all(&path).unwrap();
        } else {
            std::fs::write(&path, "fake\n").unwrap();
        }
        let result = with(&s, &repo, |d| {
            git_commit_with(d, &cwd(&repo), "fake message", false)
        });
        refused(result, Some(line), marker);
        if folder {
            std::fs::remove_dir_all(&path).unwrap();
        } else {
            std::fs::remove_file(&path).unwrap();
        }
    }
    assert_eq!(s.head(&repo), before);

    let fresh = s.repo("fresh");
    staged(&s, &fresh, "first.txt");
    let result = with(&s, &fresh, |d| {
        git_commit_with(d, &cwd(&fresh), "fake message", true)
    });
    refused(result, Some("There is no commit to amend yet"), "amend");
}

#[test]
fn branches_are_listed_and_git_s_own_folder_is_refused() {
    let s = Sandbox::new();
    let repo = one_commit(&s);
    s.ok(&repo, &["branch", "fake-topic"]);
    let list = with(&s, &repo, |d| git_branches_with(d, &cwd(&repo))).unwrap();
    let names: Vec<(&str, bool)> = list
        .branches
        .iter()
        .map(|b| (b.name.as_str(), b.current))
        .collect();
    assert_eq!(names, [("fake-topic", false), ("main", true)]);
    assert!(!list.truncated);

    let inside = cwd(&repo.join(".git"));
    for result in [
        with(&s, &repo, |d| git_branches_with(d, &inside).map(drop)),
        with(&s, &repo, |d| git_repo_state_with(d, &inside).map(drop)),
    ] {
        assert_eq!(result, Err("Git steps do not run inside .git".to_string()));
    }
}

#[test]
fn commit_message_is_capped() {
    assert_eq!(COMMIT_MESSAGE_MAX, 65_536);
    let s = Sandbox::new();
    let repo = one_commit(&s);
    staged(&s, &repo, "b.txt");
    let said = with(&s, &repo, |d| {
        summary(git_commit_with(
            d,
            &cwd(&repo),
            "Subject line\n\nthe body\n",
            false,
        ))
    })
    .expect("a commit says what it made");
    let short = s.ok(&repo, &["rev-parse", "--short", "HEAD"]);
    assert!(
        said.contains("Committed") && said.contains(&short),
        "{said}"
    );
    assert!(
        said.contains("Subject line") && !said.contains("the body"),
        "{said}"
    );

    staged(&s, &repo, "c.txt");
    let before = s.head(&repo);
    let past = "a".repeat(COMMIT_MESSAGE_MAX + 1);
    let result = with(&s, &repo, |d| git_commit_with(d, &cwd(&repo), &past, false));
    refused(result, None, "65,537 bytes");
    assert_eq!(s.head(&repo), before);

    let fits = "a".repeat(COMMIT_MESSAGE_MAX);
    with(&s, &repo, |d| {
        summary(git_commit_with(d, &cwd(&repo), &fits, false))
    });
    assert_ne!(s.head(&repo), before);
    assert_eq!(s.ok(&repo, &["log", "-1", "--format=%B"]), fits);
}

#[test]
fn create_branch_checks_the_name() {
    let s = Sandbox::new();
    let repo = one_commit(&s);
    let refs = s.ok(&repo, &["for-each-ref", "refs/heads"]);
    for bad in [
        "bad..name",
        "has space",
        "ends.lock",
        "",
        "main",
        "HEAD",
        "@{upstream}",
    ] {
        let result = with(&s, &repo, |d| git_create_branch_with(d, &cwd(&repo), bad));
        refused(result, None, bad);
        assert_eq!(
            s.ok(&repo, &["for-each-ref", "refs/heads"]),
            refs,
            "{bad} made a branch"
        );
        assert_eq!(current(&s, &repo), "main");
    }
    with(&s, &repo, |d| {
        summary(git_create_branch_with(d, &cwd(&repo), "feature/one"))
    });
    assert_eq!(current(&s, &repo), "feature/one");
    assert_eq!(
        s.ok(&repo, &["rev-parse", "feature/one"]),
        s.ok(&repo, &["rev-parse", "main"])
    );
}

#[test]
fn names_starting_with_a_dash_are_refused() {
    let s = Sandbox::new();
    let repo = one_commit(&s);
    for name in ["-dash", "--orphan=x", "-c", "--detach"] {
        let result = with(&s, &repo, |d| git_create_branch_with(d, &cwd(&repo), name));
        refused(result, None, name);
        assert_eq!(current(&s, &repo), "main");
    }
    let made = s.run(&repo, &["update-ref", "refs/heads/-dash", "HEAD"]);
    for name in ["-dash", "--detach", "-"] {
        let result = with(&s, &repo, |d| git_switch_with(d, &cwd(&repo), name));
        refused(result, None, name);
        assert_eq!(
            current(&s, &repo),
            "main",
            "{name} switched (ref made: {})",
            made.status
        );
    }
}

#[test]
fn rewritten_branch_names_are_refused() {
    let s = Sandbox::new();
    let (_bare, repo) = s.tracked();
    s.ok(&repo, &["switch", "-q", "-c", "other"]);
    s.ok(&repo, &["switch", "-q", "main"]);
    assert_eq!(
        s.ok(&repo, &["check-ref-format", "--branch", "@{-1}"]),
        "other"
    );
    for name in ["@{-1}", "HEAD", "@{upstream}", "main@{upstream}"] {
        let result = with(&s, &repo, |d| git_switch_with(d, &cwd(&repo), name));
        refused(result, None, name);
        assert_eq!(current(&s, &repo), "main", "{name} switched");
        let result = with(&s, &repo, |d| git_create_branch_with(d, &cwd(&repo), name));
        refused(result, None, name);
        assert_eq!(current(&s, &repo), "main", "{name} made a branch");
    }
    with(&s, &repo, |d| {
        summary(git_switch_with(d, &cwd(&repo), "other"))
    });
    assert_eq!(current(&s, &repo), "other");
}

#[test]
fn push_from_a_detached_head_is_refused() {
    let s = Sandbox::new();
    let (bare, repo) = s.tracked();
    s.commit_file(&repo, "b.txt", "b\n", "second");
    s.ok(&repo, &["switch", "-q", "--detach", "HEAD"]);
    let before = s.ok(&bare, &["for-each-ref"]);
    for remote in [None, Some("origin")] {
        let result = with(&s, &repo, |d| git_push_with(d, &cwd(&repo), remote));
        refused(
            result,
            Some("Commit on a branch to push"),
            &format!("{remote:?}"),
        );
    }
    assert_eq!(s.ok(&bare, &["for-each-ref"]), before);

    let fresh = s.repo("fresh");
    s.ok(
        &fresh,
        &["remote", "add", "origin", &bare.to_string_lossy()],
    );
    let result = with(&s, &fresh, |d| git_push_with(d, &cwd(&fresh), None));
    refused(result, Some("Commit on a branch to push"), "unborn");
    assert_eq!(s.ok(&bare, &["for-each-ref"]), before);
}

#[test]
fn failures_carry_their_code() {
    let s = Sandbox::new();
    let (bare, repo) = s.tracked();
    let hooks = repo.join(".git").join("hooks");

    hook(
        &hooks,
        "pre-commit",
        &fixture_list("preCommitFails", "hookScript").join("\n"),
    );
    staged(&s, &repo, "b.txt");
    let f = failure(
        with(&s, &repo, |d| git_commit_with(d, &cwd(&repo), "x\n", false)),
        "hook",
    );
    assert!(matches!(f.code, FailCode::Hook), "{}", f.reason);
    assert_eq!(f.hook.as_deref(), Some("pre-commit"));
    assert!(f.reason.contains("pre-commit") && f.reason.contains("hook stopped the commit"));
    assert!(
        f.output.contains("out line 1") && f.output.contains("err line 2"),
        "{}",
        f.output
    );
    std::fs::remove_file(hooks.join("pre-commit")).unwrap();
    with(&s, &repo, |d| {
        summary(git_commit_with(d, &cwd(&repo), "mine\n", false))
    });

    hook(
        &hooks,
        "pre-push",
        &fixture_list("prePushFails", "hookScript").join("\n"),
    );
    let f = failure(
        with(&s, &repo, |d| git_push_with(d, &cwd(&repo), None)),
        "pre-push",
    );
    assert!(matches!(f.code, FailCode::Hook), "{}", f.reason);
    assert_eq!(f.hook.as_deref(), Some("pre-push"));
    assert!(f.reason.contains("stopped the push"), "{}", f.reason);
    assert!(f.output.contains("pre-push says no"), "{}", f.output);

    s.ok(&repo, &["config", "remote.origin.mirror", "true"]);
    let f = failure(
        with(&s, &repo, |d| git_push_with(d, &cwd(&repo), None)),
        "mirror",
    );
    assert!(
        matches!(f.code, FailCode::Other),
        "git's fatal line is not the hook's"
    );
    assert!(f.hook.is_none());
    s.ok(&repo, &["config", "--unset", "remote.origin.mirror"]);
    std::fs::remove_file(hooks.join("pre-push")).unwrap();

    s.advance_remote(&bare, "main", 1);
    s.ok(&repo, &["fetch", "-q", "origin"]);
    let f = failure(
        with(&s, &repo, |d| git_push_with(d, &cwd(&repo), None)),
        "rejected",
    );
    assert!(matches!(f.code, FailCode::Rejected), "{}", f.reason);
    assert!(f.reason.contains("pull first"), "{}", f.reason);
    assert!(f.output.contains("[rejected]"), "{}", f.output);

    let f = failure(
        with(&s, &repo, |d| git_pull_with(d, &cwd(&repo))),
        "diverged",
    );
    assert!(matches!(f.code, FailCode::Diverged), "{}", f.reason);
    assert!(
        f.reason
            .contains("Your branch and its upstream have both moved"),
        "{}",
        f.reason
    );

    #[cfg(unix)]
    {
        let lone = s.repo("lone");
        s.commit_file(&lone, "a.txt", "a\n", "first");
        s.ok(
            &lone,
            &["remote", "add", "origin", &scm_support::refusing_server()],
        );
        let f = failure(
            with(&s, &lone, |d| git_push_with(d, &cwd(&lone), None)),
            "signIn",
        );
        assert!(matches!(f.code, FailCode::SignIn), "{}", f.reason);
        assert!(
            f.reason.contains("Git needs to sign in to this remote"),
            "{}",
            f.reason
        );
        assert!(
            f.reason.contains("never asks for passwords"),
            "{}",
            f.reason
        );
    }
}

#[cfg(windows)]
#[test]
fn windows_hooks_run_through_git() {
    let s = Sandbox::new();
    let repo = one_commit(&s);
    hook(
        &repo.join(".git").join("hooks"),
        "pre-commit",
        "echo 'windows hook says no'\nexit 1",
    );
    staged(&s, &repo, "b.txt");
    let before = s.head(&repo);
    let f = failure(
        with(&s, &repo, |d| git_commit_with(d, &cwd(&repo), "x\n", false)),
        "hook",
    );
    assert!(matches!(f.code, FailCode::Hook), "{}", f.reason);
    assert_eq!(f.hook.as_deref(), Some("pre-commit"));
    assert!(f.output.contains("windows hook says no"), "{}", f.output);
    assert_eq!(s.head(&repo), before);
}
