use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use peroun_git::{WorktreeRequest, WorktreeRule, create, default_rule, list, remove};
use tempfile::TempDir;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn commit(dir: &Path, file: &str) {
    fs::write(dir.join(file), file).unwrap();
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", file]);
}

fn init_repo() -> (TempDir, PathBuf) {
    let tmp = TempDir::new().unwrap();
    let repo = tmp.path().join("repo");
    fs::create_dir(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["config", "user.name", "Test User"]);
    git(&repo, &["config", "user.email", "test@example.com"]);
    git(&repo, &["config", "commit.gpgsign", "false"]);
    commit(&repo, "first.txt");
    (tmp, repo)
}

fn request(repo: &Path, slug: &str, ticket: Option<&str>) -> WorktreeRequest {
    WorktreeRequest {
        repo: repo.to_path_buf(),
        slug: slug.to_string(),
        ticket: ticket.map(str::to_string),
    }
}

fn same_path(a: &Path, b: &Path) -> bool {
    a.canonicalize().unwrap() == b.canonicalize().unwrap()
}

#[test]
fn create_from_head_default_rule() {
    let (_tmp, repo) = init_repo();
    let wt = create(&request(&repo, "login-fix", None), &default_rule()).unwrap();
    assert!(same_path(
        &wt.path,
        &repo.join(".claude").join("worktrees").join("login-fix")
    ));
    assert_eq!(wt.branch, "peroun/login-fix");
    assert!(!wt.base.is_empty());
    assert!(wt.path.join("first.txt").exists());
    assert_eq!(
        git(&wt.path, &["rev-parse", "--abbrev-ref", "HEAD"]),
        wt.branch
    );
    assert_eq!(
        git(&wt.path, &["rev-parse", "HEAD"]),
        git(&repo, &["rev-parse", "HEAD"])
    );
}

#[test]
fn create_uses_base_and_fetch_commands() {
    let (_tmp, repo) = init_repo();
    let first = git(&repo, &["rev-parse", "HEAD"]);
    commit(&repo, "second.txt");
    let rule = WorktreeRule {
        path_prefix: PathBuf::new(),
        branch_template: "feature/{ticket}-{slug}".to_string(),
        base_command: Some(vec!["git".into(), "rev-parse".into(), "HEAD~1".into()]),
        fetch_command: Some(vec![
            "git".into(),
            "config".into(),
            "worktree.fetched".into(),
            "yes".into(),
        ]),
        requires_ticket: true,
    };
    let wt = create(&request(&repo, "login-fix", Some("ABC-7")), &rule).unwrap();
    assert_eq!(wt.branch, "feature/ABC-7-login-fix");
    assert_eq!(wt.base, first);
    assert_eq!(git(&wt.path, &["rev-parse", "HEAD"]), first);
    assert!(!wt.path.join("second.txt").exists());
    assert_eq!(git(&repo, &["config", "worktree.fetched"]), "yes");
}

#[test]
fn excludes_worktrees_dir() {
    let (_tmp, repo) = init_repo();
    create(&request(&repo, "one", None), &default_rule()).unwrap();
    let exclude = fs::read_to_string(repo.join(".git").join("info").join("exclude")).unwrap();
    assert!(exclude.contains(".claude/worktrees/"), "{exclude}");
    assert_eq!(git(&repo, &["status", "--porcelain"]), "");
}

#[test]
fn existing_branch_rejected() {
    let (_tmp, repo) = init_repo();
    git(&repo, &["branch", "peroun/taken"]);
    let err = create(&request(&repo, "taken", None), &default_rule()).unwrap_err();
    assert!(err.contains("peroun/taken"), "{err}");

    create(&request(&repo, "dup", None), &default_rule()).unwrap();
    let again = create(&request(&repo, "dup", None), &default_rule()).unwrap_err();
    assert!(!again.is_empty());
}

#[test]
fn remove_refuses_dirty_unless_forced() {
    let (_tmp, repo) = init_repo();
    let wt = create(&request(&repo, "dirty", None), &default_rule()).unwrap();
    fs::write(wt.path.join("scratch.txt"), "wip").unwrap();

    assert!(remove(&wt.path, false).is_err());
    assert!(wt.path.exists());

    remove(&wt.path, true).unwrap();
    assert!(!wt.path.exists());

    let clean = create(&request(&repo, "clean", None), &default_rule()).unwrap();
    remove(&clean.path, false).unwrap();
    assert!(!clean.path.exists());
}

#[test]
fn list_shows_created() {
    let (_tmp, repo) = init_repo();
    assert!(list(&repo).unwrap().is_empty());

    let a = create(&request(&repo, "alpha", None), &default_rule()).unwrap();
    let b = create(&request(&repo, "beta", None), &default_rule()).unwrap();
    let listed = list(&repo).unwrap();
    assert_eq!(listed.len(), 2);
    for wt in [&a, &b] {
        let found = listed
            .iter()
            .find(|l| l.branch == wt.branch)
            .unwrap_or_else(|| panic!("missing {}", wt.branch));
        assert!(same_path(&found.path, &wt.path));
    }
    assert!(listed.iter().all(|l| !same_path(&l.path, &repo)));
}
