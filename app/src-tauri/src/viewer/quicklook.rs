use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use tauri::{AppHandle, Manager, RunEvent, Runtime};

use super::access::{Granted, granted};

const ONLY_MACOS: &str = "Quick preview is only on macOS";
const UNAVAILABLE: &str = "Quick preview is not available";
const REAP_EVERY: Duration = Duration::from_millis(500);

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

fn kill(slot: &mut Slot) {
    if let Some(mut child) = slot.child.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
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
        let mut slot = lock(&self.slot);
        kill(&mut slot);
        let child = Command::new(program)
            .args(args)
            .current_dir(dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| UNAVAILABLE.to_string())?;
        slot.child = Some(child);
        slot.generation += 1;
        let generation = slot.generation;
        drop(slot);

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
        kill(&mut lock(&self.slot));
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

#[cfg(not(target_os = "macos"))]
pub fn preview_command(path: &Path) -> Option<(PathBuf, Vec<OsString>)> {
    let _ = path;
    None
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
pub fn viewer_quick_look(app: AppHandle, id: String) -> Result<(), String> {
    let granted = granted(&app, &id)?;
    let state = app.try_state::<QuickLookState>().ok_or(UNAVAILABLE)?;
    stop_on_exit(&app, &state);
    quick_look_with(&state, &granted)
}
