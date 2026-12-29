use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use peroun_git::stage::{add, rm_cached};
use peroun_git::step::StepCancel;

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
    base: PathBuf,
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
            base,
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

    fn ls_files(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .sh(&["ls-files", "-z"])
            .split('\0')
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        names.sort();
        names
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

fn porcelain(r: &Repo) -> Vec<String> {
    let mut rows: Vec<String> = r
        .sh(&["status", "--porcelain=v1", "-z", "--untracked-files=all"])
        .split('\0')
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    rows.sort();
    rows
}

#[test]
fn stage_adds_untracked_and_deleted() {
    let r = repo_or_skip!();
    r.write("gone.txt", "fake gone\n");
    r.write("kept.txt", "fake kept\n");
    r.commit_all();
    fs::remove_file(r.top.join("gone.txt")).unwrap();
    r.write("src/new.ts", "fake new\n");
    r.write("other.txt", "fake left alone\n");

    let out = add(
        &r.step_git,
        &r.top,
        &["gone.txt".to_string(), "src/new.ts".to_string()],
        &StepCancel::default(),
    )
    .expect("the step runs");
    assert!(out.success, "{}", out.output);
    assert!(!out.timed_out && !out.cancelled && out.lock_left.is_none());
    assert_eq!(
        porcelain(&r),
        ["?? other.txt", "A  src/new.ts", "D  gone.txt"]
    );
    assert_eq!(r.ls_files(), ["kept.txt", "src/new.ts"]);
    assert!(!r.base.join("src").exists());
}

#[test]
fn unstage_before_the_first_commit_uses_rm_cached() {
    let r = repo_or_skip!();
    r.write("f.txt", "fake first\n");
    r.write("g.txt", "fake second\n");
    r.sh(&["add", "f.txt", "g.txt"]);

    let out = rm_cached(
        &r.step_git,
        &r.top,
        &["f.txt".to_string()],
        &StepCancel::default(),
    )
    .expect("the step runs");
    assert!(out.success, "{}", out.output);
    assert_eq!(porcelain(&r), ["?? f.txt", "A  g.txt"]);
    assert_eq!(
        fs::read_to_string(r.top.join("f.txt")).unwrap(),
        "fake first\n",
        "the file stays on disk"
    );
}
