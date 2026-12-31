//! Pseudo-terminals for running agents and shells.

use std::ffi::{OsStr, OsString};
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::thread;
use std::time::Duration;

use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};

const READ_CHUNK: usize = 8192;
// ConPTY only reports end-of-output once the pseudo-console closes, so a late reader is not awaited forever.
const DRAIN_WAIT: Duration = Duration::from_secs(2);
const KILL_GRACE: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PtySpec {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub env: Vec<(String, String)>,
    pub cols: u16,
    pub rows: u16,
}

pub struct Pty {
    master: Mutex<Option<Box<dyn MasterPty + Send>>>,
    writer: Mutex<Box<dyn Write + Send>>,
    killer: Mutex<Box<dyn ChildKiller + Send + Sync>>,
    pid: Option<u32>,
    exited: Arc<AtomicBool>,
    #[cfg(windows)]
    job: Option<peroun_winproc::Job>,
}

fn lock<T: ?Sized>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn to_io(e: impl std::fmt::Display) -> io::Error {
    io::Error::other(e.to_string())
}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize {
        rows,
        cols,
        pixel_width: 0,
        pixel_height: 0,
    }
}

#[cfg(unix)]
fn signal_group(pid: u32, signal: nix::sys::signal::Signal) {
    if let Ok(raw) = i32::try_from(pid) {
        let _ = nix::sys::signal::killpg(nix::unistd::Pid::from_raw(raw), signal);
    }
}

#[cfg(unix)]
fn terminate_tree(pid: u32) {
    signal_group(pid, nix::sys::signal::Signal::SIGHUP);
}

#[cfg(windows)]
fn terminate_tree(pid: u32) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let _ = std::process::Command::new(taskkill_path(std::env::var_os("SystemRoot")))
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
}

#[cfg(windows)]
fn hold_in_job(pid: u32) -> Option<peroun_winproc::Job> {
    let job = peroun_winproc::Job::kill_on_close().and_then(|job| job.assign(pid).map(|()| job));
    match job {
        Ok(job) => Some(job),
        Err(e) => {
            eprintln!("[pty] warning: could not hold the terminal's processes in a job: {e}");
            None
        }
    }
}

#[cfg(unix)]
fn force_tree(pid: u32) {
    signal_group(pid, nix::sys::signal::Signal::SIGKILL);
}

#[cfg(windows)]
fn force_tree(_pid: u32) {}

// `PEROUN_SESSION` marks agents Peroun's sidecar starts; a terminal never inherits it.
fn is_session_var(name: &OsStr) -> bool {
    peroun_paths::is_nested_session_var(name) || name.eq_ignore_ascii_case("PEROUN_SESSION")
}

fn strip_session_vars(cmd: &mut CommandBuilder, names: impl IntoIterator<Item = OsString>) {
    for name in names {
        if is_session_var(&name) {
            cmd.env_remove(name);
        }
    }
}

fn wait_flag(flag: &AtomicBool, limit: Duration) -> bool {
    let end = std::time::Instant::now() + limit;
    while !flag.load(Ordering::SeqCst) {
        if std::time::Instant::now() >= end {
            return false;
        }
        thread::sleep(Duration::from_millis(10));
    }
    true
}

// A login shell (its first argument `-l` or `--login`) reads the PATH itself; other programs get
// the one read at launch, unless the spec names its own.
fn login_path_for(spec: &PtySpec) -> Option<OsString> {
    let login_shell = spec
        .args
        .first()
        .is_some_and(|a| a == "-l" || a == "--login");
    let named = spec.env.iter().any(|(k, _)| k.eq_ignore_ascii_case("PATH"));
    if login_shell || named {
        return None;
    }
    peroun_paths::shell::programs_path_now(Duration::ZERO)
}

impl Pty {
    pub fn spawn(
        spec: PtySpec,
        on_output: impl Fn(Vec<u8>) + Send + 'static,
        on_exit: impl FnOnce(Option<i32>) + Send + 'static,
    ) -> io::Result<Pty> {
        let pair = native_pty_system()
            .openpty(size(spec.cols, spec.rows))
            .map_err(to_io)?;
        let mut cmd = CommandBuilder::new(&spec.program);
        cmd.args(&spec.args);
        cmd.cwd(&spec.cwd);
        strip_session_vars(&mut cmd, std::env::vars_os().map(|(k, _)| k));
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        for (k, v) in &spec.env {
            cmd.env(k, v);
        }
        if let Some(path) = login_path_for(&spec) {
            cmd.env("PATH", path);
        }
        let mut child = pair.slave.spawn_command(cmd).map_err(to_io)?;
        drop(pair.slave);
        let pid = child.process_id();
        #[cfg(windows)]
        let job = pid.and_then(hold_in_job);
        let exited = Arc::new(AtomicBool::new(false));
        let streams = pair
            .master
            .try_clone_reader()
            .map_err(to_io)
            .and_then(|r| pair.master.take_writer().map_err(to_io).map(|w| (r, w)));
        let (mut reader, writer) = match streams {
            Ok(s) => s,
            Err(e) => {
                let _ = child.kill();
                return Err(e);
            }
        };
        let killer = child.clone_killer();

        let (drained_tx, drained_rx) = mpsc::channel::<()>();
        let reading = thread::Builder::new()
            .name("peroun-pty-read".into())
            .spawn(move || {
                let mut buf = [0u8; READ_CHUNK];
                while let Ok(n) = reader.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    on_output(buf[..n].to_vec());
                }
                let _ = drained_tx.send(());
            });
        let waiter_exited = Arc::clone(&exited);
        let waiting = reading.and_then(|_| {
            thread::Builder::new()
                .name("peroun-pty-wait".into())
                .spawn(move || {
                    let code = child
                        .wait()
                        .ok()
                        .and_then(|s| i32::try_from(s.exit_code()).ok());
                    waiter_exited.store(true, Ordering::SeqCst);
                    let _ = drained_rx.recv_timeout(DRAIN_WAIT);
                    on_exit(code);
                })
        });
        if let Err(e) = waiting {
            let _ = killer.clone_killer().kill();
            return Err(e);
        }
        Ok(Pty {
            master: Mutex::new(Some(pair.master)),
            writer: Mutex::new(writer),
            killer: Mutex::new(killer),
            pid,
            exited,
            #[cfg(windows)]
            job,
        })
    }

    pub fn write(&self, data: &[u8]) -> io::Result<()> {
        let mut w = lock(&self.writer);
        w.write_all(data)?;
        w.flush()
    }

    pub fn resize(&self, cols: u16, rows: u16) -> io::Result<()> {
        match lock(&self.master).as_ref() {
            Some(m) => m.resize(size(cols, rows)).map_err(to_io),
            None => Err(io::Error::from(io::ErrorKind::BrokenPipe)),
        }
    }

    pub fn kill(&self) -> io::Result<()> {
        if self.exited.load(Ordering::SeqCst) {
            return Ok(());
        }
        if let Some(pid) = self.pid {
            if !self.terminate_job() {
                terminate_tree(pid);
            }
            let exited = Arc::clone(&self.exited);
            let _ = thread::Builder::new()
                .name("peroun-pty-reap".into())
                .spawn(move || {
                    if !wait_flag(&exited, KILL_GRACE) {
                        force_tree(pid);
                    }
                });
        }
        let result = lock(&self.killer).kill();
        #[cfg(windows)]
        let result = windows_kill::normalise(result, &self.exited);
        result
    }

    #[cfg(windows)]
    fn terminate_job(&self) -> bool {
        self.job.as_ref().is_some_and(|job| job.terminate().is_ok())
    }

    #[cfg(unix)]
    fn terminate_job(&self) -> bool {
        false
    }
}

#[cfg(windows)]
mod windows_kill {
    use super::{KILL_GRACE, wait_flag};
    use std::io;
    use std::sync::atomic::AtomicBool;

    /// portable-pty 0.9's Windows killer returns an error when TerminateProcess succeeds and `Ok`
    /// when it fails. A failure still counts as stopped once the process has exited, for example
    /// because taskkill ended it first.
    pub(super) fn normalise(inverted: io::Result<()>, exited: &AtomicBool) -> io::Result<()> {
        match inverted {
            Err(_) => Ok(()),
            Ok(()) if wait_flag(exited, KILL_GRACE) => Ok(()),
            Ok(()) => Err(io::Error::other("the process did not stop")),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn terminated_is_ok() {
            let running = AtomicBool::new(false);
            assert!(normalise(Err(io::Error::other("os error 0")), &running).is_ok());
        }

        #[test]
        fn failed_terminate_of_an_exited_process_is_ok() {
            assert!(normalise(Ok(()), &AtomicBool::new(true)).is_ok());
        }

        #[test]
        fn failed_terminate_of_a_running_process_is_an_error() {
            assert!(normalise(Ok(()), &AtomicBool::new(false)).is_err());
        }
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        let _ = self.kill();
        if let Some(pid) = self.pid
            && !wait_flag(&self.exited, KILL_GRACE)
        {
            force_tree(pid);
        }
        lock(&self.master).take();
    }
}

#[cfg(test)]
mod env_tests {
    use super::*;

    #[test]
    fn recognises_session_variables() {
        for name in [
            "CLAUDECODE",
            "CLAUDE_CODE_ENTRYPOINT",
            "claude_code_sse_port",
        ] {
            assert!(is_session_var(OsStr::new(name)), "{name}");
        }
        for name in [
            "CLAUDE_CONFIG_DIR",
            "CLAUDE_CODE",
            "CLAUDECODEX",
            "PATH",
            "CLAUDE",
            "CLAUDE_CODE_USE_VERTEX",
        ] {
            assert!(!is_session_var(OsStr::new(name)), "{name}");
        }
    }

    #[test]
    fn strips_session_variables_and_keeps_the_rest() {
        let mut cmd = CommandBuilder::new("agent");
        for name in [
            "CLAUDECODE",
            "CLAUDE_CODE_ENTRYPOINT",
            "CLAUDE_CONFIG_DIR",
            "KEEP",
        ] {
            cmd.env(name, "1");
        }
        let names = [
            "CLAUDECODE",
            "CLAUDE_CODE_ENTRYPOINT",
            "CLAUDE_CONFIG_DIR",
            "KEEP",
        ];
        strip_session_vars(&mut cmd, names.map(OsString::from));
        assert_eq!(cmd.get_env("CLAUDECODE"), None);
        assert_eq!(cmd.get_env("CLAUDE_CODE_ENTRYPOINT"), None);
        assert_eq!(cmd.get_env("CLAUDE_CONFIG_DIR"), Some(OsStr::new("1")));
        assert_eq!(cmd.get_env("KEEP"), Some(OsStr::new("1")));
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn spawn_script(script: &str) -> (Pty, mpsc::Receiver<Option<i32>>) {
        let (tx, rx) = mpsc::channel();
        let spec = PtySpec {
            program: PathBuf::from("/bin/sh"),
            args: vec!["-c".into(), script.into()],
            cwd: std::env::temp_dir(),
            env: vec![],
            cols: 80,
            rows: 24,
        };
        let pty = Pty::spawn(
            spec,
            |_| {},
            move |c| {
                let _ = tx.send(c);
            },
        )
        .unwrap();
        (pty, rx)
    }

    #[test]
    fn kill_after_exit_is_a_noop() {
        let (pty, rx) = spawn_script("exit 0");
        assert!(rx.recv_timeout(Duration::from_secs(8)).is_ok());
        pty.kill().unwrap();
        pty.kill().unwrap();
    }

    #[test]
    fn kill_ends_child_that_ignores_hangup() {
        let (pty, rx) = spawn_script("trap '' HUP; while :; do sleep 1; done");
        thread::sleep(Duration::from_millis(300));
        pty.kill().unwrap();
        assert!(rx.recv_timeout(Duration::from_secs(8)).is_ok());
    }

    #[test]
    fn kill_reaches_grandchildren() {
        let (pty, rx) = spawn_script("trap '' HUP; sleep 300 & wait");
        thread::sleep(Duration::from_millis(300));
        pty.kill().unwrap();
        let started = std::time::Instant::now();
        assert!(rx.recv_timeout(Duration::from_secs(8)).is_ok());
        assert!(started.elapsed() < Duration::from_secs(6));
    }
}

/// A full path, so a taskkill.exe in the working folder or on PATH is never run.
#[cfg(any(windows, test))]
fn taskkill_path(system_root: Option<OsString>) -> PathBuf {
    system_root
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("System32")
        .join("taskkill.exe")
}

#[cfg(test)]
mod taskkill_tests {
    use super::*;

    #[test]
    fn taskkill_path_needs_an_absolute_system_root() {
        let fallback = PathBuf::from(r"C:\Windows")
            .join("System32")
            .join("taskkill.exe");
        for relative in [None, Some(""), Some("Windows"), Some("C:")] {
            assert_eq!(
                taskkill_path(relative.map(Into::into)),
                fallback,
                "{relative:?}"
            );
        }
        let absolute = if cfg!(windows) { r"D:\Win" } else { "/win" };
        assert_eq!(
            taskkill_path(Some(absolute.into())),
            PathBuf::from(absolute)
                .join("System32")
                .join("taskkill.exe")
        );
    }
}
