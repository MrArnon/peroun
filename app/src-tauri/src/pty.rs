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
    echo: Option<EchoWatch>,
    repaint: Option<Repaint>,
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
    answer: Option<SyncSender<Queued>>,
}

#[cfg(windows)]
fn answer_startup_query(g: &mut Gate, bytes: Vec<u8>) -> Vec<u8> {
    let (bytes, found) = g.startup.scan.feed(bytes);
    if found
        && let Some(answer) = g.startup.answer.take()
        && let Err(e) = answer.try_send(Queued::plain(cursor_query::ANSWER.to_vec()))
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
    writes: SyncSender<Queued>,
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

fn send(entry: &Entry, item: Queued) -> Result<(), String> {
    entry.writes.try_send(item).map_err(|e| match e {
        TrySendError::Full(_) => "terminal is not reading input".to_string(),
        TrySendError::Disconnected(_) => format!("terminal {} is closed", entry.id),
    })
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

// A queued write; a secret one is zeroed wherever it is dropped, written, failed or never sent.
struct Queued {
    bytes: Vec<u8>,
    secret: bool,
}

impl Queued {
    fn plain(bytes: Vec<u8>) -> Queued {
        Queued {
            bytes,
            secret: false,
        }
    }
}

impl Drop for Queued {
    fn drop(&mut self) {
        if self.secret {
            zero(&mut self.bytes);
        }
    }
}

fn zero(bytes: &mut [u8]) {
    bytes.fill(0);
    std::hint::black_box(bytes);
}

const ECHO_LOOK: usize = 4 * 1024;
// The reader's largest chunk (peroun-pty reads at most 8 KiB at a time).
const READ_ROOM: usize = 8 * 1024;
// Room for the sequences a repaint may put inside a held piece of the echo.
const ESCAPE_ROOM: usize = 256;

// Room for the look window and one more read, so the backlog never moves (and leaves a copy of
// the echo behind in freed memory) while the echo may still be in it.
fn watch_echo(g: &mut Gate, bytes: &[u8]) {
    if cfg!(windows) {
        g.repaint = Some(Repaint::new(bytes, 0));
    }
    let origin = g.backlog.len();
    g.backlog.reserve(ECHO_LOOK + READ_ROOM);
    g.echo = Some(EchoWatch::new(bytes, origin));
}

// The system terminal on Windows paints its whole screen again when the attach resizes it, the
// echo included, so the first ECHO_LOOK bytes of live output are searched for it too. A read
// that ends in the first part of the echo keeps that part back and matches it with the next.
#[derive(Default)]
struct Repaint {
    written: Vec<u8>,
    left: usize,
    tail: Wiped,
    scratch: Scratch,
}

impl Repaint {
    fn new(written: &[u8], left: usize) -> Repaint {
        Repaint {
            written: written.to_vec(),
            left,
            tail: Wiped::with_room(written.len() + ESCAPE_ROOM),
            scratch: Scratch::default(),
        }
    }
}

impl Drop for Repaint {
    fn drop(&mut self) {
        zero(&mut self.written);
    }
}

// Removes every echo of `written` from `bytes`; answers where the first one began.
fn cut_echoes(scratch: &mut Scratch, bytes: &mut Vec<u8>, written: &[u8]) -> Option<usize> {
    let mut from = 0;
    let mut first = None;
    while let Some((start, end)) = echo_range(scratch, &bytes[from..], written) {
        let (start, end) = (from + start, from + end);
        zero(&mut bytes[start..end]);
        bytes.drain(start..end);
        first.get_or_insert(start);
        from = start;
    }
    first
}

// Live output without the echoes in it, or None when nothing is watched.
fn cut_repaint(slot: &mut Option<Repaint>, bytes: &[u8]) -> Option<Vec<u8>> {
    let watch = slot.as_mut()?;
    let held = watch.tail.len;
    let mut live = Vec::with_capacity(held + bytes.len());
    live.extend_from_slice(watch.tail.bytes());
    watch.tail.wipe();
    live.extend_from_slice(bytes);
    let first = cut_echoes(&mut watch.scratch, &mut live, &watch.written);
    // A kept piece followed on its line by the whole echo was painted over by it.
    if let Some(first) = first
        && held > 0
        && first >= held
        && !live[held..first].contains(&b'\n')
    {
        zero(&mut live[..held]);
        live.drain(..held);
    }
    watch.left = watch.left.saturating_sub(bytes.len());
    if watch.left == 0 {
        *slot = None;
    } else if let Some(start) = echo_start_at_end(&mut watch.scratch, &live, &watch.written)
        && live.len() - start <= watch.tail.buf.len()
    {
        live[start..].iter().for_each(|&b| watch.tail.push(b));
        zero(&mut live[start..]);
        live.truncate(start);
    }
    Some(live)
}

// Where the last line of `bytes` ends in the first part of the echo of `written`.
fn echo_start_at_end(scratch: &mut Scratch, bytes: &[u8], written: &[u8]) -> Option<usize> {
    let written = without_line_end(written);
    let line = bytes.iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
    scratch.fill(&bytes[line..]);
    let shown = scratch.shown();
    let longest = shown.len().min(written.len().saturating_sub(1));
    let found = (1..=longest)
        .rev()
        .find(|&m| shown[shown.len() - m..] == written[..m])
        .map(|m| line + scratch.at[shown.len() - m]);
    scratch.wipe();
    found
}

// After a secret write the backlog's output from `origin` on is searched for its echo, over at
// most ECHO_LOOK bytes; `next` is where the lines not yet searched begin.
struct EchoWatch {
    written: Vec<u8>,
    origin: usize,
    next: usize,
    scratch: Scratch,
}

impl EchoWatch {
    fn new(written: &[u8], origin: usize) -> EchoWatch {
        EchoWatch {
            written: written.to_vec(),
            origin,
            next: origin,
            scratch: Scratch::default(),
        }
    }
}

impl Drop for EchoWatch {
    fn drop(&mut self) {
        zero(&mut self.written);
    }
}

// Drops the first complete line that is the echo; once the look ends the unfinished last line
// is tried as a complete one, and at the attach (`last`) it is tried too and the watch ends.
fn drop_echo(g: &mut Gate, last: bool) {
    let Some(mut watch) = g.echo.take() else {
        return;
    };
    let end = g.backlog.len().min(watch.origin + ECHO_LOOK);
    let mut from = watch.next.min(end);
    while let Some(nl) = g.backlog[from..end].iter().position(|&b| b == b'\n') {
        let to = from + nl + 1;
        if cut_line(g, &mut watch, from, to) {
            return;
        }
        from = to;
    }
    let looked = g.backlog.len() >= watch.origin + ECHO_LOOK;
    if looked {
        let to = g.backlog[from..]
            .iter()
            .position(|&b| b == b'\n')
            .map_or(g.backlog.len(), |nl| from + nl + 1);
        cut_line(g, &mut watch, from, to);
    } else if last {
        if let Some(cut) = echo_end(&mut watch.scratch, &g.backlog[from..end], &watch.written) {
            let cut = from + cut;
            if shows_nothing(&g.backlog[cut..]) {
                zero(&mut g.backlog[from..]);
                g.backlog.truncate(from);
            } else {
                zero(&mut g.backlog[from..cut]);
                g.backlog.drain(from..cut);
            }
        }
    } else {
        watch.next = from;
        g.echo = Some(watch);
    }
}

// Cuts the echo from the line `from..to` of the backlog; false when the line does not hold it.
fn cut_line(g: &mut Gate, watch: &mut EchoWatch, from: usize, to: usize) -> bool {
    let Some(cut) = echo_end(&mut watch.scratch, &g.backlog[from..to], &watch.written) else {
        return false;
    };
    let cut = from + cut;
    // Output painted after the echo on the same line stays.
    if !shows_nothing(&g.backlog[cut..to]) {
        zero(&mut g.backlog[from..cut]);
        g.backlog.drain(from..cut);
        return true;
    }
    // After a prompt on the same line the line end stays, so the next output starts anew.
    let keep = if from > 0 && g.backlog[from - 1] != b'\n' {
        g.backlog[from..to]
            .iter()
            .rev()
            .take_while(|&&b| b == b'\r' || b == b'\n')
            .count()
    } else {
        0
    };
    zero(&mut g.backlog[from..to - keep]);
    g.backlog.drain(from..to - keep);
    true
}

/// Whether an output line is the terminal's echo of `written`: the line with its VT/ANSI
/// sequences and CR/LF removed holds `written` without its line end.
pub fn echo_matches(line: &[u8], written: &[u8]) -> bool {
    echo_end(&mut Scratch::default(), line, written).is_some()
}

// The index in `line` just past the first echo of `written`.
fn echo_end(scratch: &mut Scratch, line: &[u8], written: &[u8]) -> Option<usize> {
    echo_range(scratch, line, written).map(|(_, end)| end)
}

fn without_line_end(written: &[u8]) -> &[u8] {
    let end = written
        .iter()
        .rposition(|&b| b != b'\r' && b != b'\n')
        .map_or(0, |i| i + 1);
    &written[..end]
}

// Where in `line` the first echo of `written` starts and just past where it ends.
fn echo_range(scratch: &mut Scratch, line: &[u8], written: &[u8]) -> Option<(usize, usize)> {
    let written = without_line_end(written);
    if written.is_empty() {
        return None;
    }
    scratch.fill(line);
    let found = scratch
        .shown()
        .windows(written.len())
        .position(|w| w == written)
        .map(|i| (scratch.at[i], scratch.at[i + written.len() - 1] + 1));
    scratch.wipe();
    found
}

const ESC: u8 = 0x1b;

// A buffer of fixed size whose used bytes are zeroed when wiped, before it grows and when freed.
#[derive(Default)]
struct Wiped {
    buf: Vec<u8>,
    len: usize,
}

impl Wiped {
    fn with_room(room: usize) -> Wiped {
        Wiped {
            buf: vec![0; room],
            len: 0,
        }
    }

    fn reset(&mut self, room: usize) {
        self.wipe();
        if self.buf.len() < room {
            self.buf = vec![0; room];
        }
    }

    fn push(&mut self, b: u8) {
        self.buf[self.len] = b;
        self.len += 1;
    }

    fn bytes(&self) -> &[u8] {
        &self.buf[..self.len]
    }

    fn wipe(&mut self) {
        zero(&mut self.buf[..self.len]);
        self.len = 0;
    }
}

impl Drop for Wiped {
    fn drop(&mut self) {
        zero(&mut self.buf);
    }
}

// The shown bytes of a line, without VT/ANSI sequences and CR/LF, and where each stood; wiped
// after each match.
#[derive(Default)]
struct Scratch {
    shown: Wiped,
    at: Vec<usize>,
}

impl Scratch {
    fn fill(&mut self, line: &[u8]) {
        self.wipe();
        self.shown.reset(line.len());
        let mut i = 0;
        while i < line.len() {
            let b = line[i];
            i += 1;
            match b {
                b'\r' | b'\n' => {}
                ESC => i = sequence_end(line, i),
                _ => {
                    self.shown.push(b);
                    self.at.push(i - 1);
                }
            }
        }
    }

    fn shown(&self) -> &[u8] {
        self.shown.bytes()
    }

    fn wipe(&mut self) {
        self.shown.wipe();
        self.at.clear();
    }
}

// Whether `line` shows nothing but VT/ANSI sequences and CR/LF.
fn shows_nothing(line: &[u8]) -> bool {
    let mut i = 0;
    while i < line.len() {
        match line[i] {
            b'\r' | b'\n' => i += 1,
            ESC => i = sequence_end(line, i + 1),
            _ => return false,
        }
    }
    true
}

// `at` is just after ESC; returns the index just past the sequence.
fn sequence_end(line: &[u8], at: usize) -> usize {
    let Some(&kind) = line.get(at) else {
        return at;
    };
    let rest = at + 1;
    match kind {
        b'[' => line[rest..]
            .iter()
            .position(|b| (0x40..=0x7e).contains(b))
            .map_or(line.len(), |p| rest + p + 1),
        b']' | b'P' | b'X' | b'^' | b'_' => string_end(line, rest),
        0x20..=0x2f => line[rest..]
            .iter()
            .position(|b| (0x30..=0x7e).contains(b))
            .map_or(line.len(), |p| rest + p + 1),
        _ => rest,
    }
}

// A string sequence ends at BEL or ST, the string terminator.
fn string_end(line: &[u8], from: usize) -> usize {
    let mut i = from;
    while i < line.len() {
        match line[i] {
            0x07 => return i + 1,
            0x1b if line.get(i + 1) == Some(&b'\\') => return i + 2,
            _ => i += 1,
        }
    }
    line.len()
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
        let (writes, queue) = sync_channel::<Queued>(WRITE_QUEUE);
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
                    let cut = cut_repaint(&mut g.repaint, &bytes);
                    drop(g);
                    let live = cut.as_deref().unwrap_or(&bytes[..]);
                    if !live.is_empty() {
                        out_emit(data_event(&out_id, live));
                    }
                } else if g.backlog.len() < BACKLOG_MAX {
                    g.backlog.extend_from_slice(&bytes);
                    drop_echo(&mut g, false);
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
                    let held = g.repaint.take();
                    drop(g);
                    if let Some(held) = held.as_ref().filter(|w| w.tail.len > 0) {
                        exit_emit(data_event(&exit_id, held.tail.bytes()));
                    }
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
                for item in queue {
                    let Some(pty) = target.upgrade() else { break };
                    let _ = pty.write(&item.bytes);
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
        send(&entry, Queued::plain(bytes))
    }

    /// Writes bytes that must never be kept, such as a sign-in code: the queued copy is zeroed
    /// and, until the view attaches, the backlog drops the terminal's echo of them.
    pub fn write_secret(&self, id: &str, bytes: &[u8]) -> Result<(), String> {
        let entry = self.get(id)?;
        let item = Queued {
            bytes: bytes.to_vec(),
            secret: true,
        };
        {
            let mut g = lock(&entry.gate);
            if g.exited.is_some() {
                return Err(format!("terminal {id} has exited"));
            }
            // Set before the write, so the echo cannot reach the backlog ahead of the watch.
            if !g.attached {
                watch_echo(&mut g, bytes);
            }
        }
        let sent = send(&entry, item);
        if sent.is_err() {
            let mut g = lock(&entry.gate);
            g.echo = None;
            g.repaint = None;
        }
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
            drop_echo(&mut g, true);
            let mut backlog = std::mem::take(&mut g.backlog);
            // A repaint before the attach is in the held output too.
            if let Some(watch) = g.repaint.as_mut() {
                watch.left = ECHO_LOOK;
                cut_echoes(&mut watch.scratch, &mut backlog, &watch.written);
            }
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

    fn watching(backlog: &[u8]) -> Gate {
        Gate {
            echo: Some(EchoWatch::new(b"CODE-1\r", backlog.len())),
            backlog: backlog.to_vec(),
            ..Gate::default()
        }
    }

    fn output(g: &mut Gate, bytes: &[u8]) {
        g.backlog.extend_from_slice(bytes);
        drop_echo(g, false);
    }

    #[test]
    fn the_watched_backlog_never_moves_within_the_look_window() {
        let mut g = Gate {
            backlog: b"code: ".to_vec(),
            ..Gate::default()
        };
        watch_echo(&mut g, b"CODE-1\r");
        let start = g.backlog.as_ptr();
        output(&mut g, b"CODE");
        output(&mut g, &[b'x'; ECHO_LOOK - 10]);
        output(&mut g, &[b'y'; READ_ROOM]);
        assert_eq!(g.backlog.as_ptr(), start);
    }

    #[test]
    fn the_echo_after_a_prompt_is_dropped_in_pieces() {
        let mut g = watching(b"code: ");
        output(&mut g, b"CODE");
        output(&mut g, b"-1\r\nafter\r\n");
        assert_eq!(g.backlog, b"code: \r\nafter\r\n");
        assert!(g.echo.is_none());
    }

    #[test]
    fn an_echo_on_its_own_line_takes_its_line_end() {
        let mut g = watching(b"code:\r\n");
        output(&mut g, b"\x1b[?25lCODE-1\x1b[?25h\r\nafter\r\n");
        assert_eq!(g.backlog, b"code:\r\nafter\r\n");
        assert!(g.echo.is_none());
    }

    #[test]
    fn an_echo_past_the_look_is_kept() {
        let mut g = watching(b"");
        output(&mut g, &[b'x'; ECHO_LOOK]);
        assert!(g.echo.is_none());
        output(&mut g, b"\r\nCODE-1\r\n");
        assert!(g.backlog.ends_with(b"CODE-1\r\n"));
    }

    #[test]
    fn an_unfinished_echo_is_dropped_at_the_attach() {
        let mut g = watching(b"");
        output(&mut g, b"CODE-1");
        drop_echo(&mut g, true);
        assert!(g.backlog.is_empty());
        assert!(g.echo.is_none());
    }

    #[test]
    fn output_painted_after_the_echo_on_its_line_stays() {
        let mut g = watching(b"");
        output(&mut g, b"\x1b[1;1HCODE-1\x1b[2;1Hafter\r\n");
        assert_eq!(g.backlog, b"\x1b[2;1Hafter\r\n");
        assert!(g.echo.is_none());
    }

    #[test]
    fn output_after_an_unfinished_echo_stays_at_the_attach() {
        let mut g = watching(b"");
        output(&mut g, b"CODE-1\x1b[2;1Hafter");
        drop_echo(&mut g, true);
        assert_eq!(g.backlog, b"\x1b[2;1Hafter");
        assert!(g.echo.is_none());
    }

    #[test]
    fn a_repaint_after_the_attach_loses_the_echo() {
        let mut slot = Some(Repaint::new(b"CODE-1\r", 64));
        let live = cut_repaint(&mut slot, b"\x1b[HCODE-1\x1b[K\r\nafter\x1b[K\r\n").unwrap();
        assert_eq!(live, b"\x1b[H\x1b[K\r\nafter\x1b[K\r\n");
        assert!(slot.is_some());
        let live = cut_repaint(&mut slot, &[b'x'; 64]).unwrap();
        assert_eq!(live.len(), 64);
        assert!(slot.is_none());
        assert!(cut_repaint(&mut slot, b"CODE-1").is_none());
    }

    #[test]
    fn an_echo_on_an_open_line_is_cut_when_the_look_ends() {
        let mut g = watching(b"");
        output(&mut g, b"code: CODE-1");
        output(&mut g, &[b'.'; ECHO_LOOK]);
        assert!(g.echo.is_none());
        assert_eq!(g.backlog, [b'.'; ECHO_LOOK]);
    }

    #[test]
    fn a_repaint_split_across_two_reads_is_held_then_cut() {
        let mut slot = Some(Repaint::new(b"CODE-1\r", 64));
        let live = cut_repaint(&mut slot, b"code: CO").unwrap();
        assert_eq!(live, b"code: ");
        let live = cut_repaint(&mut slot, b"\x1b[KDE-1\r\nafter").unwrap();
        assert_eq!(live, b"\r\nafter");
        let live = cut_repaint(&mut slot, b"code: CX").unwrap();
        assert_eq!(live, b"code: CX");
        assert_eq!(cut_repaint(&mut slot, b"CO").unwrap(), b"");
        let live = cut_repaint(&mut slot, b"\rCODE-1\r\nafter").unwrap();
        assert_eq!(live, b"\r\r\nafter");
    }

    #[test]
    fn matching_copies_are_zeroed() {
        let zeroed = |w: &Wiped| w.len == 0 && w.buf.iter().all(|&b| b == 0);
        let mut g = watching(b"");
        output(&mut g, b"a line\r\nCODE");
        let watch = g.echo.as_ref().unwrap();
        assert!(!watch.scratch.shown.buf.is_empty());
        assert!(zeroed(&watch.scratch.shown));
        output(&mut g, b"-1\r\n");
        assert!(g.echo.is_none());

        let mut slot = Some(Repaint::new(b"CODE-1\r", 64));
        cut_repaint(&mut slot, b"\x1b[HCODE-1\r\nCO").unwrap();
        let watch = slot.as_ref().unwrap();
        assert!(zeroed(&watch.scratch.shown));
        assert_eq!(watch.tail.bytes(), b"CO");
        let room = watch.tail.buf.as_ptr();
        cut_repaint(&mut slot, b"DE-1\r\n").unwrap();
        let watch = slot.as_ref().unwrap();
        assert!(zeroed(&watch.tail), "the kept tail was not zeroed");
        assert_eq!(watch.tail.buf.as_ptr(), room, "the kept tail moved");
        assert!(zeroed(&watch.scratch.shown));

        let mut scratch = Scratch::default();
        scratch.fill(b"short");
        scratch.fill(b"a longer \x1b[1mline\x1b[0m");
        assert_eq!(scratch.shown(), b"a longer line");
        scratch.wipe();
        assert!(zeroed(&scratch.shown));
    }

    #[test]
    fn every_echo_in_held_output_is_cut() {
        let mut held = b"CODE-1\r\nafter\r\n\x1b[HCODE-1\x1b[K\r\nafter".to_vec();
        cut_echoes(&mut Scratch::default(), &mut held, b"CODE-1\r");
        assert_eq!(held, b"\r\nafter\r\n\x1b[H\x1b[K\r\nafter");
    }

    #[test]
    fn sequences_are_stripped_before_the_match() {
        assert!(echo_matches(
            b"\x1b]0;t\x07\x1b(BCODE-1\x1b[0m\r\n",
            b"CODE-1\r\n"
        ));
        assert!(!echo_matches(b"CODE\r\n", b"CODE-1\r"));
        assert!(!echo_matches(b"anything\r\n", b"\r\n"));
    }
}
