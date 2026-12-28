use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager, RunEvent, Runtime};

use super::access::{Granted, granted};

const ONLY_MACOS: &str = "Quick preview is only on macOS";
const UNAVAILABLE: &str = "Quick preview is not available";
const REAP_EVERY: Duration = Duration::from_millis(500);
const END_WAIT: Duration = Duration::from_secs(1);

#[derive(Default)]
struct Slot {
    child: Option<Child>,
    generation: u64,
}

/// The system's quick preview, while one is open.
#[derive(Default)]
pub struct QuickLookState {
    slot: Arc<Mutex<Slot>>,
    exit_hook: AtomicBool,
}

fn lock(slot: &Mutex<Slot>) -> MutexGuard<'_, Slot> {
    slot.lock().unwrap_or_else(|e| e.into_inner())
}

// Signals the child; one that has not exited within a moment is waited for on its own thread,
// so a preview stuck on a hung volume never holds the caller.
fn end(child: Option<Child>) {
    let Some(mut child) = child else { return };
    let _ = child.kill();
    let deadline = Instant::now() + END_WAIT;
    while Instant::now() < deadline {
        match child.try_wait() {
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            _ => return,
        }
    }
    std::thread::spawn(move || {
        let _ = child.wait();
    });
}

/// Clears the slot when its child has exited by itself.
fn exited(slot: &mut Slot) -> bool {
    match slot.child.as_mut().map(Child::try_wait) {
        None => true,
        Some(Ok(None)) => false,
        Some(_) => {
            slot.child = None;
            true
        }
    }
}

impl QuickLookState {
    /// Starts `program args…` after stopping the running child; for tests, any program.
    pub fn start_with(&self, program: &Path, args: &[OsString], dir: &Path) -> Result<(), String> {
        self.stop();
        let mut slot = lock(&self.slot);
        let raced = slot.child.take();
        let child = Command::new(program)
            .args(args)
            .current_dir(dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let child = match child {
            Ok(child) => child,
            Err(_) => {
                drop(slot);
                end(raced);
                return Err(UNAVAILABLE.to_string());
            }
        };
        slot.child = Some(child);
        slot.generation += 1;
        let generation = slot.generation;
        drop(slot);
        end(raced);

        let shared = Arc::clone(&self.slot);
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(REAP_EVERY);
                let mut slot = lock(&shared);
                if slot.generation != generation || exited(&mut slot) {
                    break;
                }
            }
        });
        Ok(())
    }

    pub fn stop(&self) {
        let child = lock(&self.slot).child.take();
        end(child);
    }

    pub fn running(&self) -> bool {
        !exited(&mut lock(&self.slot))
    }

    /// The running child's, for tests.
    pub fn pid(&self) -> Option<u32> {
        let mut slot = lock(&self.slot);
        if exited(&mut slot) {
            return None;
        }
        slot.child.as_ref().map(Child::id)
    }
}

impl Drop for QuickLookState {
    fn drop(&mut self) {
        self.stop();
    }
}

/// `qlmanage -p <path>` as an argument list; the path is absolute, so it never reads as an option.
#[cfg(target_os = "macos")]
pub fn preview_command(path: &Path) -> Option<(PathBuf, Vec<OsString>)> {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    Some((
        PathBuf::from("/usr/bin/qlmanage"),
        vec![OsString::from("-p"), path.into_os_string()],
    ))
}

#[cfg(target_os = "linux")]
pub fn preview_command(path: &Path) -> Option<(PathBuf, Vec<OsString>)> {
    super::preview::linux_command(linux_gdbus()?, path)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn preview_command(path: &Path) -> Option<(PathBuf, Vec<OsString>)> {
    let _ = path;
    None
}

/// Whether the system has a quick previewer: macOS always, Linux once the check found one.
pub fn available() -> bool {
    #[cfg(target_os = "linux")]
    return linux_gdbus().is_some();
    #[cfg(not(target_os = "linux"))]
    return cfg!(target_os = "macos");
}

#[cfg(target_os = "linux")]
static LINUX_GDBUS: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();

/// Looks for the desktop's previewer once, off the read path; only with a session bus, since
/// `gdbus` without one would start a bus.
#[cfg(target_os = "linux")]
pub fn start_linux_check(login_path: OsString) {
    let found = if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some() {
        super::preview::linux_previewer(&login_path, &run_for_check)
    } else {
        None
    };
    let _ = LINUX_GDBUS.set(found);
}

/// The previewer's `gdbus`, `None` until the check is done.
#[cfg(target_os = "linux")]
pub fn linux_gdbus() -> Option<&'static Path> {
    LINUX_GDBUS.get()?.as_deref()
}

/// Runs `program args…` and waits at most 5 s for it.
#[cfg(target_os = "linux")]
fn run_for_check(program: &Path, args: &[&str]) -> Option<std::process::Output> {
    run_within(program, args, Duration::from_secs(5))
}

/// Runs `program args…` for its standard output, read while it runs so a long list never
/// blocks it; past `wait` it is ended.
#[cfg(any(target_os = "linux", all(unix, test)))]
fn run_within(program: &Path, args: &[&str], wait: Duration) -> Option<std::process::Output> {
    use std::io::Read;
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let deadline = Instant::now() + wait;
    let (send, read) = std::sync::mpsc::channel();
    let reading = child.stdout.take().map(|mut stdout| {
        std::thread::Builder::new()
            .name("check-output".into())
            .spawn(move || {
                let mut out = Vec::new();
                let _ = stdout.read_to_end(&mut out);
                let _ = send.send(out);
            })
    });
    if !matches!(reading, Some(Ok(_))) {
        end(Some(child));
        return None;
    }
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let left = deadline.saturating_duration_since(Instant::now());
                let stdout = read.recv_timeout(left).ok()?;
                return Some(std::process::Output {
                    status,
                    stdout,
                    stderr: Vec::new(),
                });
            }
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                end(Some(child));
                return None;
            }
        }
    }
}

pub fn quick_look_with(state: &QuickLookState, granted: &Granted) -> Result<(), String> {
    let (program, args) = preview_command(&granted.path).ok_or(ONLY_MACOS)?;
    if !program.is_file() {
        return Err(UNAVAILABLE.to_string());
    }
    let dir = granted.path.parent().unwrap_or(&granted.root);
    state.start_with(&program, &args, dir)
}

pub fn on_run_event(state: &QuickLookState, event: &RunEvent) {
    if let RunEvent::Exit = event {
        state.stop();
    }
}

/// Tauri ends the process without dropping managed state, so quitting needs its own hook.
fn stop_on_exit<R: Runtime>(app: &AppHandle<R>, state: &QuickLookState) {
    if state.exit_hook.swap(true, Ordering::SeqCst) {
        return;
    }
    let hook = tauri::plugin::Builder::<R>::new("quick-look")
        .on_event(|app, event| {
            if let Some(state) = app.try_state::<QuickLookState>() {
                on_run_event(&state, event);
            }
        })
        .build();
    if app.plugin(hook).is_err() {
        state.exit_hook.store(false, Ordering::SeqCst);
    }
}

#[tauri::command]
pub async fn viewer_quick_look(app: AppHandle, id: String) -> Result<(), String> {
    if let Some(state) = app.try_state::<QuickLookState>() {
        stop_on_exit(&app, &state);
    }
    tauri::async_runtime::spawn_blocking(move || {
        let granted = granted(&app, &id)?;
        let state = app.try_state::<QuickLookState>().ok_or(UNAVAILABLE)?;
        quick_look_with(&state, &granted)
    })
    .await
    .map_err(|_| UNAVAILABLE.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_check_reads_output_past_the_pipe_buffer() {
        let shell = Path::new("/bin/sh");
        let script = "i=0; while [ $i -lt 4000 ]; do \
            echo fake-name-0123456789-0123456789-0123456789-0123456789; i=$((i+1)); done";
        let out = run_within(shell, &["-c", script], Duration::from_secs(20))
            .expect("the check gave up on a long list");
        assert!(out.status.success());
        assert_eq!(out.stdout.len(), 4000 * 54);
        let slow = run_within(shell, &["-c", "sleep 30"], Duration::from_millis(300));
        assert!(slow.is_none(), "a check outlived its wait");
    }

    #[test]
    fn the_command_runs_off_the_main_thread() {
        fn on_the_pool<F: Future>(_: fn(AppHandle, String) -> F) {}
        on_the_pool(viewer_quick_look);
    }
}
