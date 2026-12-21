use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use simargl_index::SessionMeta;
use simargl_pty::{Pty, PtySpec};

const BACKLOG_MAX: usize = 1 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResumeError {
    Subagent,
    ClaudeNotFound,
}

pub fn resume_spec(
    claude: &Path,
    session: &SessionMeta,
    home: &Path,
    cols: u16,
    rows: u16,
) -> Result<PtySpec, ResumeError> {
    if session.parent_id.is_some() {
        return Err(ResumeError::Subagent);
    }
    let cwd = session
        .cwd
        .as_deref()
        .map(Path::new)
        .filter(|p| p.is_dir())
        .unwrap_or(home);
    Ok(PtySpec {
        program: claude.to_path_buf(),
        args: vec!["--resume".to_string(), session.id.clone()],
        cwd: cwd.to_path_buf(),
        env: Vec::new(),
        cols,
        rows,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PtyEvent {
    Data { id: String, data_base64: String },
    Exit { id: String, code: Option<i32> },
}

pub type Emit = Arc<dyn Fn(PtyEvent) + Send + Sync>;

// Output produced before the UI has attached would be lost, so it is held until the first resize.
#[derive(Default)]
struct Gate {
    attached: bool,
    backlog: Vec<u8>,
    exit: Option<Option<i32>>,
}

struct Entry {
    pty: Pty,
    gate: Arc<Mutex<Gate>>,
    emit: Emit,
    id: String,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[derive(Default)]
pub struct PtyHub {
    next: AtomicU64,
    ptys: Mutex<HashMap<String, Arc<Entry>>>,
}

fn data_event(id: &str, bytes: &[u8]) -> PtyEvent {
    PtyEvent::Data {
        id: id.to_string(),
        data_base64: STANDARD.encode(bytes),
    }
}

impl PtyHub {
    pub fn open(&self, spec: PtySpec, emit: Emit) -> std::io::Result<String> {
        let id = format!("pty-{}", self.next.fetch_add(1, Ordering::Relaxed) + 1);
        let gate = Arc::new(Mutex::new(Gate::default()));
        let (out_gate, out_emit, out_id) = (Arc::clone(&gate), Arc::clone(&emit), id.clone());
        let (exit_gate, exit_emit, exit_id) = (Arc::clone(&gate), Arc::clone(&emit), id.clone());
        let pty = Pty::spawn(
            spec,
            move |bytes| {
                let mut g = lock(&out_gate);
                if g.attached {
                    drop(g);
                    out_emit(data_event(&out_id, &bytes));
                } else if g.backlog.len() < BACKLOG_MAX {
                    g.backlog.extend_from_slice(&bytes);
                }
            },
            move |code| {
                let mut g = lock(&exit_gate);
                if g.attached {
                    drop(g);
                    exit_emit(PtyEvent::Exit { id: exit_id, code });
                } else {
                    g.exit = Some(code);
                }
            },
        )?;
        let entry = Arc::new(Entry {
            pty,
            gate,
            emit,
            id: id.clone(),
        });
        lock(&self.ptys).insert(id.clone(), entry);
        Ok(id)
    }

    fn get(&self, id: &str) -> Result<Arc<Entry>, String> {
        lock(&self.ptys)
            .get(id)
            .cloned()
            .ok_or_else(|| format!("unknown terminal {id}"))
    }

    pub fn write(&self, id: &str, data_base64: &str) -> Result<(), String> {
        let bytes = STANDARD.decode(data_base64).map_err(|e| e.to_string())?;
        self.get(id)?.pty.write(&bytes).map_err(|e| e.to_string())
    }

    pub fn resize(&self, id: &str, cols: u16, rows: u16) -> Result<(), String> {
        let entry = self.get(id)?;
        entry.pty.resize(cols, rows).map_err(|e| e.to_string())?;
        let mut g = lock(&entry.gate);
        if !g.attached {
            g.attached = true;
            let backlog = std::mem::take(&mut g.backlog);
            let exit = g.exit.take();
            drop(g);
            if !backlog.is_empty() {
                (entry.emit)(data_event(&entry.id, &backlog));
            }
            if let Some(code) = exit {
                (entry.emit)(PtyEvent::Exit {
                    id: entry.id.clone(),
                    code,
                });
            }
        }
        Ok(())
    }

    pub fn close(&self, id: &str) {
        if let Some(entry) = lock(&self.ptys).remove(id) {
            let _ = entry.pty.kill();
        }
    }

    pub fn close_all(&self) {
        for (_, entry) in lock(&self.ptys).drain() {
            let _ = entry.pty.kill();
        }
    }
}
