use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use peroun_edit::compare::compare;
use peroun_git::{DEFAULT_LIMITS, DiffLine, FileDiff};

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

fn entries(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect()
}

fn diffed(path: &Path, bytes: &[u8], git: &Path, temp_dir: &Path) -> FileDiff {
    match compare(path, bytes, git, temp_dir, DEFAULT_LIMITS) {
        Ok(diff) => diff,
        Err(e) => panic!("compare failed: {e:?}"),
    }
}

fn changed(diff: &FileDiff) -> Vec<&DiffLine> {
    diff.hunks
        .iter()
        .flat_map(|h| &h.lines)
        .filter(|l| l.op != ' ')
        .collect()
}

#[test]
fn compare_shows_disk_against_the_text() {
    let git = git_or_skip!();
    let files = tempfile::tempdir().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let path = files.path().join("a.txt");
    fs::write(&path, "a\nb\n").unwrap();

    let diff = diffed(&path, b"a\nc\n", &git, temp.path());
    assert!(!diff.binary && !diff.too_large);
    assert_eq!(diff.hunks.len(), 1);
    let lines = changed(&diff);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!((lines[0].op, lines[0].text.as_str()), ('-', "b"));
    assert_eq!((lines[0].old_no, lines[0].new_no), (Some(2), None));
    assert_eq!((lines[1].op, lines[1].text.as_str()), ('+', "c"));
    assert_eq!((lines[1].old_no, lines[1].new_no), (None, Some(2)));
    assert_eq!(entries(temp.path()), Vec::<String>::new());

    let same = diffed(&path, b"a\nb\n", &git, temp.path());
    assert!(same.hunks.is_empty(), "{:?}", same.hunks);
    assert_eq!(entries(temp.path()), Vec::<String>::new());
    assert_eq!(fs::read(&path).unwrap(), b"a\nb\n");
}

#[cfg(unix)]
#[test]
fn compare_runs_no_repository_configuration() {
    let git = git_or_skip!();
    let outer = tempfile::tempdir().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let repo = outer.path().join("hostile");
    let script =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/editor/make-hostile-repo.sh");
    let built = Command::new("sh")
        .arg(&script)
        .arg(&repo)
        .output()
        .expect("sh runs");
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let markers = outer.path().join("markers.log");
    assert!(!markers.exists());

    let path = repo.join("beta.txt");
    let diff = diffed(
        &path,
        b"fake-sample alpha\nbeta edited\n",
        &git,
        temp.path(),
    );
    let lines = changed(&diff);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!((lines[0].op, lines[0].text.as_str()), ('-', "beta changed"));
    assert_eq!((lines[1].op, lines[1].text.as_str()), ('+', "beta edited"));

    let same = diffed(&path, &fs::read(&path).unwrap(), &git, temp.path());
    assert!(same.hunks.is_empty(), "{:?}", same.hunks);

    assert!(
        !markers.exists(),
        "a marker ran: {}",
        fs::read_to_string(&markers).unwrap_or_default()
    );
    assert_eq!(entries(temp.path()), Vec::<String>::new());
}
