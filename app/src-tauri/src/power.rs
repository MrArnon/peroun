//! Keeps the computer awake while sessions work.

use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::activity::ActivityReport;

pub const POWER_EVENT: &str = "power://state";

const SETTLE: Duration = Duration::from_millis(2_000);
#[cfg(target_os = "linux")]
const REASON: &str = "AI sessions are working";

pub trait PowerBackend: Send + Sync {
    fn hold(&self, display: bool) -> Result<(), String>;
    fn release(&self);
    fn note(&self) -> Option<String>;
    /// False once a hold that was taken has ended by itself.
    fn holding(&self) -> bool {
        true
    }
    /// False while a hold just taken may still end at once; it shows as held only after.
    fn confirmed(&self) -> bool {
        true
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PowerView {
    pub held: bool,
    pub working: u32,
    pub note: Option<String>,
}

type Now = Box<dyn Fn() -> Instant + Send + Sync>;
type Emit = Box<dyn Fn(&PowerView) + Send + Sync>;

struct Counts {
    chat: u32,
    reported: u32,
    keep_awake: bool,
    display_sleep: bool,
    /// The display flag of the hold taken, while one is.
    held: Option<bool>,
    idle_since: Option<Instant>,
    failed: Option<String>,
    /// No new hold until the work ends or a switch changes: the last one failed or ended.
    blocked: bool,
    stopped: bool,
    shown: PowerView,
}

pub type ChatSource = Box<dyn Fn() -> u32 + Send + Sync>;

pub struct PowerState {
    backend: Box<dyn PowerBackend>,
    now: Now,
    emit: Emit,
    counts: Mutex<Counts>,
    chat_source: Mutex<Option<ChatSource>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl PowerState {
    pub fn new(backend: Box<dyn PowerBackend>, now: Now, emit: Emit) -> PowerState {
        let shown = PowerView {
            note: backend.note(),
            ..PowerView::default()
        };
        PowerState {
            backend,
            now,
            emit,
            counts: Mutex::new(Counts {
                chat: 0,
                reported: 0,
                keep_awake: true,
                display_sleep: true,
                held: None,
                idle_since: None,
                failed: None,
                blocked: false,
                stopped: false,
                shown,
            }),
            chat_source: Mutex::new(None),
        }
    }

    /// Where the running chat count is read from.
    pub fn chat_source(&self, source: ChatSource) {
        *lock(&self.chat_source) = Some(source);
    }

    /// With a source set, the count is read from it and `n` is ignored.
    pub fn chat_running(&self, n: u32) {
        let n = self.sourced_chat().unwrap_or(n);
        self.change(|c| c.chat = n);
    }

    fn sourced_chat(&self) -> Option<u32> {
        lock(&self.chat_source).as_ref().map(|source| source())
    }

    pub fn activity(&self, report: &ActivityReport) {
        let reported = report
            .sessions
            .iter()
            .filter(|s| (s.kind == "terminal" && s.state == "working") || s.state == "continue")
            .count();
        self.change(|c| {
            c.reported = u32::try_from(reported).unwrap_or(u32::MAX);
            if (c.keep_awake, c.display_sleep) != (report.keep_awake, report.display_sleep) {
                c.blocked = false;
            }
            c.keep_awake = report.keep_awake;
            c.display_sleep = report.display_sleep;
        });
    }

    pub fn tick(&self) {
        let sourced = self.sourced_chat();
        self.change(|c| {
            if let Some(n) = sourced {
                c.chat = n;
            }
        });
    }

    pub fn view(&self) -> PowerView {
        self.view_of(&lock(&self.counts))
    }

    pub fn release_all(&self) {
        self.change(|c| {
            if c.held.take().is_some() {
                self.backend.release();
            }
            c.stopped = true;
        });
    }

    fn change(&self, apply: impl FnOnce(&mut Counts)) {
        let mut c = lock(&self.counts);
        apply(&mut c);
        if !c.stopped {
            self.settle(&mut c);
        }
        let view = self.view_of(&c);
        if view != c.shown {
            c.shown = view.clone();
            (self.emit)(&view);
        }
    }

    fn settle(&self, c: &mut Counts) {
        let work = c.chat.saturating_add(c.reported);
        let display = !c.display_sleep;
        if c.held.is_some() && !self.backend.holding() {
            c.held = None;
            c.blocked = true;
        }
        if work == 0 {
            c.blocked = false;
        }
        match c.held {
            Some(_) if !c.keep_awake => self.release(c),
            Some(flag) if flag != display => {
                self.release(c);
                self.take(c, display);
            }
            Some(_) if work > 0 => c.idle_since = None,
            Some(_) => {
                let now = (self.now)();
                let since = *c.idle_since.get_or_insert(now);
                if now.saturating_duration_since(since) >= SETTLE {
                    self.release(c);
                }
            }
            None if c.keep_awake && work > 0 && !c.blocked => self.take(c, display),
            None => {}
        }
    }

    fn take(&self, c: &mut Counts, display: bool) {
        match self.backend.hold(display) {
            Ok(()) => {
                c.held = Some(display);
                c.failed = None;
            }
            Err(text) => {
                c.failed = Some(text);
                c.blocked = true;
            }
        }
    }

    fn release(&self, c: &mut Counts) {
        c.held = None;
        c.idle_since = None;
        self.backend.release();
    }

    fn view_of(&self, c: &Counts) -> PowerView {
        let held = c.held.is_some() && self.backend.confirmed();
        PowerView {
            held,
            working: c.chat.saturating_add(c.reported),
            note: if held {
                None
            } else {
                c.failed.clone().or_else(|| self.backend.note())
            },
        }
    }
}

#[cfg_attr(
    any(target_os = "linux", target_os = "macos", windows),
    allow(dead_code)
)]
const NO_HOLD: &str = "Keeping awake is not available on this system yet.";

// The stand-in on systems with no backend: it never claims a hold.
#[cfg_attr(
    any(target_os = "linux", target_os = "macos", windows),
    allow(dead_code)
)]
struct NoHold;

impl PowerBackend for NoHold {
    fn hold(&self, _display: bool) -> Result<(), String> {
        Err(NO_HOLD.to_string())
    }

    fn release(&self) {}

    fn note(&self) -> Option<String> {
        Some(NO_HOLD.to_string())
    }
}

// The system's keep-awake state, set by a thread that lives while the hold does.
#[cfg(windows)]
#[derive(Default)]
struct ThreadBackend {
    held: Mutex<Option<peroun_winproc::power::KeepAwake>>,
}

#[cfg(windows)]
impl PowerBackend for ThreadBackend {
    fn hold(&self, display: bool) -> Result<(), String> {
        let mut held = lock(&self.held);
        drop(held.take());
        let hold = peroun_winproc::power::KeepAwake::hold(display)
            .map_err(|e| format!("The system refused to keep awake: {e}"))?;
        *held = Some(hold);
        Ok(())
    }

    fn release(&self) {
        lock(&self.held).take();
    }

    fn note(&self) -> Option<String> {
        None
    }
}

// A hold kept by a child process reading a pipe Peroun holds: closing the pipe, or Peroun's end,
// ends the child and the hold.
#[cfg(unix)]
mod child {
    use std::io::{BufRead, BufReader};
    use std::process::{Child, ChildStdin, Command, Stdio};
    use std::sync::mpsc::{self, Receiver, TryRecvError};
    use std::time::{Duration, Instant};

    const REAP_WAIT: Duration = Duration::from_secs(5);
    const FIRST_LINE_WAIT: Duration = Duration::from_millis(500);
    // A child that refuses (no logind or bus) exits within the settle; one that lives past it holds.
    const CONFIRM: Duration = super::SETTLE;
    const ENDED: &str = "The system ended the keep-awake hold.";

    pub(super) struct Held {
        child: Option<Child>,
        stdin: Option<ChildStdin>,
        first_err: Receiver<Option<String>>,
        started: Instant,
        exited: Option<Instant>,
    }

    impl Held {
        pub(super) fn start(mut command: Command) -> Result<Held, String> {
            command
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::piped());
            std::os::unix::process::CommandExt::process_group(&mut command, 0);
            let mut child = command.spawn().map_err(|e| e.to_string())?;
            let stdin = child.stdin.take();
            let (tx, first_err) = mpsc::channel();
            if let Some(stderr) = child.stderr.take() {
                std::thread::spawn(move || {
                    let mut lines = BufReader::new(stderr).lines().map_while(Result::ok);
                    let first = lines.next().map(|l| l.trim_end().to_string());
                    let _ = tx.send(first.filter(|l| !l.is_empty()));
                    lines.for_each(drop);
                });
            }
            Ok(Held {
                child: Some(child),
                stdin,
                first_err,
                started: Instant::now(),
                exited: None,
            })
        }

        pub(super) fn confirmed(&self) -> bool {
            self.exited.is_none() && self.started.elapsed() >= CONFIRM
        }

        /// Once the child has ended by itself, its first line on stderr; never waits for it.
        pub(super) fn ended(&mut self) -> Option<String> {
            let child = self.child.as_mut()?;
            if matches!(child.try_wait(), Ok(None)) {
                return None;
            }
            let exited = *self.exited.get_or_insert_with(Instant::now);
            match self.first_err.try_recv() {
                Ok(line) => Some(line.unwrap_or_else(|| ENDED.to_string())),
                Err(TryRecvError::Empty) if exited.elapsed() < FIRST_LINE_WAIT => None,
                Err(_) => Some(ENDED.to_string()),
            }
        }
    }

    impl Drop for Held {
        fn drop(&mut self) {
            drop(self.stdin.take());
            let Some(mut child) = self.child.take() else {
                return;
            };
            std::thread::spawn(move || {
                let start = Instant::now();
                while start.elapsed() < REAP_WAIT {
                    if !matches!(child.try_wait(), Ok(None)) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                if let Ok(pid) = i32::try_from(child.id()) {
                    let pid = nix::unistd::Pid::from_raw(pid);
                    let _ = nix::sys::signal::killpg(pid, nix::sys::signal::Signal::SIGKILL);
                }
                let _ = child.kill();
                let _ = child.wait();
            });
        }
    }
}

#[cfg(unix)]
type Build = Box<dyn Fn(bool) -> std::process::Command + Send + Sync>;

// A backend whose hold is a child process; `missing` is the note when its program was not found.
#[cfg(unix)]
struct ChildBackend {
    build: Option<Build>,
    missing: Option<String>,
    held: Mutex<Option<child::Held>>,
    ended: Mutex<Option<String>>,
}

#[cfg(unix)]
impl PowerBackend for ChildBackend {
    fn hold(&self, display: bool) -> Result<(), String> {
        let Some(build) = &self.build else {
            return Err(self.missing.clone().unwrap_or_default());
        };
        let held = child::Held::start(build(display))?;
        *lock(&self.ended) = None;
        *lock(&self.held) = Some(held);
        Ok(())
    }

    fn release(&self) {
        lock(&self.held).take();
    }

    fn note(&self) -> Option<String> {
        self.missing.clone().or_else(|| lock(&self.ended).clone())
    }

    fn confirmed(&self) -> bool {
        lock(&self.held)
            .as_ref()
            .is_some_and(child::Held::confirmed)
    }

    fn holding(&self) -> bool {
        let mut held = lock(&self.held);
        let Some(line) = held.as_mut().map(child::Held::ended) else {
            return false;
        };
        match line {
            None => true,
            Some(line) => {
                *lock(&self.ended) = Some(line);
                *held = None;
                false
            }
        }
    }
}

#[cfg(target_os = "linux")]
const NOT_FOUND: &str = "Keeping awake needs systemd-inhibit, which was not found.";
#[cfg(target_os = "linux")]
const NO_CAT: &str = "Keeping awake needs cat, which was not found.";

// `systemd-inhibit --help` lists `--no-ask-password` from systemd 257 on; older ones refuse it.
#[cfg(target_os = "linux")]
fn offers_no_ask_password(program: &std::path::Path) -> bool {
    let mut command = std::process::Command::new(program);
    command
        .arg("--help")
        .env("SYSTEMD_PAGER", "cat")
        .env("LC_ALL", "C")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());
    let Ok(mut child) = command.spawn() else {
        return false;
    };
    let (tx, rx) = std::sync::mpsc::channel();
    if let Some(mut out) = child.stdout.take() {
        std::thread::spawn(move || {
            let mut text = String::new();
            let _ = std::io::Read::read_to_string(&mut out, &mut text);
            let _ = tx.send(text);
        });
    }
    let text = rx.recv_timeout(Duration::from_secs(3)).unwrap_or_default();
    let _ = child.kill();
    let _ = child.wait();
    text.contains("--no-ask-password")
}

/// The Linux backend, looking for `systemd-inhibit` and `cat` only in `dirs`.
#[cfg(target_os = "linux")]
#[doc(hidden)]
pub fn linux_backend_in(dirs: Vec<std::path::PathBuf>) -> Box<dyn PowerBackend> {
    let path = std::env::join_paths(dirs).unwrap_or_default();
    let found = peroun_paths::find_program(&["systemd-inhibit"], &path, None);
    let cat = peroun_paths::find_program(&["cat"], &path, None);
    let missing = match (&found, &cat) {
        (None, _) => Some(NOT_FOUND),
        (Some(_), None) => Some(NO_CAT),
        _ => None,
    };
    let build = found.zip(cat).map(|(program, cat)| -> Build {
        // Read off the caller's thread while the app starts, so a first hold seldom waits.
        let probe = {
            let program = program.clone();
            std::thread::Builder::new()
                .name("peroun-inhibit-help".to_string())
                .spawn(move || offers_no_ask_password(&program))
                .ok()
        };
        let probe = Mutex::new(probe);
        let asks = std::sync::OnceLock::new();
        Box::new(move |_display: bool| {
            let mut command = std::process::Command::new(&program);
            let flag = asks.get_or_init(|| {
                lock(&probe)
                    .take()
                    .and_then(|read| read.join().ok())
                    .unwrap_or_else(|| offers_no_ask_password(&program))
            });
            if *flag {
                command.arg("--no-ask-password");
            }
            command
                .args(["--what=idle", "--who=Peroun"])
                .arg(format!("--why={REASON}"))
                .arg("--mode=block")
                .arg(&cat);
            command
        })
    });
    Box::new(ChildBackend {
        missing: missing.map(str::to_string),
        build,
        held: Mutex::default(),
        ended: Mutex::default(),
    })
}

pub fn system_backend() -> Box<dyn PowerBackend> {
    #[cfg(target_os = "linux")]
    {
        let mut dirs = vec![
            std::path::PathBuf::from("/usr/bin"),
            std::path::PathBuf::from("/bin"),
        ];
        if let Some(path) = std::env::var_os("PATH") {
            dirs.extend(std::env::split_paths(&path).filter(|d| d.is_absolute()));
        }
        linux_backend_in(dirs)
    }
    // The system's own `caffeinate` takes the same two IOKit assertions for as long as its
    // `cat` reads the pipe.
    #[cfg(target_os = "macos")]
    {
        let build = |display: bool| {
            let mut command = std::process::Command::new("/usr/bin/caffeinate");
            command.arg("-i");
            if display {
                command.arg("-d");
            }
            command.arg("/bin/cat");
            command
        };
        Box::new(ChildBackend {
            build: Some(Box::new(build)),
            missing: None,
            held: Mutex::default(),
            ended: Mutex::default(),
        })
    }
    #[cfg(windows)]
    {
        Box::new(ThreadBackend::default())
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    Box::new(NoHold)
}

#[doc(hidden)]
pub fn keep_awake_thread_alive() -> bool {
    #[cfg(windows)]
    {
        peroun_winproc::power::thread_alive()
    }
    #[cfg(not(windows))]
    false
}

#[tauri::command]
pub fn power_state(state: tauri::State<'_, PowerState>) -> PowerView {
    state.view()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_hold_never_claims_a_hold() {
        let power = PowerState::new(Box::new(NoHold), Box::new(Instant::now), Box::new(|_| {}));
        power.chat_running(1);
        let view = power.view();
        assert!(!view.held);
        assert_eq!(view.note.as_deref(), Some(NO_HOLD));
    }

    #[cfg(unix)]
    fn shell_backend(script: &'static str) -> Box<dyn PowerBackend> {
        let build = move |_display: bool| {
            let mut command = std::process::Command::new("/bin/sh");
            command.args(["-c", script]);
            command
        };
        Box::new(ChildBackend {
            build: Some(Box::new(build)),
            missing: None,
            held: Mutex::default(),
            ended: Mutex::default(),
        })
    }

    #[cfg(unix)]
    fn recording(backend: Box<dyn PowerBackend>) -> (PowerState, std::sync::Arc<Mutex<Vec<bool>>>) {
        let seen = std::sync::Arc::new(Mutex::new(Vec::new()));
        let sink = std::sync::Arc::clone(&seen);
        let emit = Box::new(move |v: &PowerView| lock(&sink).push(v.held));
        (PowerState::new(backend, Box::new(Instant::now), emit), seen)
    }

    #[cfg(unix)]
    #[test]
    fn an_immediate_exit_never_shows_as_held() {
        let (power, seen) = recording(shell_backend("echo 'fake bus refusal' >&2; exit 1"));
        power.chat_running(1);
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(3) {
            power.tick();
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(
            !lock(&seen).contains(&true),
            "emitted held: {:?}",
            lock(&seen)
        );
        assert_eq!(power.view().note.as_deref(), Some("fake bus refusal"));
    }

    #[cfg(unix)]
    #[test]
    fn a_living_child_shows_as_held_after_the_confirm() {
        let (power, seen) = recording(shell_backend("exec cat"));
        power.chat_running(1);
        assert!(!power.view().held);
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(5) && !lock(&seen).contains(&true) {
            std::thread::sleep(Duration::from_millis(50));
            power.tick();
        }
        assert!(power.view().held);
        assert_eq!(
            *lock(&seen),
            vec![false, true],
            "working shown, then held once"
        );
        power.release_all();
    }

    #[cfg(unix)]
    #[test]
    fn an_exit_with_stderr_kept_open_does_not_block() {
        let backend = shell_backend("sleep 2 >&2 & exit 1");
        backend.hold(false).expect("spawned");
        std::thread::sleep(Duration::from_millis(300));
        let start = Instant::now();
        let first = backend.holding();
        assert!(
            start.elapsed() < Duration::from_millis(100),
            "holding() waited"
        );
        let start = Instant::now();
        while backend.holding() && start.elapsed() < Duration::from_secs(3) {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(!backend.holding(), "first {first}");
        assert!(backend.note().is_some());
    }
}
