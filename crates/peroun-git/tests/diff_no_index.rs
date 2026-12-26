use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use peroun_git::{DEFAULT_LIMITS, FileDiff, diff_no_index};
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

#[cfg(unix)]
fn sh(git: &Path, dir: &Path, args: &[&str]) {
    let out = Command::new(git)
        .args(["-c", "core.hooksPath=/dev/null/none"])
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

fn lines(d: &FileDiff) -> Vec<Vec<(char, String)>> {
    d.hunks
        .iter()
        .map(|h| h.lines.iter().map(|l| (l.op, l.text.clone())).collect())
        .collect()
}

#[test]
fn diff_no_index_compares_two_files() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = real(tmp.path()).join("work");
    fs::create_dir_all(&dir).unwrap();
    let a = dir.join("a.txt");
    let b = dir.join("b.txt");
    let same = dir.join("same.txt");
    fs::write(&a, "a\nb\n").unwrap();
    fs::write(&b, "a\nc\n").unwrap();
    fs::write(&same, "a\nb\n").unwrap();

    let d = diff_no_index(&git, &dir, &a, &b, DEFAULT_LIMITS).expect("the files differ");
    assert_eq!(d.hunks.len(), 1, "{d:?}");
    let changed: Vec<(char, String)> = lines(&d)[0]
        .iter()
        .filter(|(op, _)| *op != ' ')
        .cloned()
        .collect();
    assert_eq!(changed, [('-', "b".to_string()), ('+', "c".to_string())]);
    assert!(!d.binary && !d.too_large, "{d:?}");

    let d = diff_no_index(&git, &dir, &a, &same, DEFAULT_LIMITS).expect("equal files");
    assert!(d.hunks.is_empty(), "{d:?}");

    #[cfg(unix)]
    hostile_repository_runs_nothing(&git, &tmp);
}

#[cfg(unix)]
fn marker_script(dir: &Path, name: &str, marker: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let script = dir.join(name);
    let body = format!("#!/bin/sh\ntouch '{}'\ncat\n", marker.display());
    fs::write(&script, body).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    script
}

#[cfg(unix)]
fn hostile_repository_runs_nothing(git: &Path, tmp: &TempDir) {
    let base = real(tmp.path());
    let tools = base.join("tools");
    fs::create_dir_all(&tools).unwrap();
    let marker = tools.join("marker-ran");
    let script = marker_script(&tools, "marker.sh", &marker);
    let script = script.to_str().unwrap();

    let outer = base.join("hostile");
    fs::create_dir_all(&outer).unwrap();
    sh(git, &outer, &["init", "-q"]);
    for (key, value) in [
        ("diff.external", script),
        ("diff.marker.textconv", script),
        ("core.pager", script),
        ("core.fsmonitor", script),
        ("filter.marker.clean", script),
    ] {
        sh(git, &outer, &["config", key, value]);
    }
    fs::write(
        outer.join(".gitattributes"),
        "* diff=marker filter=marker\n",
    )
    .unwrap();

    let dir = outer.join("work");
    fs::create_dir_all(&dir).unwrap();
    let a = dir.join("a.txt");
    let b = dir.join("b.txt");
    fs::write(&a, "a\nb\n").unwrap();
    fs::write(&b, "a\nc\n").unwrap();
    fs::write(dir.join(".gitattributes"), "* diff=marker filter=marker\n").unwrap();

    let d = diff_no_index(git, &dir, &a, &b, DEFAULT_LIMITS).expect("the files differ");
    assert!(!marker.exists(), "a configured program ran");
    assert_eq!(d.hunks.len(), 1, "{d:?}");
    let changed: Vec<(char, String)> = lines(&d)[0]
        .iter()
        .filter(|(op, _)| *op != ' ')
        .cloned()
        .collect();
    assert_eq!(changed, [('-', "b".to_string()), ('+', "c".to_string())]);
}
