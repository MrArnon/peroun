use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;

use peroun_git::{
    DEFAULT_LIMITS, GitError, GrepFile, GrepHit, GrepQuery, GrepResult, HIT_TEXT_CHARS,
    MAX_GREP_FILES, MAX_GREP_MATCHES, git_program, grep,
};
use tempfile::TempDir;

fn git_or_none() -> Option<PathBuf> {
    let path: Vec<PathBuf> =
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    git_program(&path)
}

macro_rules! git_or_skip {
    () => {
        match git_or_none() {
            Some(git) => git,
            None => {
                eprintln!("skipped: no git program found");
                return;
            }
        }
    };
}

// Git for Windows does not take verbatim `\\?\` paths.
fn plain(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy().into_owned();
    text.strip_prefix(r"\\?\").map_or(path, PathBuf::from)
}

fn folder(tmp: &TempDir, name: &str) -> PathBuf {
    let dir = plain(fs::canonicalize(tmp.path()).unwrap()).join(name);
    fs::create_dir_all(&dir).unwrap();
    dir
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
    let dir = folder(tmp, "repo");
    sh(git, &dir, &["init", "-q"]);
    dir
}

fn write(dir: &Path, rel: &str, body: impl AsRef<[u8]>) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}

fn query(text: &str) -> GrepQuery {
    GrepQuery {
        text: text.to_string(),
        match_case: true,
        whole_word: false,
        regex: false,
        include: None,
    }
}

fn regex(text: &str) -> GrepQuery {
    GrepQuery {
        regex: true,
        ..query(text)
    }
}

fn run(dir: &Path, git: &Path, q: &GrepQuery) -> GrepResult {
    let stop = AtomicBool::new(false);
    grep(dir, git, q, DEFAULT_LIMITS, &stop).expect("grep succeeds")
}

fn file<'a>(got: &'a GrepResult, path: &str) -> &'a GrepFile {
    got.files
        .iter()
        .find(|f| f.path == path)
        .unwrap_or_else(|| panic!("{path} missing from {got:?}"))
}

fn paths(got: &GrepResult) -> Vec<&str> {
    let mut all: Vec<&str> = got.files.iter().map(|f| f.path.as_str()).collect();
    all.sort_unstable();
    all
}

fn spots(hits: &[GrepHit]) -> Vec<(u32, u32, u32)> {
    hits.iter().map(|h| (h.line, h.column, h.length)).collect()
}

#[test]
fn fixed_strings_are_marked_on_every_occurrence() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "a.txt", "alpha beta alpha\nnothing here\n");

    let got = run(&dir, &git, &query("alpha"));
    assert_eq!(paths(&got), ["a.txt"]);
    assert_eq!(spots(&file(&got, "a.txt").hits), [(1, 0, 5), (1, 11, 5)]);
    assert_eq!(got.matches, 2);
    assert!(!got.capped && !got.timed_out && got.error.is_none());
}

#[test]
fn case_and_whole_word() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "a.txt", "Alpha alphabet\n");

    let folded = GrepQuery {
        match_case: false,
        ..query("alpha")
    };
    let got = run(&dir, &git, &folded);
    assert_eq!(spots(&file(&got, "a.txt").hits), [(1, 0, 5), (1, 6, 5)]);

    let got = run(&dir, &git, &query("alpha"));
    assert_eq!(spots(&file(&got, "a.txt").hits), [(1, 6, 5)]);

    let word = GrepQuery {
        whole_word: true,
        ..folded
    };
    let got = run(&dir, &git, &word);
    assert_eq!(spots(&file(&got, "a.txt").hits), [(1, 0, 5)]);
}

#[test]
fn regular_expressions() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "a.txt", "a1 a22\nb3\n");

    let got = run(&dir, &git, &regex("a[0-9]+"));
    assert_eq!(paths(&got), ["a.txt"]);
    assert_eq!(spots(&file(&got, "a.txt").hits), [(1, 0, 2), (1, 3, 3)]);
    assert_eq!(got.matches, 2);
}

#[test]
fn regex_columns_after_the_first() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "a.txt", "xx ab yyyy ab z ab\n");

    let got = run(&dir, &git, &regex("a+b"));
    assert_eq!(
        spots(&file(&got, "a.txt").hits),
        [(1, 3, 2), (1, 11, 2), (1, 16, 2)]
    );
}

#[test]
fn a_query_starting_with_a_dash_is_text() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "a.txt", "x -n y\n");
    write(&dir, "b.txt", "plain line\n");

    let got = run(&dir, &git, &query("-n"));
    assert_eq!(paths(&got), ["a.txt"]);
    let hits = &file(&got, "a.txt").hits;
    assert_eq!(spots(hits), [(1, 2, 2)]);
    assert_eq!(hits[0].text, "x -n y");
}

#[test]
fn include_glob() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    for rel in [
        "src/a.ts",
        "src/deep/b.ts",
        "other/c.ts",
        "top.ts",
        "src/d.js",
    ] {
        write(&dir, rel, "fake-needle\n");
    }

    let scoped = GrepQuery {
        include: Some("src/**/*.ts".to_string()),
        ..query("fake-needle")
    };
    let got = run(&dir, &git, &scoped);
    assert_eq!(paths(&got), ["src/a.ts", "src/deep/b.ts"]);

    let stop = AtomicBool::new(false);
    for include in ["/etc", "../x", ":(top)x", "a\0b"] {
        let bad = GrepQuery {
            include: Some(include.to_string()),
            ..query("fake-needle")
        };
        assert_eq!(
            grep(&dir, &git, &bad, DEFAULT_LIMITS, &stop),
            Err(GitError::Failed("This search is not valid".to_string())),
            "include {include:?}"
        );
    }
}

#[test]
fn ignored_and_binary_files_are_not_searched() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, ".gitignore", "ignored.txt\nbuild/\n");
    write(&dir, "tracked.txt", "fake-needle tracked\n");
    sh(&git, &dir, &["add", "-A"]);
    sh(&git, &dir, &["commit", "-q", "-m", "synthetic commit"]);
    write(&dir, "ignored.txt", "fake-needle ignored\n");
    write(&dir, "build/out.txt", "fake-needle built\n");
    write(&dir, "binary.dat", b"fake-needle\0binary\n");
    write(&dir, "untracked.txt", "fake-needle untracked\n");

    let got = run(&dir, &git, &query("fake-needle"));
    assert_eq!(paths(&got), ["tracked.txt", "untracked.txt"]);
}

#[test]
fn outside_a_work_tree() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = folder(&tmp, "plain");
    write(&dir, ".gitignore", "skip.txt\n");
    write(&dir, "keep.txt", "fake-needle kept\n");
    write(&dir, "skip.txt", "fake-needle skipped\n");
    write(&dir, "sub/deeper.txt", "fake-needle deeper\n");

    let got = run(&dir, &git, &query("fake-needle"));
    assert_eq!(paths(&got), ["keep.txt", "sub/deeper.txt"]);
    assert_eq!(spots(&file(&got, "keep.txt").hits), [(1, 0, 11)]);
}

#[test]
fn unicode_columns_are_utf16() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "a.txt", "\u{e9}\u{1f600} alpha\n");

    let got = run(&dir, &git, &query("alpha"));
    let hits = &file(&got, "a.txt").hits;
    assert_eq!(spots(hits), [(1, 4, 5)]);
    assert_eq!(hits[0].text, "\u{e9}\u{1f600} alpha");
    assert_eq!(hits[0].cut, 0);
}

#[test]
fn long_lines_are_cut_around_the_match() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    let line = format!("{}fake-needle{}", "x".repeat(5_000), "y".repeat(4_989));
    assert_eq!(line.chars().count(), 10_000);
    write(&dir, "a.txt", format!("{line}\n"));

    let got = run(&dir, &git, &query("fake-needle"));
    let hits = &file(&got, "a.txt").hits;
    assert_eq!(spots(hits), [(1, 5_000, 11)]);
    let hit = &hits[0];
    assert!(
        hit.text.chars().count() <= HIT_TEXT_CHARS,
        "{}",
        hit.text.len()
    );
    assert!(hit.cut > 0 && hit.cut <= hit.column, "cut {}", hit.cut);
    let start = (hit.column - hit.cut) as usize;
    assert!(
        hit.text[start..].starts_with("fake-needle"),
        "the match is not at column - cut in {:?}",
        hit.text
    );
    assert_eq!(
        hit.text,
        line[hit.cut as usize..hit.cut as usize + hit.text.len()]
    );
}

#[test]
fn caps_stop_the_search() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    let body: String = (0..300).map(|i| format!("fake-needle {i}\n")).collect();
    for f in 0..10 {
        write(&dir, &format!("lines/f{f}.txt"), &body);
    }
    let got = run(&dir, &git, &query("fake-needle"));
    let hits: usize = got.files.iter().map(|f| f.hits.len()).sum();
    assert_eq!((got.matches, hits), (MAX_GREP_MATCHES, MAX_GREP_MATCHES));
    assert!(got.capped);

    let many = folder(&tmp, "many");
    sh(&git, &many, &["init", "-q"]);
    for f in 0..600 {
        write(&many, &format!("f{f:03}.txt"), "fake-needle once\n");
    }
    let got = run(&many, &git, &query("fake-needle"));
    assert_eq!(got.files.len(), MAX_GREP_FILES);
    assert!(got.files.iter().all(|f| f.hits.len() == 1));
    assert!(got.capped);
}

#[test]
fn odd_file_names_are_literal() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "[ab].ts", "q1\n");
    write(&dir, "a.ts", "q22 q333\n");
    write(&dir, "b.ts", "nothing\n");
    if cfg!(unix) {
        write(&dir, ":x.ts", "zz q4444\n");
    }

    let got = run(&dir, &git, &regex("q[0-9]+"));
    let mut expected = vec!["[ab].ts", "a.ts"];
    if cfg!(unix) {
        expected.insert(0, ":x.ts");
        assert_eq!(spots(&file(&got, ":x.ts").hits), [(1, 3, 5)]);
    }
    assert_eq!(paths(&got), expected);
    assert_eq!(spots(&file(&got, "[ab].ts").hits), [(1, 0, 2)]);
    assert_eq!(spots(&file(&got, "a.ts").hits), [(1, 0, 3), (1, 4, 4)]);
}

#[test]
fn regex_hits_never_split_a_character() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "a.txt", "\u{e9}\u{1f600}\n");

    let got = run(&dir, &git, &regex("\u{e9}."));
    let hits = &file(&got, "a.txt").hits;
    assert_eq!(spots(hits), [(1, 0, 3)]);
    assert_eq!(hits[0].text, "\u{e9}\u{1f600}");
}

#[test]
fn crlf_lines_lose_their_cr() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "a.txt", "fake-needle one\r\nsecond\r\n");

    let got = run(&dir, &git, &query("fake-needle"));
    let hits = &file(&got, "a.txt").hits;
    assert_eq!(spots(hits), [(1, 0, 11)]);
    assert_eq!(hits[0].text, "fake-needle one");
}

#[cfg(unix)]
fn sleeping_git(tools: &Path, pid_file: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let script = tools.join("fake-git");
    let body = format!(
        "#!/bin/sh\ncase \" $* \" in\n  *\" rev-parse \"*) echo true; exit 0 ;;\n  \
         *\" grep \"*)\n    echo $$ > '{}'\n    \
         printf 'a.txt\\0%s\\0%s\\0%s\\n' 1 1 fake-needle\n    exec sleep 30 ;;\nesac\nexit 0\n",
        pid_file.display()
    );
    fs::write(&script, body).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    script
}

#[cfg(unix)]
fn alive(pid: &str) -> bool {
    Command::new("kill")
        .args(["-0", pid])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(unix)]
#[test]
fn stop_ends_a_run() {
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};
    let tmp = TempDir::new().unwrap();
    let dir = folder(&tmp, "work");
    write(&dir, "a.txt", "fake-needle\n");
    let tools = folder(&tmp, "tools");
    let pid_file = tools.join("pid");
    let git = sleeping_git(&tools, &pid_file);
    let stop = AtomicBool::new(false);

    let (got, waited) = std::thread::scope(|scope| {
        let run = scope.spawn(|| grep(&dir, &git, &query("fake-needle"), DEFAULT_LIMITS, &stop));
        let deadline = Instant::now() + Duration::from_secs(10);
        while !pid_file.exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(pid_file.exists(), "the fake git never ran grep");
        std::thread::sleep(Duration::from_millis(500));
        stop.store(true, Ordering::SeqCst);
        let asked = Instant::now();
        let got = run.join().unwrap();
        (got, asked.elapsed())
    });

    assert!(waited < Duration::from_secs(1), "stopping took {waited:?}");
    let got = got.expect("a stopped run answers what it had");
    assert_eq!(paths(&got), ["a.txt"]);
    assert_eq!(spots(&file(&got, "a.txt").hits), [(1, 0, 11)]);
    let pid = fs::read_to_string(&pid_file).unwrap();
    let pid = pid.trim();
    let deadline = Instant::now() + Duration::from_millis(200);
    while alive(pid) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!alive(pid), "the fake git {pid} still runs");
}

#[test]
fn invalid_patterns_say_so() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let dir = repo(&tmp, &git);
    write(&dir, "a.txt", "a( b\n");

    let got = run(&dir, &git, &regex("a("));
    let error = got.error.as_deref().expect("an invalid pattern says so");
    assert!(error.starts_with("fatal:"), "{error}");
    assert!(
        !error.contains('\n') && error.chars().count() <= 200,
        "{error}"
    );
    assert!(got.files.is_empty());
    assert_eq!(got.matches, 0);
}

#[cfg(unix)]
#[test]
fn repository_programs_never_run() {
    let git = git_or_skip!();
    let tmp = TempDir::new().unwrap();
    let base = folder(&tmp, "hostile");
    let dir = base.join("repo");
    let script =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/editor/make-hostile-repo.sh");
    let made = Command::new("sh").arg(&script).arg(&dir).output().unwrap();
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let log = base.join("markers.log");
    assert!(!log.exists());

    let got = run(&dir, &git, &query("fake-sample"));
    assert_eq!(paths(&got), ["beta.txt"]);
    assert_eq!(spots(&file(&got, "beta.txt").hits), [(1, 0, 11)]);
    let got = run(&dir, &git, &regex("gamm?a"));
    assert_eq!(paths(&got), ["gamma.txt"]);
    assert_eq!(spots(&file(&got, "gamma.txt").hits), [(1, 0, 5)]);
    assert!(
        !log.exists(),
        "a repository program ran: {}",
        fs::read_to_string(&log).unwrap_or_default()
    );
}
