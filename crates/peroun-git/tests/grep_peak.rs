use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;

use peroun_git::{DEFAULT_LIMITS, GrepQuery, MAX_GREP_MATCHES, git_program, grep};
use tempfile::TempDir;

const MIB: usize = 1 << 20;
const RISE_MAX: u64 = 64 * MIB as u64;
const GIT_MAX: u64 = 48 * MIB as u64;

#[cfg(unix)]
fn peak() -> u64 {
    use nix::sys::resource::{UsageWho, getrusage};
    let rss = getrusage(UsageWho::RUSAGE_SELF).unwrap().max_rss() as u64;
    if cfg!(target_os = "macos") {
        rss
    } else {
        rss * 1024
    }
}

#[cfg(not(unix))]
fn peak() -> u64 {
    0
}

/// The largest peak of any child this process waited for.
#[cfg(unix)]
fn child_peak() -> u64 {
    use nix::sys::resource::{UsageWho, getrusage};
    let rss = getrusage(UsageWho::RUSAGE_CHILDREN).unwrap().max_rss() as u64;
    if cfg!(target_os = "macos") {
        rss
    } else {
        rss * 1024
    }
}

#[cfg(not(unix))]
fn child_peak() -> u64 {
    0
}

/// The peak's rise counts for one test only when each test runs in its own process.
fn bounded(before: u64, what: &str) {
    let rise = peak().saturating_sub(before);
    eprintln!("{what}: peak rose {} KiB", rise / 1024);
    if cfg!(unix) && std::env::var_os("NEXTEST").is_some() {
        assert!(rise < RISE_MAX, "{what}: peak rose {rise} bytes");
    }
}

/// Git's own peak, after it exited, is bounded too: it must not hold its output for Peroun.
fn git_bounded(what: &str) {
    let peak = child_peak();
    eprintln!("{what}: git peak {} KiB", peak / 1024);
    if cfg!(unix) && std::env::var_os("NEXTEST").is_some() {
        assert!(peak < GIT_MAX, "{what}: git peak {peak} bytes");
    }
}

fn plain(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy().into_owned();
    text.strip_prefix(r"\\?\").map_or(path, PathBuf::from)
}

/// A work tree holding one file of a single line of `a`, `len` bytes long, written in pieces.
fn one_line_repo(tmp: &TempDir, git: &Path, len: usize) -> PathBuf {
    let dir = plain(fs::canonicalize(tmp.path()).unwrap());
    let ok = Command::new(git)
        .args(["init", "-q"])
        .current_dir(&dir)
        .status()
        .unwrap()
        .success();
    assert!(ok);
    let mut file = fs::File::create(dir.join("dump.txt")).unwrap();
    let piece = vec![b'a'; 64 * 1024];
    let mut left = len;
    while left > 0 {
        let n = left.min(piece.len());
        file.write_all(&piece[..n]).unwrap();
        left -= n;
    }
    file.write_all(b"\n").unwrap();
    dir
}

/// A work tree holding one file of `count` copies of `line`.
fn lines_repo(tmp: &TempDir, git: &Path, line: &[u8], count: usize) -> PathBuf {
    let dir = plain(fs::canonicalize(tmp.path()).unwrap());
    let ok = Command::new(git)
        .args(["init", "-q"])
        .current_dir(&dir)
        .status()
        .unwrap()
        .success();
    assert!(ok);
    let mut file = std::io::BufWriter::new(fs::File::create(dir.join("lines.txt")).unwrap());
    for _ in 0..count {
        file.write_all(line).unwrap();
    }
    file.flush().unwrap();
    dir
}

fn query(text: &str, regex: bool) -> GrepQuery {
    GrepQuery {
        text: text.to_string(),
        match_case: true,
        whole_word: false,
        regex,
        include: None,
    }
}

fn git_or_none() -> Option<PathBuf> {
    let path: Vec<PathBuf> =
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    git_program(&path)
}

#[test]
fn one_character_in_a_long_line_stays_within_a_bounded_peak() {
    let Some(git) = git_or_none() else {
        eprintln!("skipped: no git program found");
        return;
    };
    let tmp = TempDir::new().unwrap();
    let dir = one_line_repo(&tmp, &git, MIB);
    let before = peak();
    let got = grep(
        &dir,
        &git,
        &query("a", false),
        DEFAULT_LIMITS,
        &AtomicBool::new(false),
    )
    .expect("grep succeeds");
    assert_eq!(got.matches, MAX_GREP_MATCHES);
    assert!(got.capped);
    bounded(before, "fixed");
    git_bounded("fixed");
}

#[test]
fn a_regex_over_a_long_line_stays_within_a_bounded_peak() {
    let Some(git) = git_or_none() else {
        eprintln!("skipped: no git program found");
        return;
    };
    let tmp = TempDir::new().unwrap();
    let dir = one_line_repo(&tmp, &git, 8 * MIB);
    let before = peak();
    let got = grep(
        &dir,
        &git,
        &query("a", true),
        DEFAULT_LIMITS,
        &AtomicBool::new(false),
    )
    .expect("grep succeeds");
    assert_eq!(got.files.len(), 1);
    let hits = &got.files[0].hits;
    assert!(!hits.is_empty() && hits.len() <= MAX_GREP_MATCHES);
    assert!(hits.iter().all(|h| h.length == 1 && h.text.len() <= 300));
    bounded(before, "regex");
    git_bounded("regex");
}

#[test]
fn many_matching_lines_keep_git_within_a_bounded_peak() {
    let Some(git) = git_or_none() else {
        eprintln!("skipped: no git program found");
        return;
    };
    let tmp = TempDir::new().unwrap();
    let dir = lines_repo(&tmp, &git, b"e\n", 4 * MIB);
    let got = grep(
        &dir,
        &git,
        &query("e", false),
        DEFAULT_LIMITS,
        &AtomicBool::new(false),
    )
    .expect("grep succeeds");
    assert_eq!(got.matches, MAX_GREP_MATCHES);
    assert!(got.capped);
    git_bounded("lines");
}
