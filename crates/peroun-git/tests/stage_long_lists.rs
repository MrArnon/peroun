use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use peroun_git::stage::{MAX_STEP_PATHS, add, restore_staged, restore_worktree, rm_cached};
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
    top: PathBuf,
    home: PathBuf,
    git: PathBuf,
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

    fn sh(&self, args: &[&str]) -> String {
        let mut cmd = Command::new(&self.git);
        cmd.current_dir(&self.top)
            .env("HOME", &self.home)
            .env("USERPROFILE", &self.home)
            .env("XDG_CONFIG_HOME", self.home.join(".config"))
            .env("GIT_CONFIG_GLOBAL", self.home.join(".gitconfig"))
            .env("GIT_CONFIG_NOSYSTEM", "1");
        for name in UNSET {
            cmd.env_remove(name);
        }
        let out = cmd.args(args).output().expect("git runs");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn write(&self, rel: &str, body: &str) {
        let path = self.top.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, body).unwrap();
    }

    fn names(&self, args: &[&str]) -> Vec<String> {
        let mut names: Vec<String> = self
            .sh(args)
            .split('\0')
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        names.sort();
        names
    }

    fn staged(&self) -> Vec<String> {
        self.names(&["diff", "--cached", "--name-only", "-z"])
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

// Together far past the 32,767 characters a Windows command line holds.
fn long_names() -> Vec<String> {
    let names: Vec<String> = (0..MAX_STEP_PATHS)
        .map(|i| {
            let head = format!("long-path-list/{:02}/{i:04}-", i % 20);
            let pad = 60 - head.len() - ".txt".len();
            format!("{head}{}.txt", "x".repeat(pad))
        })
        .collect();
    assert!(names.iter().all(|n| n.len() == 60));
    assert!(names.iter().map(|n| n.len() + 3).sum::<usize>() > 3 * 32_767);
    names
}

fn sorted(names: &[String]) -> Vec<String> {
    let mut names = names.to_vec();
    names.sort();
    names
}

#[test]
fn stage_unstage_and_discard_take_the_most_paths_at_full_length() {
    let r = repo_or_skip!();
    let names = long_names();
    for name in &names {
        r.write(name, "fake committed\n");
    }
    r.sh(&["add", "-A"]);
    r.sh(&["commit", "-q", "-m", "synthetic commit"]);
    for name in &names {
        r.write(name, "fake changed\n");
    }
    let cancel = StepCancel::default();

    let out = add(&r.step_git, &r.top, &names, &cancel).expect("the stage runs");
    assert!(out.success, "{}", out.output);
    assert_eq!(r.staged(), sorted(&names));

    let out = restore_staged(&r.step_git, &r.top, &names, &cancel).expect("the unstage runs");
    assert!(out.success, "{}", out.output);
    assert!(r.staged().is_empty());

    for name in &names {
        fs::remove_file(r.top.join(name)).unwrap();
    }
    let out = restore_worktree(&r.step_git, &r.top, &names, &cancel).expect("the discard runs");
    assert!(out.success, "{}", out.output);
    for name in &names {
        let body = fs::read_to_string(r.top.join(name)).expect("restored");
        assert_eq!(body, "fake committed\n", "{name}");
    }
    assert!(r.names(&["status", "--porcelain", "-z"]).is_empty());
}

#[test]
fn unstage_before_the_first_commit_takes_the_most_paths() {
    let r = repo_or_skip!();
    let names = long_names();
    for name in &names {
        r.write(name, "fake new\n");
    }
    r.write("kept.txt", "fake kept\n");
    r.sh(&["add", "-A"]);

    let out = rm_cached(&r.step_git, &r.top, &names, &StepCancel::default()).expect("runs");
    assert!(out.success, "{}", out.output);
    assert_eq!(r.names(&["ls-files", "-z"]), ["kept.txt"]);
    assert!(r.top.join(&names[0]).is_file(), "the files stay on disk");
}

#[test]
fn paths_from_standard_input_stay_literal() {
    let r = repo_or_skip!();
    r.write("f[1].txt", "fake bracket\n");
    r.write("f1.txt", "fake plain\n");
    let names = vec!["f[1].txt".to_string()];

    let out = add(&r.step_git, &r.top, &names, &StepCancel::default()).expect("runs");
    assert!(out.success, "{}", out.output);
    assert_eq!(r.staged(), ["f[1].txt"]);
}

#[test]
fn an_empty_or_split_list_stages_nothing() {
    let r = repo_or_skip!();
    r.write("a.txt", "fake a\n");
    r.write("b.txt", "fake b\n");
    let cancel = StepCancel::default();

    assert!(add(&r.step_git, &r.top, &[], &cancel).is_err());
    let split = vec!["a.txt\0b.txt".to_string()];
    assert!(add(&r.step_git, &r.top, &split, &cancel).is_err());
    assert!(restore_worktree(&r.step_git, &r.top, &[], &cancel).is_err());
    assert!(r.staged().is_empty());
}
