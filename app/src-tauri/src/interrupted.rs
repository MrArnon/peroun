//! A small record per running chat turn, so a session a quit or a crash cut off is shown.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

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

const DEFAULT_AGENT: &str = "claude-code";
const MAX_AGE_MS: u64 = 24 * 3_600_000;

pub struct InterruptedState {
    file: PathBuf,
    now: Now,
    write: WriteFn,
    frozen: AtomicBool,
    records: Mutex<Vec<Interrupted>>,
    loaded: Vec<Interrupted>,
}

impl InterruptedState {
    /// `now` gives ms since the epoch; `write` replaces a file's bytes.
    pub fn load_with(dir: &Path, now: Now, write: WriteFn) -> InterruptedState {
        let file = dir.join("interrupted.json");
        let at = now();
        let read = read(&file);
        let count = read.len();
        let records: Vec<Interrupted> = read
            .into_iter()
            .filter(|r| at.saturating_sub(r.started_at) <= MAX_AGE_MS)
            .collect();
        let state = InterruptedState {
            file,
            now,
            write,
            frozen: AtomicBool::new(false),
            records: Mutex::new(records.clone()),
            loaded: records,
        };
        if state.loaded.len() != count {
            state.save(&state.loaded);
        }
        state
    }

    pub fn load(dir: &Path, now: Now) -> InterruptedState {
        InterruptedState::load_with(dir, now, Box::new(write_private))
    }

    pub fn on_turn(&self, change: &TurnChange) {
        let Some(sid) = change.agent_session_id.as_deref() else {
            return;
        };
        let agent = change.agent_id.as_deref().unwrap_or(DEFAULT_AGENT);
        let record = match change.to.as_str() {
            "running" => Some(Interrupted {
                agent_id: agent.to_string(),
                folder: change.cwd.clone(),
                profile_id: change.profile_id.clone(),
                agent_session_id: sid.to_string(),
                started_at: (self.now)(),
                quit: false,
            }),
            "ready" | "closed" => None,
            _ => return,
        };
        self.change(|records| {
            let before = records.len();
            records.retain(|r| !r.is(agent, &change.cwd, sid));
            match record {
                Some(record) => records.push(record),
                None if records.len() == before => return false,
                None => {}
            }
            true
        });
    }

    /// Marks every record as cut off by a quit; later turns change nothing.
    pub fn mark_quit(&self) {
        let mut records = lock(&self.records);
        if self.frozen.swap(true, Ordering::SeqCst) {
            return;
        }
        records.iter_mut().for_each(|r| r.quit = true);
        self.save(&records);
    }

    pub fn list(&self) -> Vec<Interrupted> {
        lock(&self.records).clone()
    }

    /// The records left from the previous run; turns running now are not interrupted.
    pub fn previous(&self) -> Vec<Interrupted> {
        let records = lock(&self.records);
        records
            .iter()
            .filter(|r| {
                self.loaded.iter().any(|l| {
                    l.is(&r.agent_id, &r.folder, &r.agent_session_id)
                        && l.started_at == r.started_at
                })
            })
            .cloned()
            .collect()
    }

    pub fn dismiss(&self, agent_id: &str, folder: &str, agent_session_id: &str) {
        self.change(|records| {
            let before = records.len();
            records.retain(|r| !r.is(agent_id, folder, agent_session_id));
            records.len() != before
        });
    }

    fn change(&self, edit: impl FnOnce(&mut Vec<Interrupted>) -> bool) {
        let mut records = lock(&self.records);
        if self.frozen.load(Ordering::SeqCst) {
            return;
        }
        if edit(&mut records) {
            self.save(&records);
        }
    }

    fn save(&self, records: &[Interrupted]) {
        if let Ok(bytes) = serde_json::to_vec(records) {
            let _ = (self.write)(&self.file, &bytes);
        }
    }
}

impl Interrupted {
    fn is(&self, agent_id: &str, folder: &str, agent_session_id: &str) -> bool {
        self.agent_id == agent_id
            && self.folder == folder
            && self.agent_session_id == agent_session_id
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

// A missing file is empty; an unreadable one is set aside so the next write starts clean.
fn read(file: &Path) -> Vec<Interrupted> {
    let Ok(bytes) = std::fs::read(file) else {
        return Vec::new();
    };
    if let Ok(records) = serde_json::from_slice(&bytes) {
        return records;
    }
    let bad = file.with_extension("json.bad");
    if std::fs::rename(file, &bad).is_ok() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&bad, std::fs::Permissions::from_mode(0o600));
        }
    }
    Vec::new()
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
    state.previous()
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

#[cfg(test)]
mod tests {
    use super::*;

    const T0: u64 = 1_800_000_000_000;

    fn state(dir: &Path, at: u64) -> InterruptedState {
        InterruptedState::load_with(dir, Box::new(move || at), Box::new(write_private))
    }

    fn turn(sid: &str, to: &str) -> TurnChange {
        TurnChange {
            key: "s-1".into(),
            agent_id: Some("fake-agent".into()),
            agent_session_id: Some(sid.into()),
            cwd: "/fake/work".into(),
            profile_id: None,
            from: "ready".into(),
            to: to.into(),
        }
    }

    fn sids(records: &[Interrupted]) -> Vec<&str> {
        records
            .iter()
            .map(|r| r.agent_session_id.as_str())
            .collect()
    }

    #[test]
    fn a_turn_of_this_run_is_not_answered() {
        let dir = tempfile::tempdir().expect("temp data folder");
        let now = state(dir.path(), T0);
        now.on_turn(&turn("fake-sid-live", "running"));
        assert!(now.previous().is_empty());
        assert_eq!(sids(&now.list()), ["fake-sid-live"]);
    }

    #[test]
    fn a_record_from_the_file_is_answered() {
        let dir = tempfile::tempdir().expect("temp data folder");
        state(dir.path(), T0).on_turn(&turn("fake-sid-old", "running"));
        let later = state(dir.path(), T0 + 1_000);
        assert_eq!(sids(&later.previous()), ["fake-sid-old"]);

        later.on_turn(&turn("fake-sid-old", "running"));
        assert!(later.previous().is_empty(), "resumed and running again");
    }

    #[test]
    fn old_records_leave_the_file_at_load() {
        let dir = tempfile::tempdir().expect("temp data folder");
        state(dir.path(), T0).on_turn(&turn("fake-sid-old", "running"));
        drop(state(dir.path(), T0 + 25 * 3_600_000));
        assert!(read(&dir.path().join("interrupted.json")).is_empty());
    }
}
