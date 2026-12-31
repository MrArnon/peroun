use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnsureRepo {
    Existing,
    Created,
    Skipped(String),
}

const GIT_TIMEOUT: Duration = Duration::from_secs(5);
const OUTPUT_LIMIT: u64 = 64 * 1024;

// Variables that would point git at another repository or stop its search early.
pub(crate) const REDIRECTING_VARS: [&str; 8] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_COMMON_DIR",
    "GIT_CEILING_DIRECTORIES",
    "GIT_DISCOVERY_ACROSS_FILESYSTEM",
    "GIT_NAMESPACE",
];

/// The reason given for a folder Peroun never initialises, or one that does not exist.
pub const REFUSED: &str = "this folder is excluded";
/// The reason given when no git can run, including the macOS stub without the developer tools.
pub const NO_GIT: &str = "git was not found";
const NO_RUN: &str = "git could not run";
const TIMED_OUT: &str = "git did not answer in time";
const CHECK_FAILED: &str = "git could not check the folder";
const IN_GIT_DIR: &str = "the folder is inside a git directory";
const UNUSABLE_DOT_GIT: &str = "the folder has a .git entry git cannot use";
const INIT_FAILED: &str = "git init failed";

pub fn ensure_repo(dir: &Path, refused: &[PathBuf]) -> EnsureRepo {
    ensure_repo_with_git(dir, refused, "git")
}

pub fn ensure_repo_with_git(dir: &Path, refused: &[PathBuf], git: &str) -> EnsureRepo {
    ensure_repo_guarded(dir, refused, &[], &[], git)
}

/// `refused` folders and their ancestors are never initialised; `system` folders, their
/// ancestors and everything under them are never initialised either, except folders strictly
/// inside one of `homes`.
pub fn ensure_repo_guarded(
    dir: &Path,
    refused: &[PathBuf],
    system: &[PathBuf],
    homes: &[PathBuf],
    git: &str,
) -> EnsureRepo {
    let skip = |reason: &str| EnsureRepo::Skipped(reason.to_string());
    let Some(real) = init_target(dir, refused, system, homes) else {
        return skip(REFUSED);
    };

    let mut probe = git_command(git, &real);
    probe
        .arg("-C")
        .arg(&real)
        .args(["rev-parse", "--is-inside-work-tree"]);
    match run(probe) {
        Run::Done {
            success: true,
            stdout,
            ..
        } => {
            return if String::from_utf8_lossy(&stdout).trim() == "true" {
                EnsureRepo::Existing
            } else {
                skip(IN_GIT_DIR)
            };
        }
        Run::Done { stderr, .. } if !outside_any_repo(&stderr) => return skip(CHECK_FAILED),
        Run::Done { .. } => {}
        other => return skip(other.reason()),
    }

    let dot_git = real.join(".git");
    if dot_git.symlink_metadata().is_ok() {
        return skip(UNUSABLE_DOT_GIT);
    }
    let mut init = git_command(git, &real);
    init.args(["init", "--quiet", "--"]).arg(&real);
    match run(init) {
        Run::Done { success: true, .. } => EnsureRepo::Created,
        Run::Done { .. } => skip(INIT_FAILED),
        Run::TimedOut => {
            remove_entry(&dot_git);
            skip(TIMED_OUT)
        }
        other => skip(other.reason()),
    }
}

/// The macOS stub that offers to install the developer tools instead of running git.
#[cfg(target_os = "macos")]
const GIT_STUB: &str = "/usr/bin/git";

/// The git to run: `git` from PATH, or on macOS without the developer tools a git elsewhere on
/// `path`, so that a check never opens the system's install dialog. None when there is none.
pub fn git_program(path: &[PathBuf]) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        pick_git(developer_tools_installed(), path, Path::new(GIT_STUB))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        Some(PathBuf::from("git"))
    }
}

/// `git` by name when the developer tools are in place, else the first executable `git` on
/// `path` that is not `stub`, followed through symlinks.
pub fn pick_git(developer_tools: bool, path: &[PathBuf], stub: &Path) -> Option<PathBuf> {
    if developer_tools {
        return Some(PathBuf::from("git"));
    }
    let stub = stub.canonicalize().unwrap_or_else(|_| stub.to_path_buf());
    path.iter().map(|dir| dir.join("git")).find(|candidate| {
        candidate.canonicalize().is_ok_and(|real| real != stub)
            && candidate
                .metadata()
                .is_ok_and(|m| m.is_file() && executable(&m))
    })
}

#[cfg(unix)]
fn executable(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn executable(_meta: &std::fs::Metadata) -> bool {
    true
}

// `xcode-select -p` only reads the selected folder; unlike the stub it never opens a dialog.
#[cfg(target_os = "macos")]
fn developer_tools_installed() -> bool {
    let mut cmd = Command::new("/usr/bin/xcode-select");
    cmd.arg("-p")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    match run(cmd) {
        Run::Done {
            success: true,
            stdout,
            ..
        } => Path::new(String::from_utf8_lossy(&stdout).trim()).is_dir(),
        _ => false,
    }
}

/// The canonical folder, or None when it is missing or must be left as it is.
pub fn init_target(
    dir: &Path,
    refused: &[PathBuf],
    system: &[PathBuf],
    homes: &[PathBuf],
) -> Option<PathBuf> {
    let real = dir.canonicalize().ok().filter(|p| p.is_dir())?;
    let canon = |r: &PathBuf| r.canonicalize().unwrap_or_else(|_| r.clone());
    let in_home = homes
        .iter()
        .map(canon)
        .any(|h| real != h && real.starts_with(&h));
    let blocked = real.parent().is_none()
        || refused.iter().map(canon).any(|r| r.starts_with(&real))
        || system
            .iter()
            .map(canon)
            .any(|s| s.starts_with(&real) || (!in_home && real.starts_with(&s)));
    (!blocked).then(|| plain(real))
}

// Removes what a killed init left behind; a symlink is removed itself, never followed.
fn remove_entry(path: &Path) {
    match path.symlink_metadata() {
        Ok(meta) if meta.is_dir() => {
            let _ = std::fs::remove_dir_all(path);
        }
        Ok(_) => {
            let _ = std::fs::remove_file(path);
        }
        Err(_) => {}
    }
}

// The message git prints when discovery found no repository, not one it could not read.
fn outside_any_repo(stderr: &[u8]) -> bool {
    String::from_utf8_lossy(stderr)
        .lines()
        .any(|l| l.starts_with("fatal: not a git repository (or any"))
}

fn git_command(git: &str, dir: &Path) -> Command {
    let mut cmd = Command::new(git);
    cmd.current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("LC_ALL", "C")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env_remove("LANGUAGE");
    for var in REDIRECTING_VARS {
        cmd.env_remove(var);
    }
    peroun_paths::shell::use_programs_path(&mut cmd, Duration::ZERO);
    cmd
}

enum Run {
    Done {
        success: bool,
        stdout: Vec<u8>,
        stderr: Vec<u8>,
    },
    Missing,
    Failed,
    TimedOut,
}

impl Run {
    fn reason(&self) -> &'static str {
        match self {
            Run::Done { .. } | Run::Failed => NO_RUN,
            Run::Missing => NO_GIT,
            Run::TimedOut => TIMED_OUT,
        }
    }
}

fn drain(source: Option<impl Read + Send + 'static>) -> mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    if let Some(mut source) = source {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = source.by_ref().take(OUTPUT_LIMIT).read_to_end(&mut buf);
            let _ = std::io::copy(&mut source, &mut std::io::sink());
            let _ = tx.send(buf);
        });
    }
    rx
}

fn run(mut cmd: Command) -> Run {
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Run::Missing,
        Err(_) => return Run::Failed,
    };
    let stdout = drain(child.stdout.take());
    let stderr = drain(child.stderr.take());
    let deadline = Instant::now() + GIT_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            waited => {
                let _ = child.kill();
                let _ = child.wait();
                return if waited.is_err() {
                    Run::Failed
                } else {
                    Run::TimedOut
                };
            }
        }
    };
    let collect = |rx: mpsc::Receiver<Vec<u8>>| {
        let left = deadline.saturating_duration_since(Instant::now());
        rx.recv_timeout(left.max(Duration::from_millis(200)))
            .unwrap_or_default()
    };
    Run::Done {
        success: status.success(),
        stdout: collect(stdout),
        stderr: collect(stderr),
    }
}

#[cfg(windows)]
pub(crate) fn plain(path: PathBuf) -> PathBuf {
    let Some(text) = path.to_str() else {
        return path;
    };
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    match text.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => path,
    }
}

#[cfg(not(windows))]
pub(crate) fn plain(path: PathBuf) -> PathBuf {
    path
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    #[cfg(windows)]
    #[test]
    fn verbatim_prefixes_are_dropped() {
        assert_eq!(
            plain(PathBuf::from(r"\\?\C:\repo")),
            PathBuf::from(r"C:\repo")
        );
        assert_eq!(
            plain(PathBuf::from(r"\\?\UNC\host\share\repo")),
            PathBuf::from(r"\\host\share\repo")
        );
    }

    #[test]
    fn redirecting_variables_are_cleared() {
        let cmd = git_command("git", Path::new("."));
        let envs: Vec<(&OsStr, Option<&OsStr>)> = cmd.get_envs().collect();
        for var in REDIRECTING_VARS {
            assert!(
                envs.contains(&(OsStr::new(var), None)),
                "{var} is not cleared"
            );
        }
        assert!(envs.contains(&(OsStr::new("LC_ALL"), Some(OsStr::new("C")))));
    }

    #[test]
    fn only_a_clean_discovery_failure_counts_as_outside() {
        assert!(outside_any_repo(
            b"fatal: not a git repository (or any of the parent directories): .git\n"
        ));
        assert!(outside_any_repo(
            b"fatal: not a git repository (or any parent up to mount point /x)\r\n"
        ));
        for other in [
            &b"fatal: detected dubious ownership in repository at '/x'\n"[..],
            b"fatal: not a git repository: /x/.git/worktrees/y\n",
            b"fatal: invalid gitfile format: /x/.git\n",
            b"error: permission denied\n",
            b"",
        ] {
            assert!(!outside_any_repo(other));
        }
    }
}
