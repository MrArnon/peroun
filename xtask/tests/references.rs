use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use xtask::references::{ALLOWED_EMAILS, Finding, read_words, scan, scan_text, step};

fn private_address() -> String {
    format!("{}@{}", "someone", "elsewhere.org")
}

fn zorblat() -> Vec<String> {
    vec!["Zorblat".to_string()]
}

fn assert_hides_word(findings: &[Finding]) {
    for f in findings {
        let fields = format!("{} {} {}", f.path, f.line, f.rule).to_lowercase();
        assert!(
            !fields.contains("zorblat"),
            "a finding shows the word: {f:?}"
        );
    }
}

fn git_repo(files: &[(&str, &[u8])]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (path, bytes) in files {
        let full = dir.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, bytes).unwrap();
    }
    git(dir.path(), &["init", "-q"]);
    git(dir.path(), &["add", "-A"]);
    dir
}

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?} failed");
}

fn sorted(mut findings: Vec<Finding>) -> Vec<Finding> {
    findings.sort_by(|a, b| (&a.path, a.line, &a.rule).cmp(&(&b.path, b.line, &b.rule)));
    findings
}

fn finding(path: &str, line: usize, rule: &str) -> Finding {
    Finding {
        path: path.into(),
        line,
        rule: rule.into(),
    }
}

#[test]
fn reserved_and_allowed_addresses_pass() {
    let mut lines: Vec<String> = [
        "p@h.invalid",
        "x@y.test",
        "a@b.example",
        "q@host.localhost",
        "test@example.com",
        "n@example.org",
        "tool@1.53.0",
        "pw@127.0.0.1",
    ]
    .iter()
    .map(|s| format!("see {s} here"))
    .collect();
    lines.extend(
        ALLOWED_EMAILS
            .iter()
            .map(|a| format!("by {}", a.to_uppercase())),
    );
    let findings = scan_text("notes.md", &lines.join("\n"), &[]);
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn other_addresses_are_found() {
    let address = format!("{}@{}", "Some.One", "Elsewhere.ORG");
    let text = format!("first\nsecond\nmail {address} now\n");
    let findings = scan_text("docs/notes.md", &text, &[]);
    assert_eq!(
        findings,
        vec![finding(
            "docs/notes.md",
            3,
            &format!("address {}@{}", "some.one", "elsewhere.org")
        )]
    );

    let other = format!("{}@{}", "another", "elsewhere.net");
    let text = format!("{} and {other}\n", private_address());
    let findings = scan_text("notes.md", &text, &[]);
    assert_eq!(findings.len(), 2, "{findings:?}");
    assert!(
        findings
            .iter()
            .all(|f| f.line == 1 && f.rule.starts_with("address "))
    );
}

#[test]
fn file_names_are_not_addresses() {
    let text = "see @a.txt\nicons/128x128@2x.png\nx@notes.md\n";
    let findings = scan_text("notes.md", text, &[]);
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn synthetic_home_folders_pass() {
    let text = [
        "/Users/me/x",
        "/Users/a b",
        "/home/demo/s.mjs",
        "/home/",
        "/home/runner/work",
        r"C:\Users\me",
        "C:/Users/someone",
        "c:/users/demo",
        r"D:\\Users\\fake-user",
    ]
    .join("\n");
    let findings = scan_text("notes.md", &text, &[]);
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn other_home_folders_are_found() {
    for folder in [
        format!("/Users/{}", "jdoe"),
        format!("/home/{}", "jdoe"),
        format!("C:\\Users\\{}", "jdoe"),
        format!("c:\\users\\{}", "jdoe"),
        format!("c:/users/{}", "jdoe"),
        format!("C:\\\\USERS\\\\{}", "jdoe"),
    ] {
        let text = format!("cd {folder}/src\n");
        let findings = scan_text("notes.md", &text, &[]);
        assert_eq!(findings.len(), 1, "{folder}: {findings:?}");
        assert_eq!(findings[0].line, 1);
        assert!(findings[0].rule.starts_with("home folder"), "{findings:?}");
    }
}

#[test]
fn private_words_are_found_without_showing_them() {
    let findings = scan_text("notes.md", "intro\nthe zorblat team\n", &zorblat());
    assert_eq!(findings, vec![finding("notes.md", 2, "a private word")]);
    assert_hides_word(&findings);
}

#[test]
fn a_part_of_a_listed_word_is_not_shown() {
    let folder = "home folder holding a private word";
    let address = "address holding a private word";
    let cases = [
        (
            format!("cd /Users/{}/src", "Zorblat Qux"),
            "Zorblat Qux",
            folder,
        ),
        (
            format!("cd /home/{}/src", "zorblat"),
            "zorblat laptop",
            folder,
        ),
        (
            format!("url = {}@{}:zorblat/platform.git", "git", "git.zorblat.io"),
            "zorblat/platform",
            address,
        ),
        (
            format!("mail {}@{}", "x", "zorblat.io"),
            "Zorblat Corp",
            address,
        ),
    ];
    for (line, word, rule) in cases {
        let findings = scan_text("notes.md", &line, &[word.to_string()]);
        assert_eq!(findings, vec![finding("notes.md", 1, rule)], "{line}");
        assert_hides_word(&findings);
    }

    let folder = format!("/Users/{}", "jdoe");
    let findings = scan_text("notes.md", &folder, &["Zorblat Qux".to_string()]);
    assert_eq!(
        findings,
        vec![finding("notes.md", 1, &format!("home folder {folder}"))]
    );
}

#[test]
fn words_in_matches_are_not_shown() {
    let address = format!("{}@{}", "jane", "zorblat-mail.org");
    let findings = scan_text("notes.md", &address, &zorblat());
    assert_eq!(
        findings,
        vec![finding("notes.md", 1, "address holding a private word")]
    );
    assert_hides_word(&findings);

    let folder = format!("/home/{}", "zorblat");
    let findings = scan_text("notes.md", &folder, &zorblat());
    assert_eq!(
        findings,
        vec![finding("notes.md", 1, "home folder holding a private word")]
    );
    assert_hides_word(&findings);

    let text = format!("{address}\n{folder}\n");
    let findings = sorted(scan_text("notes.md", &text, &zorblat()));
    assert_eq!(
        findings,
        vec![
            finding("notes.md", 1, "address holding a private word"),
            finding("notes.md", 2, "home folder holding a private word"),
        ]
    );
    assert_hides_word(&findings);
}

#[test]
fn private_words_file_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("words.txt");
    fs::write(&file, "Zorblat\n\n# note\n  Quux  \n").unwrap();
    assert_eq!(
        read_words(&file).unwrap(),
        vec!["Zorblat".to_string(), "Quux".to_string()]
    );

    let missing = dir.path().join("no-such-words.txt");
    let err = read_words(&missing).unwrap_err();
    assert!(err.contains(&missing.display().to_string()), "{err}");
}

#[test]
fn scan_reads_tracked_text_files() {
    let line = format!("contact {}\n", private_address());
    let home = format!("source = \"file:///Users/{}/mirror\"\n", "jdoe");
    let lock = format!("{line}{home}");
    let mut binary = vec![0u8, 1, 2, 0];
    binary.extend_from_slice(line.as_bytes());
    let dir = git_repo(&[
        ("Cargo.lock", lock.as_bytes()),
        ("app/ui/package-lock.json", line.as_bytes()),
        ("THIRD_PARTY_NOTICES.md", line.as_bytes()),
        ("data.bin", binary.as_slice()),
        ("notes.md", line.as_bytes()),
        ("gone.md", line.as_bytes()),
    ]);
    fs::write(dir.path().join("untracked.md"), &line).unwrap();
    fs::remove_file(dir.path().join("gone.md")).unwrap();

    let findings = sorted(scan(dir.path(), &[]).unwrap());
    assert_eq!(findings.len(), 2, "{findings:?}");
    assert_eq!(findings[0].path, "Cargo.lock");
    assert_eq!(findings[0].line, 2);
    assert!(findings[0].rule.starts_with("home folder"), "{findings:?}");
    assert_eq!(
        findings[1],
        finding("notes.md", 1, &format!("address {}", private_address()))
    );
}

#[test]
fn words_in_skipped_files_and_paths_are_found() {
    let notes = format!("plain notes\nmail {}\n", private_address());
    let dir = git_repo(&[
        (
            "package-lock.json",
            "{\n  \"name\": \"zorblat-ui\"\n}\n".as_bytes(),
        ),
        ("docs/zorblat-notes.md", notes.as_bytes()),
    ]);
    let masked = "<a path holding a private word>";
    let findings = sorted(scan(dir.path(), &zorblat()).unwrap());
    assert_eq!(
        findings,
        sorted(vec![
            finding("package-lock.json", 2, "a private word"),
            finding(masked, 1, "a private word in the path"),
            finding(masked, 2, &format!("address {}", private_address())),
        ])
    );
    assert_hides_word(&findings);
}

#[test]
fn step_reports_the_word_list() {
    let dir = git_repo(&[("notes.md", format!("{}\n", private_address()).as_bytes())]);
    assert_eq!(
        step(dir.path(), None).unwrap(),
        vec![
            "private words: not set".to_string(),
            format!("notes.md:1: address {}", private_address()),
        ]
    );

    let lists = tempfile::tempdir().unwrap();
    let missing = lists.path().join("missing-words.txt");
    let err = step(dir.path(), Some(&missing)).unwrap_err();
    assert!(err.contains(&missing.display().to_string()), "{err}");

    let words = lists.path().join("words.txt");
    fs::write(&words, "Quux\nBlorp\n").unwrap();
    let lines = step(dir.path(), Some(&words)).unwrap();
    assert_eq!(lines[0], "private words: 2");
}

#[test]
fn the_repository_has_no_private_references() {
    let root: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let findings = scan(&root, &[]).unwrap();
    assert!(findings.is_empty(), "{findings:?}");
}
