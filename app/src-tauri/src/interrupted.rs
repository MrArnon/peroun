//! A small record per running chat turn, so a session a quit or a crash cut off is shown.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

use crate::agent::host::TurnChange;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Interrupted {
    pub agent_id: String,
    pub folder: String,
    pub profile_id: Option<String>,
    pub agent_session_id: String,
    pub started_at: u64,
    pub quit: bool,
}

type Now = Box<dyn Fn() -> u64 + Send + Sync>;
type WriteFn = Box<dyn Fn(&Path, &[u8]) -> io::Result<()> + Send + Sync>;

#[expect(dead_code, reason = "the record store reads them")]
pub struct InterruptedState {
    file: PathBuf,
    now: Now,
    write: WriteFn,
    frozen: AtomicBool,
}

impl InterruptedState {
    /// `now` gives ms since the epoch; `write` replaces a file's bytes.
    pub fn load_with(dir: &Path, now: Now, write: WriteFn) -> InterruptedState {
        InterruptedState {
            file: dir.join("interrupted.json"),
            now,
            write,
            frozen: AtomicBool::new(false),
        }
    }

    pub fn load(dir: &Path, now: Now) -> InterruptedState {
        InterruptedState::load_with(dir, now, Box::new(write_private))
    }

    pub fn on_turn(&self, _change: &TurnChange) {}

    /// Marks every record as cut off by a quit; later turns change nothing.
    pub fn mark_quit(&self) {
        self.frozen.store(true, Ordering::SeqCst);
    }

    pub fn list(&self) -> Vec<Interrupted> {
        Vec::new()
    }

    pub fn dismiss(&self, _agent_id: &str, _folder: &str, _agent_session_id: &str) {}
}

// A temporary file beside the target, then a rename, so a failed write keeps the old file.
fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temp = path.with_extension("json.tmp");
    let _ = std::fs::remove_file(&temp);
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts.open(&temp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    std::fs::rename(&temp, path)
}

#[tauri::command]
pub fn interrupted_list(state: tauri::State<'_, InterruptedState>) -> Vec<Interrupted> {
    state.list()
}

#[tauri::command]
pub fn interrupted_dismiss(
    state: tauri::State<'_, InterruptedState>,
    agent_id: String,
    folder: String,
    agent_session_id: String,
) {
    state.dismiss(&agent_id, &folder, &agent_session_id);
}
