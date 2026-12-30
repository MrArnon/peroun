use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use peroun_git::stage::{ApplyTo, HunkRefusal, apply, hunk_patch};
use peroun_git::step::StepCancel;
use peroun_git::{DEFAULT_LIMITS, FileDiff, Side, file_diff_side};
use serde_json::Value;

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

// Git for Windows does not take verbatim `\\?\` paths.
fn real(path: &Path) -> PathBuf {
    let path = fs::canonicalize(path).unwrap();
    let text = path.to_string_lossy().into_owned();
    text.strip_prefix(r"\\?\").map_or(path, PathBuf::from)
}

const UNSET: [&str; 7] = [
    "GIT_ASKPASS",
    "SSH_ASKPASS",
    "GIT_SSH",
    "GIT_SSH_COMMAND",
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
];

struct Repo {
    _tmp: TempDir,
    top: PathBuf,
    home: PathBuf,
    git: PathBuf,
    // What the steps get: on Unix a wrapper that gives git the temporary home.
    step_git: PathBuf,
}

impl Repo {
    fn new() -> Option<Repo> {
        let git = find_git()?;
        let tmp = TempDir::new().unwrap();
        let base = real(tmp.path());
        let home = base.join("home");
        let top = base.join("repo");
        fs::create_dir_all(home.join(".config")).unwrap();
        fs::write(home.join(".gitconfig"), "").unwrap();
        fs::create_dir_all(&top).unwrap();
        let step_git = wrap(&git, &home, &base);
        let r = Repo {
            _tmp: tmp,
            top,
            home,
            git,
            step_git,
        };
        r.sh(&["init", "-q", "-b", "main"]);
        for (key, value) in [
            ("user.name", "Fake Tester"),
            ("user.email", "fake@example.invalid"),
            ("commit.gpgsign", "false"),
            ("core.autocrlf", "false"),
        ] {
            r.sh(&["config", key, value]);
        }
        Some(r)
    }

    fn command(&self, dir: &Path) -> Command {
        let mut cmd = Command::new(&self.git);
        cmd.current_dir(dir)
            .env("HOME", &self.home)
            .env("USERPROFILE", &self.home)
            .env("XDG_CONFIG_HOME", self.home.join(".config"))
            .env("GIT_CONFIG_GLOBAL", self.home.join(".gitconfig"))
            .env("GIT_CONFIG_NOSYSTEM", "1");
        for name in UNSET {
            cmd.env_remove(name);
        }
        cmd
    }

    fn sh(&self, args: &[&str]) -> String {
        let out = self
            .command(&self.top)
            .args(args)
            .output()
            .expect("git runs");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn write(&self, rel: &str, body: impl AsRef<[u8]>) {
        let path = self.top.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, body).unwrap();
    }

    fn commit_all(&self) {
        self.sh(&["add", "-A"]);
        self.sh(&["commit", "-q", "-m", "synthetic commit"]);
    }
}

#[cfg(unix)]
fn wrap(git: &Path, home: &Path, base: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let script = base.join("fake-bin").join("git");
    fs::create_dir_all(script.parent().unwrap()).unwrap();
    let body = format!(
        "#!/bin/sh\nHOME='{home}'\nXDG_CONFIG_HOME='{home}/.config'\nGIT_CONFIG_GLOBAL='{home}/.gitconfig'\n\
         GIT_CONFIG_NOSYSTEM=1\nexport HOME XDG_CONFIG_HOME GIT_CONFIG_GLOBAL GIT_CONFIG_NOSYSTEM\n\
         unset GIT_ASKPASS SSH_ASKPASS GIT_SSH GIT_SSH_COMMAND\nexec '{git}' \"$@\"\n",
        home = home.display(),
        git = git.display(),
    );
    fs::write(&script, body).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    script
}

#[cfg(windows)]
fn wrap(git: &Path, _home: &Path, _base: &Path) -> PathBuf {
    git.to_path_buf()
}

macro_rules! repo_or_skip {
    () => {
        match Repo::new() {
            Some(r) => r,
            None => {
                eprintln!("skipped: no git program found");
                return;
            }
        }
    };
}

impl Repo {
    fn bytes(&self, args: &[&str]) -> Vec<u8> {
        let out = self
            .command(&self.top)
            .args(args)
            .output()
            .expect("git runs");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        out.stdout
    }

    fn with_input(&self, args: &[&str], input: &[u8]) -> std::process::Output {
        let mut child = self
            .command(&self.top)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("git runs");
        child.stdin.take().unwrap().write_all(input).unwrap();
        child.wait_with_output().unwrap()
    }

    fn blob(&self, body: &str) -> String {
        let out = self.with_input(&["hash-object", "-w", "--stdin"], body.as_bytes());
        assert!(out.status.success());
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn index_text(&self, rel: &str) -> Vec<u8> {
        self.bytes(&["cat-file", "blob", &format!(":{rel}")])
    }

    fn staged_names(&self) -> Vec<String> {
        self.sh(&["diff", "--cached", "--no-color", "--name-only", "-z"])
            .split('\0')
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect()
    }
}

fn failures() -> Value {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/release-1-1/git-failures.json");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

fn numbered(n: u32, changed: &[u32]) -> String {
    (1..=n)
        .map(|i| {
            if changed.contains(&i) {
                format!("CHANGED {i}\n")
            } else {
                format!("line {i}\n")
            }
        })
        .collect()
}

fn diff(r: &Repo, dir: &Path, rel: &str, side: Side) -> FileDiff {
    file_diff_side(dir, &r.step_git, rel, side, DEFAULT_LIMITS)
        .unwrap_or_else(|e| panic!("{side:?} diff of {rel} failed: {e:?}"))
}

fn patch(r: &Repo, rel: &str, side: Side, index: usize, id: &str) -> Vec<u8> {
    match hunk_patch(&r.step_git, &r.top, rel, side, index, id) {
        Ok(bytes) => bytes,
        Err(HunkRefusal::Changed) => panic!("hunk {index} of {rel} refused as changed"),
        Err(HunkRefusal::NotPlain) => panic!("hunk {index} of {rel} refused as not plain"),
        Err(HunkRefusal::NotFound) => panic!("hunk {index} of {rel} not found"),
    }
}

fn applied(r: &Repo, bytes: &[u8], to: ApplyTo) {
    let out = apply(&r.step_git, &r.top, bytes, to, &StepCancel::default()).expect("apply runs");
    assert!(out.success, "{}", out.output);
    assert!(!out.output.contains("Skipped patch"), "{}", out.output);
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

// Two hunks far apart in one file: line 2 and line 18 of 20.
fn two_hunks(r: &Repo) {
    r.write("f.txt", numbered(20, &[]));
    r.commit_all();
    r.write("f.txt", numbered(20, &[2, 18]));
}

#[test]
fn hunk_stage_applies_exactly_that_hunk() {
    let r = repo_or_skip!();
    two_hunks(&r);
    let d = diff(&r, &r.top, "f.txt", Side::Unstaged);
    assert_eq!(d.hunks.len(), 2, "{d:?}");

    let bytes = patch(&r, "f.txt", Side::Unstaged, 1, &d.hunks[1].id);
    assert!(contains(&bytes, b"+CHANGED 18\n"));
    assert!(!contains(&bytes, b"CHANGED 2\n"));
    applied(&r, &bytes, ApplyTo::Index);

    assert_eq!(
        String::from_utf8(r.index_text("f.txt")).unwrap(),
        numbered(20, &[18])
    );
    assert_eq!(
        fs::read_to_string(r.top.join("f.txt")).unwrap(),
        numbered(20, &[2, 18]),
        "the file on disk is untouched"
    );
    let left = diff(&r, &r.top, "f.txt", Side::Unstaged);
    assert_eq!(left.hunks.len(), 1);
    assert_eq!(
        left.hunks[0].id, d.hunks[0].id,
        "the other hunk is as shown"
    );
}

#[test]
fn hunk_unstage_reverses_it() {
    let r = repo_or_skip!();
    two_hunks(&r);
    r.sh(&["add", "f.txt"]);
    let d = diff(&r, &r.top, "f.txt", Side::Staged);
    assert_eq!(d.hunks.len(), 2, "{d:?}");

    let bytes = patch(&r, "f.txt", Side::Staged, 0, &d.hunks[0].id);
    applied(&r, &bytes, ApplyTo::IndexReverse);

    assert_eq!(
        String::from_utf8(r.index_text("f.txt")).unwrap(),
        numbered(20, &[18])
    );
    assert_eq!(
        fs::read_to_string(r.top.join("f.txt")).unwrap(),
        numbered(20, &[2, 18])
    );
}

#[test]
fn hunks_keep_the_no_newline_marker() {
    let r = repo_or_skip!();
    r.write("nonl.txt", "a\nb");
    r.commit_all();
    r.write("nonl.txt", "a\nB");
    let marker: &[u8] = b"\\ No newline at end of file";

    let d = diff(&r, &r.top, "nonl.txt", Side::Unstaged);
    let bytes = patch(&r, "nonl.txt", Side::Unstaged, 0, &d.hunks[0].id);
    assert!(
        contains(&bytes, marker),
        "{}",
        String::from_utf8_lossy(&bytes)
    );

    // Without the marker git refuses the patch (the probe's record).
    let fixture = failures();
    let case = &fixture["cases"]["applyMarkerDropped"];
    let dropped: Vec<u8> = String::from_utf8_lossy(&bytes)
        .lines()
        .filter(|l| !l.starts_with('\\'))
        .flat_map(|l| format!("{l}\n").into_bytes())
        .collect();
    let out = r.with_input(&["apply", "--cached", "--check", "-"], &dropped);
    assert_eq!(out.status.code(), case["exit"].as_i64().map(|c| c as i32));

    applied(&r, &bytes, ApplyTo::Index);
    assert_eq!(r.index_text("nonl.txt"), b"a\nB");

    let staged = diff(&r, &r.top, "nonl.txt", Side::Staged);
    let back = patch(&r, "nonl.txt", Side::Staged, 0, &staged.hunks[0].id);
    assert!(contains(&back, marker));
    applied(&r, &back, ApplyTo::IndexReverse);
    assert_eq!(r.index_text("nonl.txt"), b"a\nb");

    let d = diff(&r, &r.top, "nonl.txt", Side::Unstaged);
    let bytes = patch(&r, "nonl.txt", Side::Unstaged, 0, &d.hunks[0].id);
    applied(&r, &bytes, ApplyTo::WorktreeReverse);
    assert_eq!(fs::read(r.top.join("nonl.txt")).unwrap(), b"a\nb");
}

#[test]
fn a_changed_file_refuses_the_hunk() {
    let r = repo_or_skip!();
    two_hunks(&r);
    let d = diff(&r, &r.top, "f.txt", Side::Unstaged);
    let (first, second) = (d.hunks[0].id.clone(), d.hunks[1].id.clone());
    assert_ne!(first, second);

    assert!(matches!(
        hunk_patch(&r.step_git, &r.top, "f.txt", Side::Unstaged, 0, &second),
        Err(HunkRefusal::Changed)
    ));
    assert!(matches!(
        hunk_patch(&r.step_git, &r.top, "f.txt", Side::Unstaged, 5, &first),
        Err(HunkRefusal::Changed | HunkRefusal::NotFound)
    ));

    r.write("f.txt", numbered(20, &[2, 3, 18]));
    assert!(matches!(
        hunk_patch(&r.step_git, &r.top, "f.txt", Side::Unstaged, 0, &first),
        Err(HunkRefusal::Changed)
    ));
    assert_eq!(r.index_text("f.txt"), numbered(20, &[]).into_bytes());

    let now = diff(&r, &r.top, "f.txt", Side::Unstaged);
    let bytes = patch(&r, "f.txt", Side::Unstaged, 0, &now.hunks[0].id);
    applied(&r, &bytes, ApplyTo::Index);
    assert_eq!(r.staged_names(), ["f.txt"]);
}

fn refused_as_not_plain(r: &Repo, rel: &str, side: Side) {
    let id = file_diff_side(&r.top, &r.step_git, rel, side, DEFAULT_LIMITS)
        .ok()
        .and_then(|d| d.hunks.first().map(|h| h.id.clone()))
        .unwrap_or_else(|| "0000000000000000".to_string());
    let before = r.sh(&["ls-files", "-s"]);
    match hunk_patch(&r.step_git, &r.top, rel, side, 0, &id) {
        Err(HunkRefusal::NotPlain) => {}
        Err(HunkRefusal::Changed) => panic!("{rel} refused as changed, not as not plain"),
        Err(HunkRefusal::NotFound) => panic!("{rel} answered not found, not as not plain"),
        Ok(bytes) => panic!("{rel} gave a patch: {}", String::from_utf8_lossy(&bytes)),
    }
    assert_eq!(r.sh(&["ls-files", "-s"]), before);
}

#[test]
fn hunks_refuse_renames_modes_links_and_submodules() {
    let r = repo_or_skip!();
    r.write("old.txt", numbered(10, &[]));
    r.write("run.sh", "echo one\n");
    r.write("bin.dat", b"\x00\x01fake binary\n");
    let first_target = r.blob("fake-target-a");
    r.commit_all();
    let first = r.sh(&["rev-parse", "HEAD"]).trim().to_string();
    r.sh(&[
        "update-index",
        "--add",
        "--cacheinfo",
        &format!("120000,{first_target},lnk"),
    ]);
    r.sh(&[
        "update-index",
        "--add",
        "--cacheinfo",
        &format!("160000,{first},sub"),
    ]);
    r.sh(&["commit", "-q", "-m", "synthetic link and submodule"]);
    let second = r.sh(&["rev-parse", "HEAD"]).trim().to_string();

    r.sh(&["mv", "old.txt", "new.txt"]);
    r.write("new.txt", numbered(10, &[1]));
    r.sh(&["add", "new.txt"]);
    r.write("run.sh", "echo two\n");
    r.sh(&["add", "run.sh"]);
    r.sh(&["update-index", "--chmod=+x", "run.sh"]);
    let second_target = r.blob("fake-target-b");
    r.sh(&[
        "update-index",
        "--cacheinfo",
        &format!("120000,{second_target},lnk"),
    ]);
    r.sh(&[
        "update-index",
        "--cacheinfo",
        &format!("160000,{second},sub"),
    ]);
    r.write("bin.dat", b"\x00\x02fake binary\n");
    r.write("untracked.txt", "fake untracked\n");

    for rel in ["new.txt", "run.sh", "lnk", "sub"] {
        refused_as_not_plain(&r, rel, Side::Staged);
    }
    for rel in ["bin.dat", "untracked.txt"] {
        refused_as_not_plain(&r, rel, Side::Unstaged);
    }
}

#[test]
fn hunks_ignore_noprefix_and_relative_settings() {
    let r = repo_or_skip!();
    for (key, value) in [
        ("diff.noprefix", "true"),
        ("diff.mnemonicPrefix", "true"),
        ("diff.relative", "true"),
    ] {
        r.sh(&["config", key, value]);
    }
    r.write("sub/f.txt", numbered(5, &[]));
    r.write("sub/latin.txt", b"caf\xe9 one\ncaf\xe9 two\n");
    r.commit_all();
    r.write("sub/f.txt", numbered(5, &[3]));
    r.write("sub/latin.txt", b"caf\xe9 one\ncaf\xe9 TWO\n");
    let session = r.top.join("sub");

    let d = diff(&r, &session, "f.txt", Side::Unstaged);
    let bytes = patch(&r, "sub/f.txt", Side::Unstaged, 0, &d.hunks[0].id);
    assert!(
        contains(&bytes, b"a/sub/f.txt"),
        "{}",
        String::from_utf8_lossy(&bytes)
    );
    assert!(contains(&bytes, b"b/sub/f.txt"));
    assert!(!contains(&bytes, b"\x1b["), "no colour codes");
    applied(&r, &bytes, ApplyTo::Index);
    assert_eq!(r.index_text("sub/f.txt"), numbered(5, &[3]).into_bytes());

    let d = diff(&r, &session, "latin.txt", Side::Unstaged);
    assert!(!d.binary);
    let bytes = patch(&r, "sub/latin.txt", Side::Unstaged, 0, &d.hunks[0].id);
    assert!(contains(&bytes, b"+caf\xe9 TWO\n"));
    applied(&r, &bytes, ApplyTo::Index);
    assert_eq!(r.index_text("sub/latin.txt"), b"caf\xe9 one\ncaf\xe9 TWO\n");
    assert_eq!(r.staged_names(), ["sub/f.txt", "sub/latin.txt"]);
}
