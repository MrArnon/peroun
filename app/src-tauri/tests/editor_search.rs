use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use peroun_lib::editor::search::{SearchRuns, files_search_with};
use peroun_lib::editor::{SearchFile, SearchHit, SearchQuery, SearchResults};
use serde_json::json;

const REFUSED: &str = "Not a folder Peroun knows";

fn git_program() -> PathBuf {
    peroun_git::git_program(&peroun_paths::Env::current().path).expect("git not found")
}

fn git(repo: &Path, args: &[&str]) {
    let status = Command::new(git_program())
        .arg("-C")
        .arg(repo)
        .args([
            "-c",
            "user.name=Fake Person",
            "-c",
            "user.email=fake@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.autocrlf=false",
        ])
        .args(args)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

// Git for Windows does not take verbatim `\\?\` paths.
fn plain(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy().into_owned();
    text.strip_prefix(r"\\?\").map_or(path, PathBuf::from)
}

fn repo() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let repo = plain(fs::canonicalize(tmp.path()).unwrap()).join("demo-repo");
    fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q"]);
    (tmp, repo)
}

fn write(dir: &Path, rel: &str, body: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn query(text: &str) -> SearchQuery {
    SearchQuery {
        text: text.to_string(),
        match_case: true,
        whole_word: false,
        regex: false,
        include: None,
    }
}

fn paths(got: &SearchResults) -> Vec<&str> {
    let mut all: Vec<&str> = got.files.iter().map(|f| f.path.as_str()).collect();
    all.sort_unstable();
    all
}

fn spots(got: &SearchResults, path: &str) -> Vec<(u32, u32, u32)> {
    let file = got
        .files
        .iter()
        .find(|f| f.path == path)
        .unwrap_or_else(|| panic!("{path} missing from {:?}", paths(got)));
    file.hits
        .iter()
        .map(|h| (h.line, h.column, h.length))
        .collect()
}

#[cfg(unix)]
fn script(tools: &Path, name: &str, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(tools).unwrap();
    let path = tools.join(name);
    fs::write(&path, body).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

#[cfg(unix)]
fn sleeping_git(tools: &Path, pid_file: &Path) -> PathBuf {
    let body = format!(
        "#!/bin/sh\ncase \" $* \" in\n  *\" rev-parse \"*) echo true; exit 0 ;;\n  \
         *\" grep \"*)\n    echo $$ > '{}'\n    \
         printf 'a.txt\\0%s\\0%s\\0%s\\n' 1 1 fake-needle\n    exec sleep 30 ;;\nesac\nexit 0\n",
        pid_file.display()
    );
    script(tools, "fake-git", &body)
}

#[cfg(unix)]
fn alive(pid: &str) -> bool {
    Command::new("kill")
        .args(["-0", pid])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[test]
fn search_needs_a_known_folder() {
    let (_tmp, dir) = repo();
    let other = dir.parent().unwrap().join("other-folder");
    write(&other, "a.txt", "fake-needle\n");
    let known = vec![dir.clone()];
    let runs = SearchRuns::default();
    #[cfg(unix)]
    let marker = dir.parent().unwrap().join("git-ran");
    #[cfg(unix)]
    let git = script(
        &dir.parent().unwrap().join("tools"),
        "marker-git",
        &format!("#!/bin/sh\ntouch '{}'\nexit 0\n", marker.display()),
    );
    #[cfg(not(unix))]
    let git = git_program();

    for cwd in [text(&other), text(&dir.join("..").join("other-folder"))] {
        let got = files_search_with(&runs, &cwd, &query("fake-needle"), &known, &git);
        assert_eq!(got.map(|_| ()), Err(REFUSED.to_string()), "cwd {cwd}");
    }
    #[cfg(unix)]
    assert!(!marker.exists(), "git ran for an unknown folder");
}

#[cfg(unix)]
#[test]
fn a_newer_search_stops_the_older() {
    use std::time::{Duration, Instant};
    let (_tmp, dir) = repo();
    write(&dir, "a.txt", "fake-needle first\n");
    let tools = dir.parent().unwrap().join("tools");
    let pid_file = tools.join("pid");
    let fake = sleeping_git(&tools, &pid_file);
    let real = git_program();
    let known = vec![dir.clone()];
    let runs = SearchRuns::default();
    let cwd = text(&dir);

    let (first, second, took) = std::thread::scope(|scope| {
        let started = Instant::now();
        let older =
            scope.spawn(|| files_search_with(&runs, &cwd, &query("fake-needle"), &known, &fake));
        let deadline = Instant::now() + Duration::from_secs(10);
        while !pid_file.exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(pid_file.exists(), "the first search never ran its git");
        std::thread::sleep(Duration::from_millis(300));
        let second = files_search_with(&runs, &cwd, &query("fake-needle"), &known, &real);
        let first = older.join().unwrap();
        (first, second, started.elapsed())
    });

    assert!(
        took < Duration::from_secs(5),
        "the older search ran on: {took:?}"
    );
    let first = first.expect("the stopped search answers");
    assert!(first.files.is_empty(), "{:?}", paths(&first));
    assert_eq!(first.matches, 0);
    assert!(!first.capped && !first.timed_out && first.error.is_none());

    let second = second.expect("the newer search answers");
    assert_eq!(paths(&second), ["a.txt"]);
    assert_eq!(spots(&second, "a.txt"), [(1, 0, 11)]);
    assert_eq!(second.matches, 1);

    let pid = fs::read_to_string(&pid_file).unwrap();
    let pid = pid.trim();
    let deadline = Instant::now() + Duration::from_millis(500);
    while alive(pid) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!alive(pid), "the older search's git {pid} still runs");
}

#[test]
fn results_have_relative_paths() {
    let (_tmp, dir) = repo();
    write(
        &dir,
        "src/a.ts",
        "const Fake = 1;\nconst fake = 2;\nconst Fakery = 3;\n",
    );
    write(&dir, "src/deep/b.ts", "let x = Fake;\n");
    write(&dir, "other.ts", "Fake\n");
    let known = vec![dir.clone()];
    let runs = SearchRuns::default();
    let git = git_program();

    let words = SearchQuery {
        whole_word: true,
        include: Some("src/**".to_string()),
        ..query("Fake")
    };
    let got = files_search_with(&runs, &text(&dir), &words, &known, &git).unwrap();
    assert_eq!(paths(&got), ["src/a.ts", "src/deep/b.ts"]);
    assert_eq!(spots(&got, "src/a.ts"), [(1, 6, 4)]);
    assert_eq!(spots(&got, "src/deep/b.ts"), [(1, 8, 4)]);
    assert_eq!(got.matches, 2);
    let hit = &got
        .files
        .iter()
        .find(|f| f.path == "src/a.ts")
        .unwrap()
        .hits[0];
    assert_eq!((hit.text.as_str(), hit.cut), ("const Fake = 1;", 0));

    let pattern = SearchQuery {
        match_case: false,
        regex: true,
        ..query("fa[k]e")
    };
    let got = files_search_with(&runs, &text(&dir), &pattern, &known, &git).unwrap();
    assert_eq!(paths(&got), ["other.ts", "src/a.ts", "src/deep/b.ts"]);
    assert_eq!(spots(&got, "src/a.ts"), [(1, 6, 4), (2, 6, 4), (3, 6, 4)]);
    assert_eq!(got.matches, 5);
    assert!(!got.capped && !got.timed_out && got.error.is_none());
}

#[test]
fn search_dto_shapes() {
    let results = SearchResults {
        files: vec![SearchFile {
            path: "src/a.ts".to_string(),
            hits: vec![SearchHit {
                line: 1,
                column: 6,
                length: 4,
                text: "const Fake = 1;".to_string(),
                cut: 0,
            }],
        }],
        matches: 1,
        capped: false,
        timed_out: false,
        error: None,
    };
    assert_eq!(
        serde_json::to_value(&results).unwrap(),
        json!({
            "files": [{
                "path": "src/a.ts",
                "hits": [{ "line": 1, "column": 6, "length": 4, "text": "const Fake = 1;", "cut": 0 }],
            }],
            "matches": 1,
            "capped": false,
            "timedOut": false,
            "error": null,
        })
    );
}
