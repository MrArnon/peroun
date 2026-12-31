use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::changes::{batches, inside};
use crate::ensure::{REDIRECTING_VARS, plain};
use crate::run::run_git;
use crate::{GitError, Limits};

pub const MAX_GREP_MATCHES: usize = 2_000;
pub const MAX_GREP_FILES: usize = 500;
pub const MAX_QUERY_CHARS: usize = 1_000;
pub const HIT_TEXT_CHARS: usize = 300;

const NOT_VALID: &str = "This search is not valid";
const ERROR_CHARS: usize = 200;
const STDERR_KEPT: u64 = 64 * 1024;
const TICK: Duration = Duration::from_millis(20);
/// Bytes of one line that are searched and decoded; a longer line's rest is never looked at.
const LINE_WINDOW: usize = 256 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrepQuery {
    pub text: String,
    pub match_case: bool,
    pub whole_word: bool,
    pub regex: bool,
    pub include: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrepHit {
    pub line: u32,
    pub column: u32,
    pub length: u32,
    pub text: String,
    pub cut: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrepFile {
    pub path: String,
    pub hits: Vec<GrepHit>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GrepResult {
    pub files: Vec<GrepFile>,
    pub matches: usize,
    pub capped: bool,
    pub timed_out: bool,
    pub error: Option<String>,
}

fn valid(query: &GrepQuery) -> bool {
    let text = &query.text;
    if text.is_empty()
        || text.chars().count() > MAX_QUERY_CHARS
        || text.contains(['\0', '\n', '\r'])
    {
        return false;
    }
    let Some(include) = query.include.as_deref() else {
        return true;
    };
    let drive = matches!(include.as_bytes(), [d, b':', ..] if d.is_ascii_alphabetic());
    !(include.starts_with(['/', '\\', ':'])
        || drive
        || Path::new(include).is_absolute()
        || include.contains("..")
        || include.contains('\0'))
}

/// Searches the files under `dir` with `git grep`: in a work tree with its untracked files, else
/// with `--no-index`; ignored and binary files are never read. Setting `stop` kills git, and the
/// search answers what it had read.
pub fn grep(
    dir: &Path,
    git: &Path,
    query: &GrepQuery,
    limits: Limits,
    stop: &AtomicBool,
) -> Result<GrepResult, GitError> {
    if !valid(query) {
        return Err(GitError::Failed(NOT_VALID.to_string()));
    }
    let deadline = Instant::now().checked_add(limits.timeout);
    let tree = match run_git(git, dir, &["rev-parse", "--is-inside-work-tree"], limits) {
        Ok(out) => String::from_utf8_lossy(&out).trim() == "true",
        Err(e @ (GitError::NotFound | GitError::TimedOut)) => return Err(e),
        Err(_) => false,
    };
    let search = Search {
        dir,
        git,
        query,
        tree,
        deadline,
        max_output: limits.max_output,
        stop,
    };
    if query.regex {
        search.regex()
    } else {
        search.fixed()
    }
}

struct Search<'a> {
    dir: &'a Path,
    git: &'a Path,
    query: &'a GrepQuery,
    tree: bool,
    deadline: Option<Instant>,
    max_output: usize,
    stop: &'a AtomicBool,
}

enum End {
    Done,
    Stopped,
    TimedOut,
    /// The reader stopped early: a cap was reached or git printed more than is read.
    Enough,
    Refused(String),
}

struct Record<'b> {
    path: &'b [u8],
    line: u32,
    column: u32,
    text: &'b [u8],
}

impl Search<'_> {
    fn args(&self, only_matches: bool) -> Vec<String> {
        let q = self.query;
        let mut args: Vec<&str> = vec![
            "grep",
            "--no-color",
            "--no-textconv",
            // One thread writes as it goes; more keep each file's whole output until it is done.
            "--threads=1",
            "-I",
            "-z",
            "-n",
            "--column",
            if self.tree {
                "--untracked"
            } else {
                "--no-index"
            },
            "--exclude-standard",
            if q.regex { "-E" } else { "-F" },
        ];
        if !q.match_case {
            args.push("-i");
        }
        if q.whole_word {
            args.push("-w");
        }
        if only_matches {
            args.push("-o");
        }
        args.extend(["-e", &q.text, "--"]);
        args.into_iter().map(str::to_string).collect()
    }

    fn command(&self, args: &[String], literal: bool) -> Command {
        let mut cmd = Command::new(self.git);
        cmd.args([
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.quotePath=false",
            "-c",
            "grep.fullName=false",
            "-C",
        ])
        .arg(plain(self.dir.to_path_buf()));
        if literal {
            cmd.arg("--literal-pathspecs");
        }
        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_PAGER", "cat")
            .env("PAGER", "cat")
            .env("GIT_EDITOR", ":")
            .env("LC_ALL", "C");
        for var in REDIRECTING_VARS {
            cmd.env_remove(var);
        }
        peroun_paths::shell::use_programs_path(&mut cmd, Duration::ZERO);
        if !self.tree {
            let top = self.dir.parent().unwrap_or(self.dir);
            cmd.env("GIT_CEILING_DIRECTORIES", plain(top.to_path_buf()));
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        cmd
    }

    fn left(&self) -> Option<Duration> {
        self.deadline
            .map(|d| d.saturating_duration_since(Instant::now()))
    }

    /// Runs git and hands each record to `each` as it arrives, until git ends, `each` answers
    /// false, the output passes its bound, the time runs out or `stop` is set.
    fn stream(
        &self,
        args: &[String],
        literal: bool,
        mut each: impl FnMut(Record<'_>) -> bool,
    ) -> Result<End, GitError> {
        if self.stop.load(Ordering::SeqCst) {
            return Ok(End::Stopped);
        }
        let mut child = match self.command(args, literal).spawn() {
            Ok(child) => child,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(GitError::NotFound),
            Err(_) => return Err(GitError::Failed("git could not run".to_string())),
        };
        let chunks = read_chunks(child.stdout.take(), self.max_output);
        let stderr = read_stderr(child.stderr.take());
        let mut pending: Vec<u8> = Vec::new();
        loop {
            if self.stop.load(Ordering::SeqCst) {
                return Ok(end(child, End::Stopped));
            }
            let wait = match self.left() {
                Some(left) if left.is_zero() => return Ok(end(child, End::TimedOut)),
                Some(left) => left.min(TICK),
                None => TICK,
            };
            match chunks.recv_timeout(wait) {
                Ok(Chunk::Over) => return Ok(end(child, End::Enough)),
                Ok(Chunk::Data(chunk)) => {
                    pending.extend_from_slice(&chunk);
                    let mut more = true;
                    // A record ends with a line feed, so a chunk without one completes none.
                    if chunk.contains(&b'\n') {
                        let used;
                        (used, more) = records(&pending, &mut |r| {
                            !self.stop.load(Ordering::SeqCst) && each(r)
                        });
                        pending.drain(..used);
                    }
                    if self.stop.load(Ordering::SeqCst) {
                        return Ok(end(child, End::Stopped));
                    }
                    if !more {
                        return Ok(end(child, End::Enough));
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        let status = loop {
            if self.stop.load(Ordering::SeqCst) {
                return Ok(end(child, End::Stopped));
            }
            if self.left().is_some_and(|left| left.is_zero()) {
                return Ok(end(child, End::TimedOut));
            }
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => std::thread::sleep(Duration::from_millis(5)),
                Err(_) => {
                    end(child, End::Done);
                    return Err(GitError::Failed("git could not run".to_string()));
                }
            }
        };
        if matches!(status.code(), Some(0 | 1)) {
            return Ok(End::Done);
        }
        let err = stderr
            .recv_timeout(Duration::from_millis(500))
            .unwrap_or_default();
        let first = first_line(&err);
        if status.code() == Some(128) && String::from_utf8_lossy(&err).contains("fatal:") {
            return Ok(End::Refused(first));
        }
        Err(GitError::Failed(if first.is_empty() {
            match status.code() {
                Some(code) => format!("git exited with code {code}"),
                None => "git was stopped".to_string(),
            }
        } else {
            first
        }))
    }
}

fn end(mut child: Child, how: End) -> End {
    let _ = child.kill();
    let _ = child.wait();
    how
}

enum Chunk {
    Data(Vec<u8>),
    /// Git printed more than `max` bytes; nothing more is read.
    Over,
}

const CHUNK_BYTES: usize = 64 * 1024;
/// Chunks read ahead of the consumer; past them the reader, and then git, wait.
const CHUNKS_AHEAD: usize = 4;

fn read_chunks(source: Option<impl Read + Send + 'static>, max: usize) -> mpsc::Receiver<Chunk> {
    let (tx, rx) = mpsc::sync_channel(CHUNKS_AHEAD);
    if let Some(mut source) = source {
        std::thread::spawn(move || {
            let mut buf = vec![0u8; CHUNK_BYTES];
            let mut read = 0usize;
            loop {
                match source.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        read += n;
                        if tx.send(Chunk::Data(buf[..n].to_vec())).is_err() {
                            break;
                        }
                        if read > max {
                            let _ = tx.send(Chunk::Over);
                            break;
                        }
                    }
                }
            }
        });
    }
    rx
}

fn read_stderr(source: Option<impl Read + Send + 'static>) -> mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    if let Some(mut source) = source {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = source.by_ref().take(STDERR_KEPT).read_to_end(&mut buf);
            let _ = std::io::copy(&mut source, &mut std::io::sink());
            let _ = tx.send(buf);
        });
    }
    rx
}

/// The first line git wrote with text, without control or direction characters, cut to
/// [`ERROR_CHARS`] characters.
fn first_line(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    let line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    line.chars()
        .filter(|&c| {
            !(c.is_control()
                || matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        })
        .take(ERROR_CHARS)
        .collect()
}

/// Hands every whole `path NUL line NUL column NUL text LF` record in `buf` to `each`; answers
/// the bytes used and whether `each` wants more.
fn records(buf: &[u8], each: &mut impl FnMut(Record<'_>) -> bool) -> (usize, bool) {
    let mut used = 0;
    while let Some((record, len)) = record_at(&buf[used..]) {
        used += len;
        if let Some(record) = record
            && !each(record)
        {
            return (used, false);
        }
    }
    (used, true)
}

fn record_at(buf: &[u8]) -> Option<(Option<Record<'_>>, usize)> {
    let mut nuls = buf
        .iter()
        .enumerate()
        .filter(|(_, b)| **b == 0)
        .map(|(i, _)| i);
    let (a, b, c) = (nuls.next()?, nuls.next()?, nuls.next()?);
    let lf = c + 1 + buf[c + 1..].iter().position(|&x| x == b'\n')?;
    let number = |field: &[u8]| std::str::from_utf8(field).ok()?.parse::<u32>().ok();
    let record = match (number(&buf[a + 1..b]), number(&buf[b + 1..c])) {
        (Some(line), Some(column)) => Some(Record {
            path: &buf[..a],
            line,
            column,
            text: &buf[c + 1..lf],
        }),
        _ => None,
    };
    Some((record, lf + 1))
}

/// A line's characters, the byte each starts at, and the UTF-16 units before each.
struct Decoded {
    chars: Vec<char>,
    starts: Vec<usize>,
    units: Vec<u32>,
    bytes: usize,
}

fn decode(bytes: &[u8]) -> Decoded {
    let mut chars = Vec::new();
    let mut starts = Vec::new();
    let mut at = 0;
    for chunk in bytes.utf8_chunks() {
        for (i, c) in chunk.valid().char_indices() {
            chars.push(c);
            starts.push(at + i);
        }
        at += chunk.valid().len();
        if !chunk.invalid().is_empty() {
            chars.push(char::REPLACEMENT_CHARACTER);
            starts.push(at);
            at += chunk.invalid().len();
        }
    }
    let mut units = Vec::with_capacity(chars.len() + 1);
    let mut n = 0u32;
    units.push(0);
    for c in &chars {
        n = n.saturating_add(c.len_utf16() as u32);
        units.push(n);
    }
    Decoded {
        chars,
        starts,
        units,
        bytes: bytes.len(),
    }
}

impl Decoded {
    /// The characters covering bytes `start..end`, widened to whole characters.
    fn widen(&self, start: usize, end: usize) -> (usize, usize) {
        let first = if start >= self.bytes {
            self.chars.len()
        } else {
            self.starts
                .partition_point(|&s| s <= start)
                .saturating_sub(1)
        };
        let last = self.starts.partition_point(|&s| s < end.min(self.bytes));
        (first, last.max(first))
    }
}

fn strip_cr(text: &[u8]) -> &[u8] {
    text.strip_suffix(b"\r").unwrap_or(text)
}

/// The line without its `\r`, cut to [`LINE_WINDOW`] bytes at a character start.
fn line_text(text: &[u8]) -> &[u8] {
    let text = strip_cr(text);
    if text.len() <= LINE_WINDOW {
        return text;
    }
    let mut cut = LINE_WINDOW;
    while cut > LINE_WINDOW - 3 && text[cut] & 0xC0 == 0x80 {
        cut -= 1;
    }
    &text[..cut]
}

/// Whether a cut line's first match, at git's 1-based byte `column`, starts past the window.
fn past_window(text: &[u8], column: u32) -> bool {
    let kept = line_text(text).len();
    kept < strip_cr(text).len() && (column as usize).saturating_sub(1) >= kept
}

fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Unicode simple lower case: a character whose lower case is several characters stays itself.
fn lower(c: char) -> char {
    let mut all = c.to_lowercase();
    match (all.next(), all.next()) {
        (Some(one), None) => one,
        _ => c,
    }
}

/// One hit for each of `spans` (character ranges) on a line, with the line's text cut to
/// [`HIT_TEXT_CHARS`] characters around the first.
fn line_hits(line: u32, d: &Decoded, spans: &[(usize, usize)]) -> Vec<GrepHit> {
    let Some(&(first, first_end)) = spans.first() else {
        return Vec::new();
    };
    let n = d.chars.len();
    let start = if n <= HIT_TEXT_CHARS {
        0
    } else {
        let room = HIT_TEXT_CHARS - (first_end - first).min(HIT_TEXT_CHARS);
        (first - first.min(room / 3)).min(n - HIT_TEXT_CHARS)
    };
    let stop = (start + HIT_TEXT_CHARS).min(n);
    let text: String = d.chars[start..stop].iter().collect();
    spans
        .iter()
        .map(|&(s, e)| GrepHit {
            line,
            column: d.units[s],
            length: d.units[e] - d.units[s],
            text: text.clone(),
            cut: d.units[start],
        })
        .collect()
}

/// Where `needle` occurs in `hay`, overlapping, in linear time.
fn occurrences(hay: &[char], needle: &[char], table: &[usize]) -> Vec<usize> {
    let mut found = Vec::new();
    let mut k = 0;
    for (i, c) in hay.iter().enumerate() {
        while k > 0 && needle[k] != *c {
            k = table[k - 1];
        }
        if needle[k] == *c {
            k += 1;
        }
        if k == needle.len() {
            found.push(i + 1 - k);
            k = table[k - 1];
        }
    }
    found
}

fn prefix_table(needle: &[char]) -> Vec<usize> {
    let mut table = vec![0; needle.len()];
    let mut k = 0;
    for i in 1..needle.len() {
        while k > 0 && needle[k] != needle[i] {
            k = table[k - 1];
        }
        if needle[k] == needle[i] {
            k += 1;
        }
        table[i] = k;
    }
    table
}

struct Needle {
    chars: Vec<char>,
    table: Vec<usize>,
    fold: bool,
    whole_word: bool,
}

impl Needle {
    fn new(query: &GrepQuery) -> Self {
        let fold = !query.match_case;
        let chars: Vec<char> = query
            .text
            .chars()
            .map(|c| if fold { lower(c) } else { c })
            .collect();
        let table = prefix_table(&chars);
        Needle {
            chars,
            table,
            fold,
            whole_word: query.whole_word,
        }
    }

    /// The first `room` occurrences in the line that do not overlap an earlier one, as character
    /// ranges.
    fn spans(&self, d: &Decoded, room: usize) -> Vec<(usize, usize)> {
        let folded: Vec<char>;
        let hay = if self.fold {
            folded = d.chars.iter().map(|&c| lower(c)).collect();
            &folded
        } else {
            &d.chars
        };
        let len = self.chars.len();
        let mut spans = Vec::new();
        let mut free = 0;
        for start in occurrences(hay, &self.chars, &self.table) {
            let end = start + len;
            let bounded = !self.whole_word
                || ((start == 0 || !word(hay[start - 1])) && (end == hay.len() || !word(hay[end])));
            if start >= free && bounded {
                if spans.len() == room {
                    break;
                }
                spans.push((start, end));
                free = end;
            }
        }
        spans
    }
}

/// Git's paths made relative to the folder with `/`; a path leading outside answers `None`.
/// Records come grouped by file, so the last answer is kept.
struct Paths<'a> {
    dir: &'a Path,
    last: Option<(Vec<u8>, Option<String>)>,
}

impl<'a> Paths<'a> {
    fn new(dir: &'a Path) -> Self {
        Paths { dir, last: None }
    }

    fn get(&mut self, raw: &[u8]) -> Option<String> {
        if let Some((seen, answer)) = &self.last
            && seen == raw
        {
            return answer.clone();
        }
        let answer = std::str::from_utf8(raw)
            .ok()
            .and_then(|p| inside(self.dir, p).ok());
        self.last = Some((raw.to_vec(), answer.clone()));
        answer
    }
}

#[derive(Default)]
struct Collect {
    result: GrepResult,
}

impl Collect {
    /// The file `path` belongs in, or `Err` when a cap stops the search.
    fn file(&mut self, path: String) -> Result<usize, ()> {
        let files = &mut self.result.files;
        if let Some(last) = files.last()
            && last.path == path
        {
            return Ok(files.len() - 1);
        }
        if files.len() >= MAX_GREP_FILES || self.result.matches >= MAX_GREP_MATCHES {
            self.result.capped = true;
            return Err(());
        }
        files.push(GrepFile {
            path,
            hits: Vec::new(),
        });
        Ok(files.len() - 1)
    }

    fn room(&self) -> usize {
        MAX_GREP_MATCHES - self.result.matches
    }

    /// Adds `hits` up to the match cap; answers false once the cap stops the search.
    fn add(&mut self, file: usize, mut hits: Vec<GrepHit>) -> bool {
        let room = MAX_GREP_MATCHES - self.result.matches;
        if room == 0 && !hits.is_empty() {
            self.result.capped = true;
            return false;
        }
        let more = hits.len() <= room;
        hits.truncate(room);
        self.result.matches += hits.len();
        self.result.files[file].hits.extend(hits);
        if !more {
            self.result.capped = true;
        }
        more
    }

    fn finish(mut self, end: End) -> GrepResult {
        match end {
            End::Done | End::Stopped => {}
            End::TimedOut => self.result.timed_out = true,
            End::Enough => self.result.capped = true,
            End::Refused(line) => {
                return GrepResult {
                    error: Some(line),
                    ..GrepResult::default()
                };
            }
        }
        self.result.files.retain(|f| !f.hits.is_empty());
        self.result
    }
}

impl Search<'_> {
    fn first_args(&self) -> Vec<String> {
        let mut args = self.args(false);
        if let Some(include) = self.query.include.as_deref().filter(|i| !i.is_empty()) {
            args.push(format!(":(glob){include}"));
        }
        args
    }

    fn fixed(&self) -> Result<GrepResult, GitError> {
        let needle = Needle::new(self.query);
        let mut paths = Paths::new(self.dir);
        let mut out = Collect::default();
        let end = self.stream(&self.first_args(), false, |r| {
            let Some(path) = paths.get(r.path) else {
                return true;
            };
            if past_window(r.text, r.column) {
                return true;
            }
            let text = line_text(r.text);
            let start = (r.column as usize).saturating_sub(1);
            let Ok(file) = out.file(path) else {
                return false;
            };
            let d = decode(text);
            // One past the room, so a line that fills it marks the result capped.
            let mut spans = needle.spans(&d, out.room() + 1);
            if spans.is_empty() {
                spans.push(d.widen(start, start + self.query.text.len()));
            }
            out.add(file, line_hits(r.line, &d, &spans))
        })?;
        Ok(out.finish(end))
    }
}

/// A line the first regular-expression run found, and the byte ranges of its matches.
struct Found {
    file: usize,
    line: u32,
    column: u32,
    text: Vec<u8>,
    spans: Vec<(usize, usize)>,
    /// A match could not be placed in the window, so neither can any later one on the line.
    done: bool,
}

impl Found {
    /// Places a match `-o` printed: the line's first at git's column, each later one by a
    /// forward search from the end of the one before, since git's later columns are wrong.
    fn place(&mut self, column: u32, matched: &[u8], whole_word: bool) -> bool {
        if matched.is_empty() || self.done {
            return false;
        }
        let start = match self.spans.last() {
            None if (column as usize).saturating_sub(1) >= self.text.len() => None,
            None => Some((column as usize).saturating_sub(1)),
            Some(&(_, end)) => find(&self.text, matched, end, whole_word),
        };
        let Some(start) = start else {
            self.done = true;
            return false;
        };
        let end = (start + matched.len()).min(self.text.len());
        self.spans.push((start, end));
        true
    }

    fn hits(&self) -> (Decoded, Vec<(usize, usize)>) {
        let d = decode(&self.text);
        if self.spans.is_empty() {
            let start = (self.column as usize).saturating_sub(1);
            let span = d.widen(start, start);
            return (d, vec![span]);
        }
        let mut spans: Vec<(usize, usize)> = Vec::new();
        for &(s, e) in &self.spans {
            let span = d.widen(s, e);
            // Matches inside one character widen to the same span.
            if spans.last().is_none_or(|&(_, end)| span.0 >= end) {
                spans.push(span);
            }
        }
        (d, spans)
    }
}

fn find(text: &[u8], matched: &[u8], from: usize, whole_word: bool) -> Option<usize> {
    let mut at = from;
    while at + matched.len() <= text.len() {
        let start = at
            + text[at..]
                .windows(matched.len())
                .position(|w| w == matched)?;
        let end = start + matched.len();
        let bounded = !whole_word
            || ((start == 0 || !word(char::from(text[start - 1])))
                && (end == text.len() || !word(char::from(text[end]))));
        if bounded {
            return Some(start);
        }
        at = start + 1;
    }
    None
}

impl Search<'_> {
    fn regex(&self) -> Result<GrepResult, GitError> {
        let mut paths = Paths::new(self.dir);
        let mut names: Vec<String> = Vec::new();
        let mut found: Vec<Found> = Vec::new();
        let mut capped = false;
        let mut end = self.stream(&self.first_args(), false, |r| {
            let Some(path) = paths.get(r.path) else {
                return true;
            };
            if past_window(r.text, r.column) {
                return true;
            }
            let text = line_text(r.text);
            if found.len() >= MAX_GREP_MATCHES {
                capped = true;
                return false;
            }
            if names.last() != Some(&path) {
                if names.len() >= MAX_GREP_FILES {
                    capped = true;
                    return false;
                }
                names.push(path);
            }
            found.push(Found {
                file: names.len() - 1,
                line: r.line,
                column: r.column,
                text: text.to_vec(),
                spans: Vec::new(),
                done: false,
            });
            true
        })?;
        if let End::Refused(line) = end {
            return Ok(Collect::default().finish(End::Refused(line)));
        }
        if matches!(end, End::Done | End::Enough) && !found.is_empty() {
            let second = self.matches(&names, &mut found, &mut capped)?;
            if !matches!(second, End::Done | End::Refused(_)) {
                end = second;
            }
        }
        let mut out = Collect::default();
        out.result.capped = capped;
        for f in &found {
            let (d, spans) = f.hits();
            let Ok(file) = out.file(names[f.file].clone()) else {
                break;
            };
            if !out.add(file, line_hits(f.line, &d, &spans)) {
                break;
            }
        }
        Ok(out.finish(end))
    }

    /// The second run, with `-o` over the files the first found, named literally and in
    /// batches: each match's text, placed on the lines the first run found.
    fn matches(
        &self,
        names: &[String],
        found: &mut [Found],
        capped: &mut bool,
    ) -> Result<End, GitError> {
        let files: HashMap<&str, usize> = names
            .iter()
            .enumerate()
            .map(|(i, n)| (n.as_str(), i))
            .collect();
        let lines: HashMap<(usize, u32), usize> = found
            .iter()
            .enumerate()
            .map(|(i, f)| ((f.file, f.line), i))
            .collect();
        let whole_word = self.query.whole_word;
        let mut paths = Paths::new(self.dir);
        let mut placed = 0usize;
        for batch in batches(names) {
            let mut args = self.args(true);
            args.extend(batch.iter().cloned());
            let end = self.stream(&args, true, |r| {
                let Some(at) = paths
                    .get(r.path)
                    .and_then(|p| files.get(p.as_str()).copied())
                    .and_then(|file| lines.get(&(file, r.line)).copied())
                else {
                    return true;
                };
                if placed >= MAX_GREP_MATCHES {
                    *capped = true;
                    return false;
                }
                if found[at].place(r.column, r.text, whole_word) {
                    placed += 1;
                }
                true
            })?;
            if !matches!(end, End::Done) {
                return Ok(end);
            }
        }
        Ok(End::Done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DEFAULT_LIMITS, git_program};
    use std::path::PathBuf;
    use std::process::Command;

    fn git_or_none() -> Option<PathBuf> {
        let path: Vec<PathBuf> =
            std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
        git_program(&path)
    }

    fn sh(git: &Path, dir: &Path, args: &[&str]) {
        let ok = Command::new(git)
            .args(args)
            .current_dir(dir)
            .status()
            .expect("git runs")
            .success();
        assert!(ok, "git {args:?} failed");
    }

    #[test]
    fn full_name_config_never_moves_paths() {
        let Some(git) = git_or_none() else {
            eprintln!("skipped: no git program found");
            return;
        };
        let tmp = tempfile::TempDir::new().unwrap();
        let repo = plain(std::fs::canonicalize(tmp.path()).unwrap());
        sh(&git, &repo, &["init", "-q"]);
        sh(&git, &repo, &["config", "grep.fullName", "true"]);
        let sub = repo.join("sub");
        std::fs::create_dir(&sub).unwrap();
        std::fs::write(sub.join("a.txt"), "x alpha\n").unwrap();
        for regex in [false, true] {
            let query = GrepQuery {
                text: "alpha".to_string(),
                match_case: true,
                whole_word: false,
                regex,
                include: None,
            };
            let got = grep(&sub, &git, &query, DEFAULT_LIMITS, &AtomicBool::new(false)).unwrap();
            let paths: Vec<&str> = got.files.iter().map(|f| f.path.as_str()).collect();
            assert_eq!(paths, ["a.txt"], "regex: {regex}");
            let hit = &got.files[0].hits[0];
            assert_eq!((hit.column, hit.length), (2, 5), "regex: {regex}");
        }
    }

    /// Up to `left` bytes of `x`, counting what was read.
    struct Endless {
        left: usize,
        read: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    }

    impl Read for Endless {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let n = buf.len().min(self.left);
            buf[..n].fill(b'x');
            self.left -= n;
            self.read.fetch_add(n, Ordering::SeqCst);
            Ok(n)
        }
    }

    fn endless(left: usize) -> (Endless, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
        let read = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        (
            Endless {
                left,
                read: read.clone(),
            },
            read,
        )
    }

    #[test]
    fn the_reader_waits_for_a_slow_consumer() {
        let (source, read) = endless(64 << 20);
        let chunks = read_chunks(Some(source), usize::MAX);
        let ahead = 1 << 20;
        let mut last = usize::MAX;
        // Wait until the reader stops moving.
        while read.load(Ordering::SeqCst) != last && read.load(Ordering::SeqCst) <= ahead {
            last = read.load(Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(
            read.load(Ordering::SeqCst) <= ahead,
            "read ahead {last} bytes"
        );
        drop(chunks);
    }

    #[test]
    fn the_reader_stops_past_its_bound() {
        let max = 1 << 20;
        let (source, read) = endless(64 << 20);
        let mut data = 0usize;
        let mut over = false;
        for chunk in read_chunks(Some(source), max) {
            match chunk {
                Chunk::Data(d) => data += d.len(),
                Chunk::Over => over = true,
            }
        }
        assert!(over);
        assert!(data <= max + CHUNK_BYTES, "{data} bytes handed on");
        assert!(read.load(Ordering::SeqCst) <= max + CHUNK_BYTES);
    }
}
