use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use peroun_git::{EnsureRepo, REFUSED, ensure_repo, ensure_repo_guarded};
use tempfile::TempDir;

const CHILD_DIR: &str = "PEROUN_ENSURE_CHILD_DIR";

fn folder(root: &Path, name: &str) -> PathBuf {
    let dir = root.join(name);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn git_init(dir: &Path) {
    let ok = Command::new("git")
        .args(["init", "-q"])
        .current_dir(dir)
        .status()
        .unwrap()
        .success();
    assert!(ok);
}

fn skipped_without_path(result: EnsureRepo, path: &Path) {
    match result {
        EnsureRepo::Skipped(reason) => {
            assert!(!reason.is_empty());
            assert!(!reason.contains(&*path.to_string_lossy()), "{reason}");
        }
        other => panic!("expected Skipped, got {other:?}"),
    }
}

#[cfg(unix)]
#[test]
fn symlink_to_a_refused_folder_is_skipped() {
    let tmp = TempDir::new().unwrap();
    let home = folder(tmp.path(), "home");
    let link = tmp.path().join("link-to-home");
    std::os::unix::fs::symlink(&home, &link).unwrap();
    let root_link = tmp.path().join("link-to-root");
    std::os::unix::fs::symlink("/", &root_link).unwrap();

    assert!(matches!(
        ensure_repo(&link, std::slice::from_ref(&home)),
        EnsureRepo::Skipped(_)
    ));
    assert!(matches!(
        ensure_repo(&root_link, &[]),
        EnsureRepo::Skipped(_)
    ));
    assert!(!home.join(".git").exists());
}

#[test]
fn unreadable_git_entries_are_skipped() {
    let tmp = TempDir::new().unwrap();
    let bogus = folder(tmp.path(), "bogus");
    fs::write(bogus.join(".git"), "gitdir: /nonexistent/peroun-test\n").unwrap();
    let garbage = folder(tmp.path(), "garbage");
    fs::write(garbage.join(".git"), "not a gitfile\n").unwrap();
    let empty = folder(tmp.path(), "empty");
    fs::create_dir(empty.join(".git")).unwrap();

    for dir in [&bogus, &garbage, &empty] {
        skipped_without_path(ensure_repo(dir, &[]), dir);
    }
    assert!(bogus.join(".git").is_file());
    assert!(garbage.join(".git").is_file());
    assert_eq!(fs::read_dir(empty.join(".git")).unwrap().count(), 0);
}

#[test]
fn inside_a_git_directory_is_skipped() {
    let tmp = TempDir::new().unwrap();
    let repo = folder(tmp.path(), "repo");
    git_init(&repo);
    let git_dir = repo.join(".git");

    skipped_without_path(ensure_repo(&git_dir, &[]), &git_dir);
    assert!(!git_dir.join(".git").exists());
}

#[test]
fn folder_starting_with_a_dash_is_initialised_in_place() {
    let tmp = TempDir::new().unwrap();
    let dir = folder(tmp.path(), "-quiet");

    assert_eq!(ensure_repo(&dir, &[]), EnsureRepo::Created);
    assert!(dir.join(".git").is_dir());
    assert!(!tmp.path().join(".git").exists());
}

#[test]
fn missing_folder_is_skipped() {
    let tmp = TempDir::new().unwrap();
    let gone = tmp.path().join("gone");

    assert!(matches!(ensure_repo(&gone, &[]), EnsureRepo::Skipped(_)));
    assert!(!gone.exists());
}

// Runs the check below in a child process, so the redirecting variables never touch this one.
#[test]
fn redirecting_environment_is_ignored() {
    let tmp = TempDir::new().unwrap();
    let decoy = folder(tmp.path(), "decoy");
    git_init(&decoy);
    let plain = folder(tmp.path(), "plain");
    let repo = folder(tmp.path(), "repo");
    git_init(&repo);
    folder(&repo, "sub");

    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child_with_redirects", "--include-ignored"])
        .env(CHILD_DIR, tmp.path())
        .env("GIT_DIR", decoy.join(".git"))
        .env("GIT_WORK_TREE", &plain)
        .env("GIT_INDEX_FILE", decoy.join("index-elsewhere"))
        .env("GIT_CEILING_DIRECTORIES", &repo)
        .env("GIT_NAMESPACE", "elsewhere")
        .status()
        .unwrap();
    assert!(status.success(), "the child check failed");
    assert!(plain.join(".git").is_dir());
    assert!(!repo.join("sub").join(".git").exists());
}

#[test]
#[ignore = "run by redirecting_environment_is_ignored"]
fn child_with_redirects() {
    let Some(root) = std::env::var_os(CHILD_DIR) else {
        return;
    };
    let root = PathBuf::from(root);
    assert_eq!(ensure_repo(&root.join("plain"), &[]), EnsureRepo::Created);
    assert_eq!(
        ensure_repo(&root.join("repo").join("sub"), &[]),
        EnsureRepo::Existing
    );
}

fn refused(result: EnsureRepo) -> bool {
    result == EnsureRepo::Skipped(REFUSED.to_string())
}

#[test]
fn ancestors_of_refused_folders_are_skipped_but_their_subfolders_are_not() {
    let tmp = TempDir::new().unwrap();
    let a = folder(tmp.path(), "a");
    let home = folder(&a, "home");
    let project = folder(&home, "Projects/x");
    let list = vec![home.clone()];

    assert!(refused(ensure_repo(&a, &list)));
    assert!(refused(ensure_repo(tmp.path(), &list)));
    assert!(refused(ensure_repo(&home, &list)));
    assert!(!a.join(".git").exists());
    assert!(!tmp.path().join(".git").exists());

    assert_eq!(ensure_repo(&project, &list), EnsureRepo::Created);
    assert!(project.join(".git").is_dir());
}

#[test]
fn system_folders_their_ancestors_and_contents_are_skipped() {
    let tmp = TempDir::new().unwrap();
    let system = folder(tmp.path(), "sys");
    let inside = folder(&system, "inner/deep");
    let beside = folder(tmp.path(), "work");
    let home = folder(tmp.path(), "home");
    let project = folder(&home, "Projects/x");
    let sys = vec![system.clone()];
    let refused_list = vec![home.clone()];

    for dir in [&system, &inside, &tmp.path().to_path_buf()] {
        assert!(refused(ensure_repo_guarded(
            dir,
            &refused_list,
            &sys,
            &[],
            "git"
        )));
        assert!(!dir.join(".git").exists());
    }
    assert_eq!(
        ensure_repo_guarded(&beside, &refused_list, &sys, &[], "git"),
        EnsureRepo::Created
    );
    assert_eq!(
        ensure_repo_guarded(&project, &refused_list, &sys, &[], "git"),
        EnsureRepo::Created
    );
}

#[cfg(unix)]
fn fake_git(dir: &Path, init: &str) -> String {
    use std::os::unix::fs::PermissionsExt;
    let script = dir.join("fake-git");
    let body = format!(
        "#!/bin/sh\ncase \"$*\" in\n*rev-parse*) echo 'fatal: not a git repository (or any of the parent directories): .git' >&2; exit 128;;\n*init*) {init}; exec sleep 30;;\nesac\nexit 1\n"
    );
    fs::write(&script, body).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    script.to_string_lossy().into_owned()
}

#[cfg(unix)]
#[test]
fn a_timed_out_init_removes_the_git_dir_it_created() {
    let tmp = TempDir::new().unwrap();
    let tools = folder(tmp.path(), "tools");
    let dir = folder(tmp.path(), "plain");
    let git = fake_git(&tools, "mkdir -p .git/objects && touch .git/HEAD");

    match peroun_git::ensure_repo_with_git(&dir, &[], &git) {
        EnsureRepo::Skipped(reason) => assert_eq!(reason, "git did not answer in time"),
        other => panic!("expected Skipped, got {other:?}"),
    }
    assert!(dir.join(".git").symlink_metadata().is_err());
    assert!(dir.is_dir());
}

#[cfg(unix)]
#[test]
fn a_timed_out_init_removes_a_git_symlink_without_following_it() {
    let tmp = TempDir::new().unwrap();
    let tools = folder(tmp.path(), "tools");
    let outside = folder(tmp.path(), "outside");
    fs::write(outside.join("keep.txt"), "synthetic").unwrap();
    let dir = folder(tmp.path(), "plain");
    let git = fake_git(&tools, &format!("ln -s '{}' .git", outside.display()));

    assert!(matches!(
        peroun_git::ensure_repo_with_git(&dir, &[], &git),
        EnsureRepo::Skipped(_)
    ));
    assert!(dir.join(".git").symlink_metadata().is_err());
    assert!(outside.join("keep.txt").is_file());
}

#[test]
fn an_ancestor_of_a_system_folder_alone_is_skipped() {
    let tmp = TempDir::new().unwrap();
    let parent = folder(tmp.path(), "p");
    let system = folder(&parent, "sys");
    let home = folder(tmp.path(), "home");
    let homes = vec![home.clone()];

    assert!(refused(ensure_repo_guarded(
        &parent,
        &homes,
        std::slice::from_ref(&system),
        &homes,
        "git"
    )));
    assert!(!parent.join(".git").exists());
}

#[test]
fn refusal_compares_whole_path_components() {
    let tmp = TempDir::new().unwrap();
    let me = folder(tmp.path(), "me");
    let sys = folder(tmp.path(), "sys");
    let near = folder(tmp.path(), "me2/x");
    let beside = folder(tmp.path(), "sys2");
    let homes = vec![me];
    let system = vec![sys];

    assert_eq!(
        ensure_repo_guarded(&near, &homes, &system, &homes, "git"),
        EnsureRepo::Created
    );
    assert_eq!(
        ensure_repo_guarded(&beside, &[], &system, &[], "git"),
        EnsureRepo::Created
    );
    let short = folder(tmp.path(), "you");
    let longer = vec![folder(tmp.path(), "you2/x")];
    assert_eq!(
        ensure_repo_guarded(&short, &longer, &longer, &[], "git"),
        EnsureRepo::Created
    );
}

#[test]
fn folders_inside_home_stay_allowed_under_a_system_folder() {
    let tmp = TempDir::new().unwrap();
    let var = folder(tmp.path(), "var");
    let home = folder(&var, "home/me");
    let project = folder(&home, "proj");
    let other = folder(&var, "www/site");
    let homes = vec![home.clone()];
    let sys = vec![var.clone()];

    assert_eq!(
        ensure_repo_guarded(&project, &homes, &sys, &homes, "git"),
        EnsureRepo::Created
    );
    for dir in [&home, &var.join("home"), &var, &other] {
        assert!(refused(ensure_repo_guarded(
            dir, &homes, &sys, &homes, "git"
        )));
        assert!(!dir.join(".git").exists());
    }
}
