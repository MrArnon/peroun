use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use peroun_git::{DEFAULT_LIMITS, GrepQuery, GrepResult, git_program, grep};
use tempfile::TempDir;

const KIB: usize = 1 << 10;
const MIB: usize = 1 << 20;

fn git_or_none() -> Option<PathBuf> {
    let path: Vec<PathBuf> =
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    git_program(&path)
}

fn plain(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy().into_owned();
    text.strip_prefix(r"\\?\").map_or(path, PathBuf::from)
}

/// A work tree holding `lines.txt`, written from `(byte, count)` runs.
fn repo(tmp: &TempDir, git: &Path, runs: &[(u8, usize)]) -> PathBuf {
    let dir = plain(fs::canonicalize(tmp.path()).unwrap());
    let ok = Command::new(git)
        .args(["init", "-q"])
        .current_dir(&dir)
        .status()
        .unwrap()
        .success();
    assert!(ok);
    let mut file = std::io::BufWriter::new(fs::File::create(dir.join("lines.txt")).unwrap());
    for &(byte, count) in runs {
        let piece = vec![byte; count.min(64 * KIB)];
        let mut left = count;
        while left > 0 {
            let n = left.min(piece.len());
            file.write_all(&piece[..n]).unwrap();
            left -= n;
        }
    }
    file.flush().unwrap();
    dir
}

fn search(dir: &Path, git: &Path, text: &str, regex: bool) -> GrepResult {
    let query = GrepQuery {
        text: text.to_string(),
        match_case: true,
        whole_word: false,
        regex,
        include: None,
    };
    grep(dir, git, &query, DEFAULT_LIMITS, &AtomicBool::new(false)).expect("grep succeeds")
}

#[test]
fn a_regex_line_is_done_at_its_first_match_past_the_window() {
    let Some(git) = git_or_none() else {
        eprintln!("skipped: no git program found");
        return;
    };
    let tmp = TempDir::new().unwrap();
    let dir = repo(
        &tmp,
        &git,
        &[(b'a', 1), (b'b', 300 * KIB), (b'a', MIB), (b'\n', 1)],
    );
    let started = Instant::now();
    let got = search(&dir, &git, "a", true);
    let took = started.elapsed();
    assert!(!got.timed_out);
    assert!(took < Duration::from_secs(5), "took {took:?}");
    assert_eq!(got.files.len(), 1);
    let hits = &got.files[0].hits;
    assert_eq!(hits.len(), 1);
    assert_eq!((hits[0].line, hits[0].column, hits[0].length), (1, 0, 1));
}

#[test]
fn a_line_whose_only_match_lies_past_the_window_shows_no_hit() {
    let Some(git) = git_or_none() else {
        eprintln!("skipped: no git program found");
        return;
    };
    let tmp = TempDir::new().unwrap();
    let dir = repo(
        &tmp,
        &git,
        &[
            (b'b', 300 * KIB),
            (b'x', 1),
            (b'\n', 1),
            (b'x', 1),
            (b'\n', 1),
        ],
    );
    for regex in [false, true] {
        let got = search(&dir, &git, "x", regex);
        assert_eq!(got.files.len(), 1, "regex: {regex}");
        let hits = &got.files[0].hits;
        let at: Vec<(u32, u32, u32)> = hits.iter().map(|h| (h.line, h.column, h.length)).collect();
        assert_eq!(at, [(2, 0, 1)], "regex: {regex}");
        assert_eq!(got.matches, 1, "regex: {regex}");
    }
}
