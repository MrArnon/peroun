use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use peroun_git::{ChangeList, ChangeStatus, DEFAULT_LIMITS, changes};
use tempfile::TempDir;

fn find_git() -> Option<PathBuf> {
    let names: &[&str] = if cfg!(windows) {
        &["git.exe", "git"]
    } else {
        &["git"]
    };
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
        .filter(|candidate| candidate.is_file())
        .find(|candidate| {
            Command::new(candidate)
                .arg("--version")
                .output()
                .is_ok_and(|out| out.status.success())
        })
}

macro_rules! git_or_skip {
    () => {
        match find_git() {
            Some(git) => git,
            None => {
                eprintln!("skipped: no git program found");
                return;
            }
        }
    };
}

fn real(path: &Path) -> PathBuf {
    if cfg!(windows) {
        path.to_path_buf()
    } else {
        fs::canonicalize(path).unwrap()
    }
}

fn sh(git: &Path, dir: &Path, args: &[&str]) {
    let out = Command::new(git)
        .args([
            "-c",
            "user.name=Fake Tester",
            "-c",
            "user.email=fake@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.autocrlf=false",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn repo(tmp: &TempDir, git: &Path) -> PathBuf {
    let dir = real(tmp.path()).join("repo");
    fs::create_dir_all(&dir).unwrap();
    sh(git, &dir, &["init", "-q"]);
    dir
}

fn commit_all(git: &Path, dir: &Path) {
    sh(git, dir, &["add", "-A"]);
    sh(git, dir, &["commit", "-q", "-m", "synthetic commit"]);
}

fn write(dir: &Path, rel: &str, body: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}

fn entry<'a>(list: &'a ChangeList, path: &str) -> &'a peroun_git::ChangedFile {
    list.files
        .iter()
        .find(|f| f.path == path)
        .unwrap_or_else(|| panic!("{path} missing from {list:?}"))
}

#[cfg(unix)]
fn marker_script(dir: &Path, name: &str, marker: &Path, tail: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let script = dir.join(name);
    let body = format!("#!/bin/sh\ntouch '{}'\n{tail}\n", marker.display());
    fs::write(&script, body).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    script
}

#[cfg(unix)]
#[test]
fn untracked_symlinks_are_not_followed() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, ".gitignore", ".env\n");
    write(&dir, "a.txt", "one\n");
    commit_all(&git, &dir);
    write(&dir, ".env", "FAKE_SECRET=not-a-real-value\n");
    write(&real(tmp.path()), "outside.txt", "1\n2\n3\n4\n5\n");
    symlink(".env", dir.join("link")).unwrap();
    symlink(real(tmp.path()).join("outside.txt"), dir.join("far")).unwrap();
    fs::set_permissions(dir.join(".env"), fs::Permissions::from_mode(0o000)).unwrap();

    let got = changes(&dir, &git, None, DEFAULT_LIMITS).expect("changes succeed");
    let d = peroun_git::file_diff(&dir, &git, "link", DEFAULT_LIMITS);
    fs::set_permissions(dir.join(".env"), fs::Permissions::from_mode(0o600)).unwrap();

    for path in ["link", "far"] {
        let e = entry(&got, path);
        assert_eq!(e.status, ChangeStatus::Untracked);
        assert_eq!((e.additions, e.binary), (Some(1), false), "{path}");
    }
    let d = d.expect("file_diff succeeds");
    assert_eq!(d.hunks.len(), 1);
    let lines: Vec<(char, &str)> = d.hunks[0]
        .lines
        .iter()
        .map(|l| (l.op, l.text.as_str()))
        .collect();
    assert_eq!(lines, [('+', ".env")]);
}

#[cfg(unix)]
#[test]
fn filter_drivers_never_run() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    let tools = real(tmp.path()).join("tools");
    fs::create_dir_all(&tools).unwrap();
    write(
        &dir,
        ".gitattributes",
        "*.txt filter=evil\n*.md filter=proc\n",
    );
    write(&dir, "a.txt", "one\n");
    write(&dir, "b.md", "one\n");
    commit_all(&git, &dir);

    let clean_marker = tools.join("clean-ran");
    let process_marker = tools.join("process-ran");
    let clean = marker_script(&tools, "clean.sh", &clean_marker, "cat");
    let process = marker_script(&tools, "process.sh", &process_marker, "exit 1");
    for (key, value) in [
        ("filter.evil.clean", clean.to_str().unwrap()),
        ("filter.evil.required", "true"),
        ("filter.proc.process", process.to_str().unwrap()),
        ("filter.proc.required", "true"),
    ] {
        sh(&git, &dir, &["config", key, value]);
    }
    write(&dir, "a.txt", "one\ntwo\n");
    write(&dir, "b.md", "one\ntwo\n");

    let got = changes(&dir, &git, None, DEFAULT_LIMITS).expect("changes succeed");
    assert_eq!(entry(&got, "a.txt").additions, Some(1));
    assert_eq!(entry(&got, "b.md").additions, Some(1));
    for path in ["a.txt", "b.md"] {
        let d =
            peroun_git::file_diff(&dir, &git, path, DEFAULT_LIMITS).expect("file_diff succeeds");
        assert_eq!(d.hunks[0].lines.last().unwrap().text, "two");
    }
    assert!(!clean_marker.exists(), "the clean filter ran");
    assert!(!process_marker.exists(), "the process filter ran");
}

#[test]
fn renamed_then_deleted_is_the_old_path_deleted() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "c.txt", "one\ntwo\n");
    commit_all(&git, &dir);
    sh(&git, &dir, &["mv", "c.txt", "c2.txt"]);
    fs::remove_file(dir.join("c2.txt")).unwrap();

    let got = changes(&dir, &git, None, DEFAULT_LIMITS).expect("changes succeed");
    let rows: Vec<(&str, ChangeStatus, Option<&str>)> = got
        .files
        .iter()
        .map(|f| (f.path.as_str(), f.status, f.old_path.as_deref()))
        .collect();
    assert_eq!(rows, [("c.txt", ChangeStatus::Deleted, None)]);
    assert_eq!(entry(&got, "c.txt").deletions, Some(2));
}

#[cfg(unix)]
#[test]
fn ignore_sources_with_colons_are_read_whole() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "a.txt", "one\n");
    commit_all(&git, &dir);
    let excludes = real(tmp.path()).join("x:1:y").join("excludes");
    write(excludes.parent().unwrap(), "excludes", "*.log\n!keep.log\n");
    sh(
        &git,
        &dir,
        &["config", "core.excludesFile", excludes.to_str().unwrap()],
    );
    write(&dir, "u.log", "one\n");
    write(&dir, "keep.log", "one\n");

    let asked = vec!["u.log".to_string(), "keep.log".to_string()];
    let got = changes(&dir, &git, Some(&asked), DEFAULT_LIMITS).expect("changes succeed");
    assert_eq!(got.ignored, ["u.log"]);
    assert_eq!(entry(&got, "keep.log").status, ChangeStatus::Untracked);
}

#[cfg(unix)]
#[test]
fn submodule_filter_drivers_never_run() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let source = real(tmp.path()).join("source");
    fs::create_dir_all(&source).unwrap();
    sh(&git, &source, &["init", "-q"]);
    write(&source, ".gitattributes", "*.txt filter=evil\n");
    write(&source, "s.txt", "one\n");
    commit_all(&git, &source);

    let dir = repo(&tmp, &git);
    write(&dir, "a.txt", "one\n");
    let url = source.to_str().unwrap();
    sh(
        &git,
        &dir,
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            "-q",
            url,
            "sub",
        ],
    );
    commit_all(&git, &dir);

    let sub = dir.join("sub");
    write(&sub, "t.md", "moved\n");
    commit_all(&git, &sub);
    let tools = real(tmp.path()).join("tools");
    fs::create_dir_all(&tools).unwrap();
    let marker = tools.join("clean-ran");
    let clean = marker_script(&tools, "clean.sh", &marker, "cat");
    sh(
        &git,
        &sub,
        &["config", "filter.evil.clean", clean.to_str().unwrap()],
    );
    write(&sub, "s.txt", "two\n");
    sh(&git, &dir, &["config", "diff.submodule", "log"]);

    let got = changes(&dir, &git, None, DEFAULT_LIMITS).expect("changes succeed");
    assert_eq!(entry(&got, "sub").status, ChangeStatus::Modified);
    let diff =
        peroun_git::file_diff(&dir, &git, "sub", DEFAULT_LIMITS).expect("file_diff succeeds");
    let texts: Vec<&str> = diff
        .hunks
        .iter()
        .flat_map(|h| h.lines.iter().map(|l| l.text.as_str()))
        .collect();
    assert!(
        texts.iter().any(|t| t.starts_with("Subproject commit ")),
        "the submodule diff is not in the short form: {texts:?}"
    );
    assert!(!marker.exists(), "the submodule's clean filter ran");
}

/// A wrapper that points git at a global config file, since the tests cannot change their own
/// environment.
#[cfg(unix)]
fn git_with_global(git: &Path, dir: &Path, global: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let script = dir.join("git-wrapper");
    let body = format!(
        "#!/bin/sh\nGIT_CONFIG_GLOBAL='{}'\nexport GIT_CONFIG_GLOBAL\nexec '{}' \"$@\"\n",
        global.display(),
        git.display()
    );
    fs::write(&script, body).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    script
}

#[cfg(unix)]
#[test]
fn user_filter_drivers_still_apply() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    let tools = real(tmp.path()).join("tools");
    fs::create_dir_all(&tools).unwrap();
    let strip = tools.join("strip.sh");
    write(
        &tools,
        "strip.sh",
        "#!/bin/sh\ngrep -v '^local-only' || true\n",
    );
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&strip, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let global = tools.join("global-config");
    write(
        &tools,
        "global-config",
        &format!("[filter \"strip\"]\n\tclean = {}\n", strip.display()),
    );
    let wrapped = git_with_global(&git, &tools, &global);
    write(
        &dir,
        ".gitattributes",
        "u.txt filter=strip\n*.md filter=evil\n",
    );
    write(&dir, "u.txt", "one\n");
    write(&dir, "b.md", "one\n");
    sh(&wrapped, &dir, &["add", "-A"]);
    sh(&wrapped, &dir, &["commit", "-q", "-m", "synthetic commit"]);
    let marker = tools.join("clean-ran");
    let clean = marker_script(&tools, "clean.sh", &marker, "cat");
    sh(
        &git,
        &dir,
        &["config", "filter.evil.clean", clean.to_str().unwrap()],
    );
    write(&dir, "u.txt", "one\nlocal-only\n");
    write(&dir, "b.md", "one\ntwo\n");

    let got = changes(&dir, &wrapped, None, DEFAULT_LIMITS).expect("changes succeed");
    let u = got.files.iter().find(|f| f.path == "u.txt");
    assert!(
        u.is_none_or(|f| f.additions.is_none()),
        "the user's own driver was switched off: {got:?}"
    );
    let d = peroun_git::file_diff(&dir, &wrapped, "u.txt", DEFAULT_LIMITS).expect("file_diff");
    assert!(
        d.hunks.is_empty(),
        "the user's own driver was switched off: {d:?}"
    );
    assert_eq!(entry(&got, "b.md").additions, Some(1));
    assert!(!marker.exists(), "the repository's clean filter ran");
}
