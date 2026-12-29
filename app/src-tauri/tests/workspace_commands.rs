use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::time::Duration;

use peroun_git::{WorktreeRule, default_rule};
use peroun_lib::{
    AppState, check_dir, known_repos, load_worktree_rules, worktree_create, worktree_rule,
};

fn session_file(projects: &Path, id: &str, cwd: &str, minute: u32) {
    let dir = projects.join("-tmp-proj");
    fs::create_dir_all(&dir).unwrap();
    let line = format!(
        "{{\"type\":\"user\",\"sessionId\":\"{id}\",\"timestamp\":\"2026-03-01T10:{minute:02}:00.000Z\",\"cwd\":\"{cwd}\",\"message\":{{\"role\":\"user\",\"content\":\"hello\"}}}}\n"
    );
    fs::write(dir.join(format!("{id}.jsonl")), line).unwrap();
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn init_repo(dir: &Path) {
    fs::create_dir_all(dir).unwrap();
    git(dir, &["init", "-q"]);
    git(dir, &["config", "user.email", "t@example.com"]);
    git(dir, &["config", "user.name", "T"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
    fs::write(dir.join("a.txt"), "a").unwrap();
    git(dir, &["add", "a.txt"]);
    git(dir, &["commit", "-q", "-m", "init"]);
}

#[test]
fn known_repos_are_distinct_and_newest_first() {
    let tmp = tempfile::tempdir().unwrap();
    let projects = tmp.path().join("projects");
    session_file(&projects, "s1", "/work/older", 1);
    session_file(&projects, "s2", "/work/newest", 30);
    session_file(&projects, "s3", "/work/older", 10);
    let state = AppState::new(
        &tmp.path().join("index.db"),
        &[("inherit".to_string(), projects.clone())],
    )
    .unwrap();
    let (tx, rx) = mpsc::channel();
    state.start_background(move |r| {
        let _ = tx.send(r);
    });
    rx.recv_timeout(Duration::from_secs(20)).unwrap();
    assert_eq!(
        known_repos(&state).unwrap(),
        ["/work/newest", "/work/older"]
    );
}

#[test]
fn rejects_unsafe_repos() {
    let tmp = tempfile::tempdir().unwrap();
    let plain = tmp.path().join("plain");
    fs::create_dir_all(&plain).unwrap();
    let file = tmp.path().join("file.txt");
    fs::write(&file, "x").unwrap();
    let gone = tmp.path().join("gone");
    for bad in [
        "relative/repo".to_string(),
        String::new(),
        gone.to_string_lossy().into_owned(),
        file.to_string_lossy().into_owned(),
        plain.to_string_lossy().into_owned(),
    ] {
        assert!(worktree_rule(&bad, &[]).is_err(), "{bad}");
        assert!(worktree_create(&bad, "work", None, &[]).is_err(), "{bad}");
    }
}

#[test]
fn rule_comes_from_settings_by_prefix() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("repo");
    init_repo(&repo);
    assert_eq!(worktree_rule(repo.to_str().unwrap(), &[]).unwrap(), None);
    let rules = [WorktreeRule {
        path_prefix: tmp.path().to_path_buf(),
        requires_ticket: true,
        ..default_rule()
    }];
    let found = worktree_rule(repo.to_str().unwrap(), &rules).unwrap();
    assert!(found.unwrap().requires_ticket);
}

#[cfg(unix)]
#[test]
fn rule_selection_uses_the_canonical_path() {
    let tmp = tempfile::tempdir().unwrap();
    let root = fs::canonicalize(tmp.path()).unwrap();
    let guarded = root.join("guarded");
    let other = root.join("other").join("repo");
    fs::create_dir_all(&guarded).unwrap();
    init_repo(&other);
    let rules = [WorktreeRule {
        path_prefix: guarded.clone(),
        requires_ticket: true,
        ..default_rule()
    }];

    let dotdot = guarded.join("..").join("other").join("repo");
    assert_eq!(
        worktree_rule(dotdot.to_str().unwrap(), &rules).unwrap(),
        None
    );

    let link = root.join("link");
    std::os::unix::fs::symlink(&other, &link).unwrap();
    assert_eq!(worktree_rule(link.to_str().unwrap(), &rules).unwrap(), None);

    let inside = guarded.join("repo");
    init_repo(&inside);
    let via_link = root.join("guarded-link");
    std::os::unix::fs::symlink(&guarded, &via_link).unwrap();
    let rules = [WorktreeRule {
        path_prefix: via_link,
        requires_ticket: true,
        ..default_rule()
    }];
    let found = worktree_rule(inside.to_str().unwrap(), &rules).unwrap();
    assert!(found.unwrap().requires_ticket);
}

#[test]
fn check_dir_requires_an_absolute_existing_directory() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(check_dir(tmp.path().to_str().unwrap()).is_ok());
    assert!(check_dir("").is_err());
    assert!(check_dir("rel").is_err());
    assert!(check_dir(tmp.path().join("nope").to_str().unwrap()).is_err());
}

#[test]
fn creates_a_worktree_and_validates_input() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("repo");
    init_repo(&repo);
    let repo_str = repo.to_str().unwrap();

    assert!(worktree_create(repo_str, "  !!  ", None, &[]).is_err());
    let rules = [WorktreeRule {
        path_prefix: tmp.path().to_path_buf(),
        branch_template: "t/{ticket}/{slug}".to_string(),
        requires_ticket: true,
        ..default_rule()
    }];
    assert!(worktree_create(repo_str, "Fix login", None, &rules).is_err());
    assert!(worktree_create(repo_str, "Fix login", Some("-bad"), &rules).is_err());

    let made = worktree_create(repo_str, "Fix login", Some(" AB-1 "), &rules).unwrap();
    assert_eq!(made.branch, "t/AB-1/fix-login");
    assert!(PathBuf::from(&made.path).join("a.txt").is_file());

    let plain = worktree_create(repo_str, "Other work", Some(""), &[]).unwrap();
    assert_eq!(plain.branch, "peroun/other-work");
}

#[test]
fn settings_are_optional_and_validated() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(load_worktree_rules(tmp.path()).unwrap().is_empty());

    fs::write(tmp.path().join("settings.json"), "{}").unwrap();
    assert!(load_worktree_rules(tmp.path()).unwrap().is_empty());

    fs::write(
        tmp.path().join("settings.json"),
        r#"{"worktreeRules":[
            {"pathPrefix":"/a","requiresTicket":true},
            {"pathPrefix":"/b","branchTemplate":"x/{slug}","baseCommand":["git","rev-parse","HEAD"],"fetchCommand":["git","fetch"]}
        ]}"#,
    )
    .unwrap();
    let rules = load_worktree_rules(tmp.path()).unwrap();
    assert_eq!(rules.len(), 2);
    assert!(rules[0].requires_ticket);
    assert_eq!(rules[0].branch_template, default_rule().branch_template);
    assert_eq!(rules[1].branch_template, "x/{slug}");
    assert_eq!(rules[1].fetch_command.as_deref().unwrap()[0], "git");

    fs::write(tmp.path().join("settings.json"), "not json").unwrap();
    assert!(
        load_worktree_rules(tmp.path())
            .unwrap_err()
            .contains("settings.json")
    );

    fs::remove_file(tmp.path().join("settings.json")).unwrap();
    fs::create_dir(tmp.path().join("settings.json")).unwrap();
    assert!(load_worktree_rules(tmp.path()).is_err());
}
