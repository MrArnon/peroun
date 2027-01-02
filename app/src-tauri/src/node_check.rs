//! The Node.js status the page's Node panel shows.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use peroun_paths::node;
use serde::Serialize;
use tauri::Manager;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeStatus {
    pub state: String,
    pub path: Option<String>,
    pub version: Option<String>,
    pub major: Option<u32>,
    pub end_of_life: Option<String>,
    pub searched: Vec<String>,
}

const VERSION_TIMEOUT: Duration = Duration::from_secs(3);
const RECHECK_SHELL_TIMEOUT: Duration = Duration::from_secs(5);
const VERSION_MAX: u64 = 4_096;

/// Grades the `node` at `path` by its `--version` answer, read within `timeout`.
pub fn status_of(path: Option<&Path>, timeout: Duration, today: node::Day) -> NodeStatus {
    let version = path.and_then(|p| version_of(p, timeout));
    let state = node::grade(version, path.is_some(), today);
    let end = version.and_then(|(major, _, _)| node::end_of_life(major));
    NodeStatus {
        state: state.as_str().to_string(),
        path: path.map(|p| p.display().to_string()),
        version: version.map(|(a, b, c)| format!("{a}.{b}.{c}")),
        major: version.map(|(major, _, _)| major),
        end_of_life: end.map(|(y, m, d)| format!("{y:04}-{m:02}-{d:02}")),
        searched: Vec::new(),
    }
}

fn check(app: &tauri::AppHandle, recheck: bool) -> NodeStatus {
    let current = peroun_paths::Env::current();
    let (env, _) = if recheck {
        peroun_paths::shell::with_fresh_login_shell(current, RECHECK_SHELL_TIMEOUT)
    } else {
        peroun_paths::with_login_shell(current, RECHECK_SHELL_TIMEOUT)
    };
    let found = node::discover(&env);
    if recheck
        && let Some(path) = &found
        && let Some(agents) = app.try_state::<crate::agent::AgentState>()
    {
        agents.set_node(path);
    }
    let mut status = status_of(found.as_deref(), VERSION_TIMEOUT, today());
    status.searched = node::searched(&env)
        .iter()
        .map(|d| d.display().to_string())
        .collect();
    status
}

#[tauri::command]
pub async fn node_status(app: tauri::AppHandle, recheck: bool) -> NodeStatus {
    let checked = tauri::async_runtime::spawn_blocking(move || check(&app, recheck)).await;
    checked.unwrap_or_else(|_| status_of(None, VERSION_TIMEOUT, today()))
}

// Today in UTC, from the days since 1970-01-01.
fn today() -> node::Day {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let z = i64::try_from(secs / 86_400).unwrap_or(0) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    let narrow = |n: i64| u32::try_from(n).unwrap_or(1);
    (
        i32::try_from(year).unwrap_or(1970),
        narrow(month),
        narrow(day),
    )
}

// A fresh empty folder of its own, removed on drop, so no `package.json` or version file above
// the current folder can make a version manager's shim fetch or switch.
struct EmptyDir(PathBuf);

impl EmptyDir {
    fn new() -> Option<EmptyDir> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let base = std::env::temp_dir();
        for _ in 0..8 {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = base.join(format!("peroun-node-check-{}-{n}", std::process::id()));
            #[cfg(unix)]
            let builder = {
                let mut builder = std::fs::DirBuilder::new();
                std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
                builder
            };
            #[cfg(not(unix))]
            let builder = std::fs::DirBuilder::new();
            if builder.create(&dir).is_ok() {
                return Some(EmptyDir(dir));
            }
        }
        None
    }
}

impl Drop for EmptyDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn version_of(path: &Path, timeout: Duration) -> Option<node::NodeVersion> {
    let dir = EmptyDir::new()?;
    let mut command = Command::new(path);
    command
        .arg("--version")
        .current_dir(&dir.0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    for var in peroun_paths::SIDECAR_LOADER_VARS {
        command.env_remove(var);
    }
    peroun_paths::shell::use_programs_path(&mut command, Duration::ZERO);
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, CREATE_NO_WINDOW);
    let mut child = command.spawn().ok()?;
    let stdout = child.stdout.take()?;
    let (tx, rx) = mpsc::channel();
    // A shim's own child may keep the pipe open after the shim ends, so the read has its own thread.
    std::thread::spawn(move || {
        let mut out = Vec::new();
        let _ = stdout.take(VERSION_MAX).read_to_end(&mut out);
        let _ = tx.send(out);
    });
    let out = rx.recv_timeout(timeout).ok();
    end(&mut child);
    let text = String::from_utf8(out?).ok()?;
    node::parse_version(text.lines().next()?)
}

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn end(child: &mut std::process::Child) {
    #[cfg(unix)]
    if let Ok(pid) = i32::try_from(child.id()) {
        let _ = nix::sys::signal::killpg(
            nix::unistd::Pid::from_raw(pid),
            nix::sys::signal::Signal::SIGKILL,
        );
    }
    let _ = child.kill();
    let _ = child.wait();
}
