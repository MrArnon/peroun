use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use peroun_edit::files::{FileError, Trash};
use peroun_git::GitError;
use peroun_git::step::{StepCancel, run_step};
use peroun_lib::editor::consent::FakeConsent;
use peroun_lib::editor::scm::{
    HunkStep, StepDeps, git_discard_with, git_hunk_with, git_stage_with, git_unstage_with,
};

const NOT_AVAILABLE: &str = "Not available yet";

#[derive(Default)]
struct FakeTrash {
    asked: Mutex<Vec<PathBuf>>,
}

impl Trash for FakeTrash {
    fn delete(&self, path: &Path) -> Result<(), FileError> {
        self.asked.lock().unwrap().push(path.to_path_buf());
        Ok(())
    }
}

fn git_program() -> PathBuf {
    peroun_git::git_program(&peroun_paths::Env::current().path).expect("git not found")
}

fn not_available<T>(answer: Result<T, GitError>, what: &str) {
    match answer {
        Err(GitError::Failed(message)) => assert_eq!(message, "not available", "{what}"),
        Err(other) => panic!("{what}: {other:?}"),
        Ok(_) => panic!("{what} answered"),
    }
}

#[test]
fn git_crate_stubs_answer_not_available() {
    let tmp = tempfile::tempdir().unwrap();
    let top = tmp.path().join("fake-repo");
    fs::create_dir_all(&top).unwrap();
    fs::write(top.join("a.txt"), "fake\n").unwrap();
    let git = git_program();
    let cancel = StepCancel::default();
    let paths = vec!["a.txt".to_string()];

    not_available(
        run_step(
            &git,
            &top,
            &["status"],
            None,
            Duration::from_secs(5),
            false,
            &cancel,
        ),
        "run_step",
    );
    not_available(peroun_git::stage::add(&git, &top, &paths, &cancel), "add");
    not_available(
        peroun_git::stage::restore_staged(&git, &top, &paths, &cancel),
        "restore_staged",
    );
    not_available(
        peroun_git::stage::rm_cached(&git, &top, &paths, &cancel),
        "rm_cached",
    );
    not_available(
        peroun_git::stage::restore_worktree(&git, &top, &paths, &cancel),
        "restore_worktree",
    );
    not_available(
        peroun_git::commit::commit(&git, &top, "fake message", false, &cancel),
        "commit",
    );
    not_available(peroun_git::branch::list(&git, &top), "branch list");
    not_available(
        peroun_git::branch::create(&git, &top, "fake-branch", &cancel),
        "branch create",
    );
    assert!(!top.join(".git").exists(), "the stubs ran no git");
    assert_eq!(fs::read_to_string(top.join("a.txt")).unwrap(), "fake\n");
}

#[test]
fn scm_stubs_answer_not_available() {
    let tmp = tempfile::tempdir().unwrap();
    let top = tmp.path().join("fake-repo");
    fs::create_dir_all(&top).unwrap();
    fs::write(top.join("a.txt"), "fake\n").unwrap();
    let known = vec![top.clone()];
    let git = git_program();
    let consent = FakeConsent::answering(true);
    let trash = FakeTrash::default();
    let cancel = StepCancel::default();
    let deps = StepDeps {
        known: &known,
        git: &git,
        consent: &consent,
        trash: &trash,
        cancel: &cancel,
    };
    let cwd = top.to_string_lossy().into_owned();
    let paths = vec!["a.txt".to_string()];
    for (what, answer) in [
        ("stage", git_stage_with(&deps, &cwd, &paths)),
        ("unstage", git_unstage_with(&deps, &cwd, &paths)),
        ("discard", git_discard_with(&deps, &cwd, &paths)),
        (
            "stage hunk",
            git_hunk_with(&deps, &cwd, "a.txt", 0, "0123456789abcdef", HunkStep::Stage),
        ),
        (
            "discard hunk",
            git_hunk_with(
                &deps,
                &cwd,
                "a.txt",
                0,
                "0123456789abcdef",
                HunkStep::Discard,
            ),
        ),
    ] {
        assert_eq!(answer.err().as_deref(), Some(NOT_AVAILABLE), "{what}");
    }
    assert!(consent.asked().is_empty(), "nothing was asked");
    assert!(
        trash.asked.lock().unwrap().is_empty(),
        "nothing went to the Trash"
    );
    assert!(top.join("a.txt").exists());
}
