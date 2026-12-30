use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use peroun_git::stage::add;
use peroun_git::step::{STEP_OUTPUT_MAX, STEP_TIME, StepCancel, run_step};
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

fn failures() -> Value {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/release-1-1/git-failures.json");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

#[test]
fn steps_run_by_argument_list() {
    let r = repo_or_skip!();
    r.write("kept.txt", "fake kept\n");
    r.commit_all();
    let name = "a; $(touch pwned) b.txt";
    r.write(name, "fake odd name\n");

    let out = run_step(
        &r.step_git,
        &r.top,
        &["add", "--", name],
        None,
        STEP_TIME,
        false,
        &StepCancel::default(),
    )
    .expect("the step runs");
    assert!(out.success, "{}", out.output);
    assert!(!out.timed_out && !out.cancelled);
    assert_eq!(r.ls_files(), [name, "kept.txt"]);
    assert!(!r.top.join("pwned").exists());
    assert!(!r.base.join("pwned").exists());

    // A name that looks like a pattern is one file, never a glob.
    for rel in ["[ab].txt", "a.txt", "b.txt"] {
        r.write(rel, "fake pattern\n");
    }
    let out = add(
        &r.step_git,
        &r.top,
        &["[ab].txt".to_string()],
        &StepCancel::default(),
    )
    .expect("the step runs");
    assert!(out.success, "{}", out.output);
    assert_eq!(r.ls_files(), ["[ab].txt", name, "kept.txt"]);
}

fn hook_with_pids(lines: &[&str]) -> String {
    let mut script = String::from("#!/bin/sh\necho $$ > hook.pid\n");
    script.push_str("if [ -r /proc/$$/winpid ]; then cat /proc/$$/winpid > hook.winpid; fi\n");
    for line in lines {
        script.push_str(line);
        script.push('\n');
        if line.trim_end().ends_with('&') {
            script.push_str("echo $! > child.pid\n");
            script.push_str(
                "if [ -r /proc/$!/winpid ]; then cat /proc/$!/winpid > child.winpid; fi\n",
            );
        }
    }
    script
}

fn read_pid(path: &Path) -> String {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Ok(text) = fs::read_to_string(path) {
            let pid = text.trim().to_string();
            if !pid.is_empty() {
                return pid;
            }
        }
        assert!(
            Instant::now() < deadline,
            "{} was never written",
            path.display()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(unix)]
fn alive(pid: &str) -> bool {
    Command::new("sh")
        .args(["-c", &format!("kill -0 {pid} 2>/dev/null")])
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(windows)]
fn alive(pid: &str) -> bool {
    let out = Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH"])
        .output()
        .expect("tasklist runs");
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .any(|word| word == pid)
}

fn gone_within(pid: &str, limit: Duration) -> bool {
    let deadline = Instant::now() + limit;
    while Instant::now() < deadline {
        if !alive(pid) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    !alive(pid)
}

#[test]
fn a_step_past_its_time_ends_its_process_group() {
    let r = repo_or_skip!();
    let fixture = failures();
    let case = &fixture["cases"]["timeoutStopped"];
    let lines: Vec<&str> = case["hookScript"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l.as_str().unwrap())
        .collect();
    r.write("f.txt", "one\n");
    r.commit_all();
    let hook = r.top.join(".git").join("hooks").join("pre-commit");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    fs::write(&hook, hook_with_pids(&lines)).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    }
    r.write("f.txt", "one\ntwo\n");
    r.sh(&["add", "f.txt"]);

    let started = Instant::now();
    let out = run_step(
        &r.step_git,
        &r.top,
        &["commit", "-q", "-m", "fake subject"],
        None,
        Duration::from_secs(2),
        false,
        &StepCancel::default(),
    )
    .expect("the step runs");
    let took = started.elapsed();
    assert!(out.timed_out, "{}", out.output);
    assert!(!out.success && !out.cancelled);
    assert!(took < Duration::from_secs(12), "took {took:?}");

    let (hook_pid, child_pid) = if cfg!(windows) {
        (
            read_pid(&r.top.join("hook.winpid")),
            read_pid(&r.top.join("child.winpid")),
        )
    } else {
        (
            read_pid(&r.top.join("hook.pid")),
            read_pid(&r.top.join("child.pid")),
        )
    };
    assert!(
        gone_within(&hook_pid, Duration::from_secs(10)),
        "the hook {hook_pid} still runs"
    );
    assert!(
        gone_within(&child_pid, Duration::from_secs(10)),
        "the hook's child {child_pid} still runs"
    );
    assert_eq!(
        out.lock_left.is_some(),
        case["indexLockLeft"].as_bool().unwrap(),
        "{:?}",
        out.lock_left
    );
}

#[test]
fn a_left_lock_is_named() {
    let r = repo_or_skip!();
    r.write("f.txt", "one\n");
    r.commit_all();
    let lock = r.top.join(".git").join("index.lock");
    let hold = "alias.fake-hold=!touch .git/index.lock && sleep 30";

    let started = Instant::now();
    let out = run_step(
        &r.step_git,
        &r.top,
        &["-c", hold, "fake-hold"],
        None,
        Duration::from_secs(2),
        false,
        &StepCancel::default(),
    )
    .expect("the step runs");
    assert!(out.timed_out, "{}", out.output);
    assert!(started.elapsed() < Duration::from_secs(12));
    let named = out.lock_left.clone().expect("the new lock is named");
    assert!(named.ends_with("index.lock"), "{named}");
    assert!(lock.exists(), "Peroun never removes a lock");

    // A lock that was there before the step is not the step's.
    let out = run_step(
        &r.step_git,
        &r.top,
        &["-c", hold, "fake-hold"],
        None,
        Duration::from_secs(2),
        false,
        &StepCancel::default(),
    )
    .expect("the step runs");
    assert!(out.timed_out, "{}", out.output);
    assert_eq!(out.lock_left, None);
    assert!(lock.exists());
    fs::remove_file(&lock).unwrap();
}

fn body_of(first: u8, len: usize) -> Vec<u8> {
    let mut body = vec![first];
    let mut i = 0usize;
    while body.len() < len {
        body.push(if i % 64 == 63 {
            b'\n'
        } else {
            b'a' + (i % 26) as u8
        });
        i += 1;
    }
    body
}

#[test]
fn output_is_capped() {
    let r = repo_or_skip!();
    let exact = body_of(b'X', STEP_OUTPUT_MAX);
    let over = body_of(b'Y', STEP_OUTPUT_MAX + 1);
    r.write("exact.txt", &exact);
    r.write("over.txt", &over);
    r.commit_all();

    let show = |rel: &str| {
        let spec = format!("HEAD:{rel}");
        run_step(
            &r.step_git,
            &r.top,
            &["cat-file", "-p", &spec],
            None,
            STEP_TIME,
            false,
            &StepCancel::default(),
        )
        .expect("the step runs")
    };

    let out = show("exact.txt");
    assert!(out.success);
    assert_eq!(out.output.len(), STEP_OUTPUT_MAX);
    assert_eq!(out.output.as_bytes(), exact.as_slice());

    let out = show("over.txt");
    assert!(out.success);
    assert_eq!(out.output.len(), STEP_OUTPUT_MAX, "the end is kept");
    assert_eq!(out.output.as_bytes(), &over[1..]);
}
