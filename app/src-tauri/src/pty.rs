use crate::guard::valid_session_id;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, Weak};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use peroun_index::SessionMeta;
use peroun_pty::{Pty, PtySpec};
use serde::Serialize;

const BACKLOG_MAX: usize = 1 << 20;
const WRITE_QUEUE: usize = 1024;
/// Each pty's own id, for a program inside it that tells Peroun which tab it runs in.
pub const TERMINAL_TAB_VAR: &str = "PEROUN_TERMINAL_TAB";
/// Set on agents Peroun's sidecar starts; a pty never carries it.
pub const SESSION_VAR: &str = "PEROUN_SESSION";

/// What a pty runs: a shell, or an agent's own command (a resumed session, a sign-in).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Runs {
    Shell,
    Agent,
}

/// How a path dropped on a terminal is quoted for what runs in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Quoting {
    Posix,
    Fish,
    Powershell,
    Cmd,
    Dquote,
    Plain,
}

fn this_os() -> peroun_paths::Os {
    if cfg!(target_os = "macos") {
        peroun_paths::Os::Macos
    } else if cfg!(windows) {
        peroun_paths::Os::Windows
    } else {
        peroun_paths::Os::Linux
    }
}

pub fn quoting_for(program: &Path, os: peroun_paths::Os, runs: Runs) -> Quoting {
    let windows = os == peroun_paths::Os::Windows;
    if runs == Runs::Agent {
        return if windows {
            Quoting::Dquote
        } else {
            Quoting::Posix
        };
    }
    let full = program.to_string_lossy();
    // A Windows program path may use either separator, whatever the host.
    let name = if windows {
        full.rsplit(['/', '\\']).next().unwrap_or_default()
    } else {
        full.rsplit('/').next().unwrap_or_default()
    };
    if windows {
        let lower = name.to_ascii_lowercase();
        let stem = lower.strip_suffix(".exe").unwrap_or(&lower);
        return match stem {
            "pwsh" | "powershell" => Quoting::Powershell,
            "cmd" => Quoting::Cmd,
            _ => Quoting::Plain,
        };
    }
    match name {
        "sh" | "bash" | "zsh" | "dash" | "ksh" | "mksh" | "ash" => Quoting::Posix,
        "fish" => Quoting::Fish,
        "pwsh" | "powershell" => Quoting::Powershell,
        _ => Quoting::Plain,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResumeError {
    Subagent,
    ClaudeNotFound,
    InvalidSessionId,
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
    if !valid_session_id(&session.id) {
        return Err(ResumeError::InvalidSessionId);
    }
    let cwd = [&session.project_cwd, &session.cwd]
        .into_iter()
        .filter_map(|c| c.as_deref().map(Path::new))
        .find(|p| p.is_dir())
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PtyInfo {
    pub id: String,
    pub session_id: String,
    pub exited: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub quoting: Quoting,
}

pub type Emit = Arc<dyn Fn(PtyEvent) + Send + Sync>;
/// Sees every output chunk of a tapped terminal, in order.
pub type OutputTap = Box<dyn Fn(&[u8]) + Send + Sync>;
type Tap = Arc<dyn Fn(&[u8]) + Send + Sync>;

// Output produced before the UI has attached would be lost, so it is held until the first resize.
#[derive(Default)]
struct Gate {
    attached: bool,
    backlog: Vec<u8>,
    exit: Option<Option<i32>>,
    // Kept after the exit event is delivered so a reloaded UI can still see the code.
    exited: Option<i32>,
    #[cfg(windows)]
    startup: Startup,
}

// ConPTY asks for the cursor position before its child runs and waits for the answer, which no
// terminal gives while nothing is attached; the core answers it and keeps it from the screen.
#[cfg(any(windows, test))]
mod cursor_query {
    pub(super) const QUERY: &[u8] = b"\x1b[6n";
    #[cfg_attr(not(windows), allow(dead_code))]
    pub(super) const ANSWER: &[u8] = b"\x1b[1;1R";
    // The query is ConPTY's first output, so only reads that start in the first KiB are searched.
    const LOOK: usize = 1024;

    #[derive(Default)]
    pub(super) struct Scan {
        seen: usize,
        held: Vec<u8>,
        done: bool,
    }

    impl Scan {
        /// The bytes to pass on, and whether the start-up query was among them.
        pub(super) fn feed(&mut self, bytes: Vec<u8>) -> (Vec<u8>, bool) {
            if self.done {
                return (bytes, false);
            }
            self.seen += bytes.len();
            let mut all = std::mem::take(&mut self.held);
            all.extend_from_slice(&bytes);
            if let Some(at) = all.windows(QUERY.len()).position(|w| w == QUERY) {
                self.done = true;
                all.drain(at..at + QUERY.len());
                return (all, true);
            }
            if self.seen >= LOOK {
                self.done = true;
                return (all, false);
            }
            let keep = (1..QUERY.len())
                .rev()
                .find(|&n| all.ends_with(&QUERY[..n]))
                .unwrap_or(0);
            self.held = all.split_off(all.len() - keep);
            (all, false)
        }

        pub(super) fn done(&self) -> bool {
            self.done
        }

        /// Ends the scan, giving back the bytes held as a possible start of the query.
        #[cfg_attr(not(windows), allow(dead_code))]
        pub(super) fn finish(&mut self) -> Vec<u8> {
            self.done = true;
            std::mem::take(&mut self.held)
        }
    }
}

#[cfg(windows)]
#[derive(Default)]
struct Startup {
    scan: cursor_query::Scan,
    answer: Option<SyncSender<Vec<u8>>>,
}

#[cfg(windows)]
fn answer_startup_query(g: &mut Gate, bytes: Vec<u8>) -> Vec<u8> {
    let (bytes, found) = g.startup.scan.feed(bytes);
    if found
        && let Some(answer) = g.startup.answer.take()
        && let Err(e) = answer.try_send(cursor_query::ANSWER.to_vec())
    {
        eprintln!("[pty] warning: could not answer the pseudo-console's cursor query: {e}");
    }
    if g.startup.scan.done() {
        g.startup.answer = None;
    }
    bytes
}

#[cfg(windows)]
fn startup_tail(g: &mut Gate) -> Vec<u8> {
    g.startup.answer = None;
    g.startup.scan.finish()
}

#[cfg(not(windows))]
fn startup_tail(_: &mut Gate) -> Vec<u8> {
    Vec::new()
}

struct Entry {
    pty: Arc<Pty>,
    writes: SyncSender<Vec<u8>>,
    session_id: String,
    title: Option<String>,
    quoting: Quoting,
    gate: Arc<Mutex<Gate>>,
    emit: Emit,
    id: String,
}

// A writer blocked on a child that stopped reading holds the Pty alive, so the kill is explicit.
impl Drop for Entry {
    fn drop(&mut self) {
        let _ = self.pty.kill();
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Whether an output line is the terminal's echo of `written`.
pub fn echo_matches(line: &[u8], written: &[u8]) -> bool {
    let _ = (line, written);
    false
}

#[derive(Default)]
pub struct PtyHub {
    next: AtomicU64,
    ptys: Mutex<HashMap<String, Arc<Entry>>>,
    command_emit: Mutex<Option<Emit>>,
}

fn data_event(id: &str, bytes: &[u8]) -> PtyEvent {
    PtyEvent::Data {
        id: id.to_string(),
        data_base64: STANDARD.encode(bytes),
    }
}

impl PtyHub {
    /// Where the output of terminals opened with [`PtyHub::open_command`] goes.
    pub fn set_command_emit(&self, emit: Emit) {
        *lock(&self.command_emit) = Some(emit);
    }

    /// Opens a titled terminal that belongs to no session.
    pub fn open_command(&self, spec: PtySpec, title: String, runs: Runs) -> Result<String, String> {
        self.open_titled(spec, title, runs, None)
    }

    /// [`PtyHub::open_command`], also handing `tap` every output chunk, attached or not.
    pub fn open_command_tapped(
        &self,
        spec: PtySpec,
        title: String,
        runs: Runs,
        tap: OutputTap,
    ) -> Result<String, String> {
        self.open_titled(spec, title, runs, Some(Arc::from(tap)))
    }

    fn open_titled(
        &self,
        spec: PtySpec,
        title: String,
        runs: Runs,
        tap: Option<Tap>,
    ) -> Result<String, String> {
        let emit = lock(&self.command_emit)
            .clone()
            .unwrap_or_else(|| Arc::new(|_| {}));
        let program = spec.program.display().to_string();
        self.open(String::new(), Some(title), spec, emit, runs, tap)
            .map_err(|e| format!("could not start {program}: {e}"))
    }

    pub fn open_session(
        &self,
        session_id: &str,
        spec: PtySpec,
        emit: Emit,
        runs: Runs,
    ) -> std::io::Result<String> {
        self.open(session_id.to_string(), None, spec, emit, runs, None)
    }

    fn open(
        &self,
        session_id: String,
        title: Option<String>,
        mut spec: PtySpec,
        emit: Emit,
        runs: Runs,
        tap: Option<Tap>,
    ) -> std::io::Result<String> {
        let id = format!("pty-{}", self.next.fetch_add(1, Ordering::Relaxed) + 1);
        let quoting = quoting_for(&spec.program, this_os(), runs);
        spec.env.retain(|(name, _)| {
            !name.eq_ignore_ascii_case(TERMINAL_TAB_VAR) && !name.eq_ignore_ascii_case(SESSION_VAR)
        });
        spec.env.push((TERMINAL_TAB_VAR.to_string(), id.clone()));
        let (writes, queue) = sync_channel::<Vec<u8>>(WRITE_QUEUE);
        #[cfg(windows)]
        let gate = Arc::new(Mutex::new(Gate {
            startup: Startup {
                answer: Some(writes.clone()),
                ..Startup::default()
            },
            ..Gate::default()
        }));
        #[cfg(not(windows))]
        let gate = Arc::new(Mutex::new(Gate::default()));
        let (out_gate, out_emit, out_id) = (Arc::clone(&gate), Arc::clone(&emit), id.clone());
        let (exit_gate, exit_emit, exit_id) = (Arc::clone(&gate), Arc::clone(&emit), id.clone());
        let exit_tap = tap.clone();
        let pty = Pty::spawn(
            spec,
            move |bytes| {
                let mut g = lock(&out_gate);
                #[cfg(windows)]
                let bytes = answer_startup_query(&mut g, bytes);
                if bytes.is_empty() {
                    return;
                }
                // Outside the gate, so a tap that reads the hub cannot wait on this reader.
                if let Some(tap) = &tap {
                    drop(g);
                    tap(&bytes);
                    g = lock(&out_gate);
                }
                if g.attached {
                    drop(g);
                    out_emit(data_event(&out_id, &bytes));
                } else if g.backlog.len() < BACKLOG_MAX {
                    g.backlog.extend_from_slice(&bytes);
                }
            },
            move |code| {
                let mut g = lock(&exit_gate);
                let tail = startup_tail(&mut g);
                if let Some(tap) = exit_tap.as_ref().filter(|_| !tail.is_empty()) {
                    drop(g);
                    tap(&tail);
                    g = lock(&exit_gate);
                }
                // PtyInfo.exited has no room for an unknown code, so it is reported as -1.
                g.exited = Some(code.unwrap_or(-1));
                if g.attached {
                    drop(g);
                    if !tail.is_empty() {
                        exit_emit(data_event(&exit_id, &tail));
                    }
                    exit_emit(PtyEvent::Exit { id: exit_id, code });
                } else {
                    if g.backlog.len() < BACKLOG_MAX {
                        g.backlog.extend_from_slice(&tail);
                    }
                    g.exit = Some(code);
                }
            },
        )?;
        let pty = Arc::new(pty);
        let target: Weak<Pty> = Arc::downgrade(&pty);
        std::thread::Builder::new()
            .name("peroun-pty-write".into())
            .spawn(move || {
                for bytes in queue {
                    let Some(pty) = target.upgrade() else { break };
                    let _ = pty.write(&bytes);
                }
            })?;
        let entry = Arc::new(Entry {
            pty,
            writes,
            session_id,
            title,
            quoting,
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
        let entry = self.get(id)?;
        if lock(&entry.gate).exited.is_some() {
            return Err(format!("terminal {id} has exited"));
        }
        entry.writes.try_send(bytes).map_err(|e| match e {
            TrySendError::Full(_) => "terminal is not reading input".to_string(),
            TrySendError::Disconnected(_) => format!("terminal {id} is closed"),
        })
    }

    /// Writes bytes that must never be kept, such as a sign-in code.
    pub fn write_secret(&self, id: &str, bytes: &[u8]) -> Result<(), String> {
        let encoded = STANDARD.encode(bytes);
        let sent = self.write(id, &encoded);
        let mut encoded = encoded.into_bytes();
        encoded.fill(0);
        std::hint::black_box(&encoded);
        sent
    }

    pub fn list(&self) -> Vec<PtyInfo> {
        let entries: Vec<_> = lock(&self.ptys).values().cloned().collect();
        let mut all: Vec<_> = entries
            .iter()
            .map(|e| PtyInfo {
                id: e.id.clone(),
                session_id: e.session_id.clone(),
                exited: lock(&e.gate).exited,
                title: e.title.clone(),
                quoting: e.quoting,
            })
            .collect();
        all.sort_by(|a, b| a.id.len().cmp(&b.id.len()).then_with(|| a.id.cmp(&b.id)));
        all
    }

    pub fn resize(&self, id: &str, cols: u16, rows: u16) -> Result<(), String> {
        let entry = self.get(id)?;
        entry.pty.resize(cols, rows).map_err(|e| e.to_string())?;
        let mut g = lock(&entry.gate);
        if !g.attached {
            g.attached = true;
            let backlog = std::mem::take(&mut g.backlog);
            if !backlog.is_empty() {
                (entry.emit)(data_event(&entry.id, &backlog));
            }
            if let Some(code) = g.exit.take() {
                (entry.emit)(PtyEvent::Exit {
                    id: entry.id.clone(),
                    code,
                });
            }
        }
        Ok(())
    }

    /// Whether `id` is one of the hub's terminals.
    pub fn has(&self, id: &str) -> bool {
        lock(&self.ptys).contains_key(id)
    }

    pub fn close(&self, id: &str) {
        let entry = lock(&self.ptys).remove(id);
        drop(entry);
    }

    // Each close can wait for its process tree to exit, so they run side by side.
    pub fn close_all(&self) {
        let all: Vec<_> = lock(&self.ptys).drain().map(|(_, e)| e).collect();
        std::thread::scope(|scope| {
            for entry in all {
                let _ = std::thread::Builder::new()
                    .name("peroun-pty-close".into())
                    .spawn_scoped(scope, move || drop(entry));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(id: &str, parent: Option<&str>) -> SessionMeta {
        SessionMeta {
            id: id.into(),
            parent_id: parent.map(Into::into),
            ..Default::default()
        }
    }

    fn spec_for(m: &SessionMeta) -> Result<PtySpec, ResumeError> {
        resume_spec(Path::new("claude"), m, Path::new("."), 80, 24)
    }

    #[test]
    fn rejects_ids_that_could_inject_arguments() {
        for bad in [
            "",
            "--help",
            "-x",
            "a b",
            "a&calc",
            "a\"b",
            "é1",
            &"a".repeat(129),
        ] {
            assert_eq!(
                spec_for(&meta(bad, None)),
                Err(ResumeError::InvalidSessionId),
                "{bad}"
            );
        }
        for good in ["abc-123", "0f8e_AA", &"a".repeat(128)] {
            assert!(spec_for(&meta(good, None)).is_ok(), "{good}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn close_all_closes_terminals_in_parallel() {
        let hub = PtyHub::default();
        let emit: Emit = Arc::new(|_| {});
        for _ in 0..4 {
            let spec = PtySpec {
                program: "/bin/sh".into(),
                args: vec!["-c".into(), "trap '' HUP; while :; do sleep 1; done".into()],
                cwd: std::env::temp_dir(),
                env: Vec::new(),
                cols: 80,
                rows: 24,
            };
            hub.open_session("s", spec, Arc::clone(&emit), Runs::Agent)
                .unwrap();
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
        let started = std::time::Instant::now();
        hub.close_all();
        let took = started.elapsed();
        assert!(lock(&hub.ptys).is_empty());
        assert!(
            took < std::time::Duration::from_millis(2500),
            "took {took:?}"
        );
    }

    fn feed_all(chunks: &[&[u8]]) -> (Vec<u8>, usize) {
        let mut scan = cursor_query::Scan::default();
        let (mut out, mut found) = (Vec::new(), 0);
        for chunk in chunks {
            let (bytes, hit) = scan.feed(chunk.to_vec());
            out.extend(bytes);
            found += usize::from(hit);
        }
        out.extend(scan.finish());
        (out, found)
    }

    #[test]
    fn startup_query_is_answered_once_and_kept_from_the_screen_at_every_split() {
        let cases: [(&[u8], &[u8], usize); 4] = [
            (b"\x1b[?9001h\x1b[6nhi\x1b[6n", b"\x1b[?9001hhi\x1b[6n", 1),
            (
                b"a\x1b[31m\x1b\x1b[\x1b[6\x1b[6nb",
                b"a\x1b[31m\x1b\x1b[\x1b[6b",
                1,
            ),
            (b"plain\x1b[", b"plain\x1b[", 0),
            (b"x\x1b", b"x\x1b", 0),
        ];
        for (input, want, hits) in cases {
            for at in 0..=input.len() {
                let (head, tail) = input.split_at(at);
                assert_eq!(
                    feed_all(&[head, tail]),
                    (want.to_vec(), hits),
                    "{input:?} split at {at}"
                );
            }
        }
    }

    #[test]
    fn late_query_belongs_to_the_program() {
        let mut scan = cursor_query::Scan::default();
        assert!(!scan.feed(vec![b'x'; 1024]).1);
        assert!(scan.done());
        assert_eq!(scan.feed(b"\x1b[6n".to_vec()), (b"\x1b[6n".to_vec(), false));
    }

    #[test]
    fn a_held_prefix_is_released_when_the_budget_ends() {
        let mut first = vec![b'x'; 1020];
        first.extend_from_slice(b"\x1b[6");
        let (out, found) = feed_all(&[&first, b"n"]);
        assert_eq!((out.len(), found), (1020, 1));
        let mut scan = cursor_query::Scan::default();
        assert_eq!(scan.feed(first.clone()).0, vec![b'x'; 1020]);
        assert_eq!(scan.feed(b"y".to_vec()), (b"\x1b[6y".to_vec(), false));
        assert!(scan.done());
    }

    #[test]
    fn subagent_wins_over_invalid_id() {
        assert_eq!(
            spec_for(&meta("--x", Some("p"))),
            Err(ResumeError::Subagent)
        );
    }
}
