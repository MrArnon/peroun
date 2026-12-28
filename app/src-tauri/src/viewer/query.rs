//! SQL on a table through the owner's installed query tool, locked before the query runs.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStderr, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use peroun_tables::{Column, ColumnType as Kind, Row, Table};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use super::NOT_AVAILABLE;
use super::access::{GONE, REFUSED};
use super::limits::{
    QUERIES_MAX, QUERY_BAD_PATH, QUERY_BUSY, QUERY_BUSY_TABLE, QUERY_DOT_LINE, QUERY_ERROR_SHOWN,
    QUERY_MAX_BYTES, QUERY_MAX_ROWS, QUERY_MAX_STDERR, QUERY_MAX_STDOUT, QUERY_NO_READER,
    QUERY_NO_TOOL, QUERY_NOT_LOCKED, QUERY_SENTINEL, QUERY_TIMED_OUT, QUERY_TIMEOUT,
    QUERY_TOO_MUCH, QUERY_TOO_OLD, QUERY_TOOL_FLOOR,
};
use super::tables::{TableFormat, TableInfo, TableSource, TableState};
use crate::config::run::run_vars;

const TOOL_FILE: &str = if cfg!(windows) {
    "duckdb.exe"
} else {
    "duckdb"
};
const VERSION_TIMEOUT: Duration = Duration::from_secs(5);
const VERSION_MAX: usize = 64 * 1024;
const POLL: Duration = Duration::from_millis(10);
const NESTING_MAX: usize = 128;
const RESULT_NOTE: &str = "Query result";
const SCRATCH_FOLDER: &str = "queries";
const NO_VERSION: &str = "This query tool's version could not be read";
const NOT_SAVED: &str = "The choice could not be saved";
const SQL_TOO_LONG: &str = "This query is too long to run here";
const NOT_STARTED: &str = "The query tool could not be started";
const NO_ANSWER: &str = "The query tool's answer could not be read";
const NO_REASON: &str = "The query tool stopped without saying why";
const REDUNDANT_LOCKS: [&str; 2] = [
    "Failed to execute query \"SET enable_external_access=false\"",
    "Failed to execute query \"SET lock_configuration=true\"",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryTool {
    pub found: bool,
    pub path: Option<String>,
    pub version: Option<String>,
    pub usable: bool,
    pub line: Option<String>,
    pub chosen: bool,
    pub spreadsheet: bool,
}

impl QueryTool {
    fn not_found() -> QueryTool {
        QueryTool {
            found: false,
            path: None,
            version: None,
            usable: false,
            line: Some(QUERY_NO_TOOL.to_string()),
            chosen: false,
            spreadsheet: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum QueryOutcome {
    /// A result table, read by `table_rows`.
    Result {
        table: TableInfo,
        cut: bool,
    },
    Error {
        text: String,
    },
    Stopped,
    Refused {
        line: String,
    },
}

fn refused(line: &str) -> QueryOutcome {
    QueryOutcome::Refused {
        line: line.to_string(),
    }
}

fn failed(text: &str) -> QueryOutcome {
    QueryOutcome::Error {
        text: text.to_string(),
    }
}

type CheckKey = (OsString, Option<PathBuf>, PathBuf);

#[derive(Debug)]
struct Checked {
    key: CheckKey,
    tool: QueryTool,
    program: Option<PathBuf>,
}

#[derive(Debug, Default)]
struct Found {
    chosen: Option<PathBuf>,
    checked: Option<Checked>,
}

/// The tool found or chosen, its version and whether it reads spreadsheets, and the runs.
#[derive(Debug, Default)]
pub struct QueryToolState {
    found: Mutex<Found>,
    /// Each running query's stop flag, by table id.
    running: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl QueryToolState {
    /// The state with the owner's saved pick.
    pub fn with_chosen(chosen: Option<PathBuf>) -> QueryToolState {
        QueryToolState {
            found: Mutex::new(Found {
                chosen,
                checked: None,
            }),
            running: Mutex::default(),
        }
    }

    pub fn chosen(&self) -> Option<PathBuf> {
        lock(&self.found).chosen.clone()
    }

    /// The checked tool's program and spreadsheet reader, or the line that refuses a run.
    fn usable(&self) -> Result<(PathBuf, bool), String> {
        let found = lock(&self.found);
        let Some(checked) = &found.checked else {
            return Err(QUERY_NO_TOOL.to_string());
        };
        match &checked.program {
            Some(program) if checked.tool.usable => Ok((program.clone(), checked.tool.spreadsheet)),
            _ => Err(checked
                .tool
                .line
                .clone()
                .unwrap_or_else(|| QUERY_NO_TOOL.to_string())),
        }
    }

    fn set_chosen(&self, chosen: Option<PathBuf>) {
        let mut found = lock(&self.found);
        found.chosen = chosen;
        found.checked = None;
    }
}

pub struct QueryDeps<'a> {
    pub tables: &'a TableState,
    pub tool: &'a QueryToolState,
    pub env: &'a [(String, String)],
    pub scratch: &'a Path,
    pub timeout: Duration,
}

pub fn tool_with(
    state: &QueryToolState,
    login_path: &OsStr,
    chosen: Option<&Path>,
    home: &Path,
) -> QueryTool {
    let key = (
        login_path.to_os_string(),
        chosen.map(Path::to_path_buf),
        home.to_path_buf(),
    );
    if let Some(checked) = &lock(&state.found).checked
        && checked.key == key
    {
        return checked.tool.clone();
    }
    let checked = check(key, login_path, chosen, home);
    let tool = checked.tool.clone();
    lock(&state.found).checked = Some(checked);
    tool
}

fn check(key: CheckKey, login_path: &OsStr, chosen: Option<&Path>, home: &Path) -> Checked {
    let picked = chosen.filter(|p| p.is_file()).map(Path::to_path_buf);
    let is_chosen = picked.is_some();
    let program = picked
        .or_else(|| peroun_paths::find_program_as(&[TOOL_FILE], login_path, &[String::new()]));
    let Some(program) = program else {
        return Checked {
            key,
            tool: QueryTool::not_found(),
            program: None,
        };
    };
    let mut tool = QueryTool {
        found: true,
        path: Some(
            super::read::plain_path(program.clone())
                .to_string_lossy()
                .into_owned(),
        ),
        version: None,
        usable: false,
        line: Some(NO_VERSION.to_string()),
        chosen: is_chosen,
        spreadsheet: false,
    };
    if let Some(version) = version_line(&program, login_path)
        .as_deref()
        .and_then(version_of)
    {
        let (major, minor, patch) = version;
        tool.version = Some(format!("{major}.{minor}.{patch}"));
        tool.usable = version >= QUERY_TOOL_FLOOR;
        tool.line = (!tool.usable).then(|| QUERY_TOO_OLD.to_string());
        tool.spreadsheet = has_spreadsheet_reader(home, version);
    }
    Checked {
        key,
        tool,
        program: Some(program),
    }
}

/// The login shell's environment as the app has it, with the login shell's PATH.
fn login_env(login_path: &OsStr) -> Vec<(String, String)> {
    let mut vars: Vec<(String, String)> = std::env::vars_os()
        .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
        .filter(|(k, _)| !k.eq_ignore_ascii_case("PATH"))
        .collect();
    if let Some(path) = login_path.to_str().filter(|p| !p.is_empty()) {
        vars.push(("PATH".to_string(), path.to_string()));
    }
    vars
}

/// `run_vars`, and none of Peroun's own variables.
fn tool_vars(env: &[(String, String)]) -> Vec<(String, String)> {
    run_vars(env)
        .into_iter()
        .filter(|(name, _)| !name.to_ascii_uppercase().starts_with("PEROUN_"))
        .collect()
}

fn version_line(program: &Path, login_path: &OsStr) -> Option<String> {
    let mut command = Command::new(program);
    command
        .arg("--version")
        .env_clear()
        .envs(tool_vars(&login_env(login_path)));
    let limits = Limits {
        timeout: VERSION_TIMEOUT,
        stdout: VERSION_MAX,
        stderr: VERSION_MAX,
    };
    let ran = run_program(command, None, &limits, None).ok()?;
    matches!(ran.ended, Ended::Exited { ok: true })
        .then(|| String::from_utf8_lossy(&ran.stdout).into_owned())
}

/// The first `v<major>.<minor>.<patch>` in the text.
fn version_of(text: &str) -> Option<(u32, u32, u32)> {
    text.match_indices('v').find_map(|(at, _)| {
        let rest = &text[at + 1..];
        let mut parts = rest.splitn(3, '.');
        let whole = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        let major = parts.next().filter(|p| whole(p))?;
        let minor = parts.next().filter(|p| whole(p))?;
        let patch = parts.next()?;
        let patch = &patch[..patch
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(patch.len())];
        if patch.is_empty() {
            return None;
        }
        Some((
            major.parse().ok()?,
            minor.parse().ok()?,
            patch.parse().ok()?,
        ))
    })
}

fn platform() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => "osx_arm64",
        ("macos", _) => "osx_amd64",
        ("linux", "aarch64") => "linux_arm64",
        ("linux", _) => "linux_amd64",
        ("windows", "aarch64") => "windows_arm64",
        _ => "windows_amd64",
    }
}

// Installed means present: the check never runs the tool's own install.
fn has_spreadsheet_reader(home: &Path, (major, minor, patch): (u32, u32, u32)) -> bool {
    home.join(".duckdb")
        .join("extensions")
        .join(format!("v{major}.{minor}.{patch}"))
        .join(platform())
        .join("excel.duckdb_extension")
        .is_file()
}

/// Stores the canonical pick.
pub fn pick_with(
    state: &QueryToolState,
    config_dir: &Path,
    login_path: &OsStr,
    home: &Path,
    pick: &dyn Fn() -> Option<PathBuf>,
) -> QueryTool {
    let current = || tool_with(state, login_path, state.chosen().as_deref(), home);
    let Some(canonical) = pick().and_then(|p| std::fs::canonicalize(p).ok()) else {
        return current();
    };
    if !canonical.is_file() {
        return current();
    }
    save_choice(state, config_dir, Some(canonical), login_path, home)
}

/// Clears the pick.
pub fn reset_with(
    state: &QueryToolState,
    config_dir: &Path,
    login_path: &OsStr,
    home: &Path,
) -> QueryTool {
    save_choice(state, config_dir, None, login_path, home)
}

fn save_choice(
    state: &QueryToolState,
    config_dir: &Path,
    chosen: Option<PathBuf>,
    login_path: &OsStr,
    home: &Path,
) -> QueryTool {
    let mut prefs = super::prefs::load(config_dir);
    prefs.query_tool.clone_from(&chosen);
    if super::prefs::save(config_dir, &prefs).is_err() {
        let mut tool = tool_with(state, login_path, state.chosen().as_deref(), home);
        tool.line = Some(NOT_SAVED.to_string());
        return tool;
    }
    state.set_chosen(chosen.clone());
    tool_with(state, login_path, chosen.as_deref(), home)
}

/// `value` in single quotes, each quote doubled.
pub fn quote(value: &str) -> Result<String, &'static str> {
    if value.chars().any(char::is_control) {
        return Err(QUERY_BAD_PATH);
    }
    Ok(format!("'{}'", value.replace('\'', "''")))
}

/// A path as the tool reads it: without the verbatim prefix, quoted.
fn tool_path(path: &Path) -> Result<String, &'static str> {
    let plain = super::read::plain_path(path.to_path_buf());
    let text = plain.to_str().ok_or(QUERY_BAD_PATH)?;
    if text.starts_with(r"\\?\") || text.starts_with(r"\\.\") {
        return Err(QUERY_BAD_PATH);
    }
    quote(text)
}

enum Load {
    Csv,
    Parquet,
    Spreadsheet,
}

/// The lines run before the owner's query: the settings, the table's load, then the locks.
pub fn prelude(
    source: &TableSource,
    scratch: &Path,
    spreadsheet: bool,
) -> Result<String, &'static str> {
    let load = match source.format {
        TableFormat::Csv | TableFormat::Tsv => Load::Csv,
        TableFormat::Parquet => Load::Parquet,
        TableFormat::Xlsx | TableFormat::Xlsm if spreadsheet => Load::Spreadsheet,
        _ => return Err(QUERY_NO_READER),
    };
    // The tool's readers expand these as a pattern, which could load files outside the grant.
    let plain = super::read::plain_path(source.path.clone());
    if plain.to_string_lossy().contains(['*', '?', '[']) {
        return Err(QUERY_BAD_PATH);
    }
    let path = tool_path(&source.path)?;
    let temp = tool_path(&scratch.join("tmp"))?;
    let header = source.header;
    let mut lines = vec![
        "SET autoinstall_known_extensions = false;".to_string(),
        "SET autoload_known_extensions = false;".to_string(),
        "SET allow_community_extensions = false;".to_string(),
        format!("SET temp_directory = {temp};"),
        "SET max_temp_directory_size = '4GiB';".to_string(),
        "SET memory_limit = '2GB';".to_string(),
        "SET threads = 4;".to_string(),
    ];
    let read = match load {
        Load::Csv => {
            let tsv = source.format == TableFormat::Tsv;
            let delimiter = match source.delimiter.unwrap_or(if tsv { '\t' } else { ',' }) {
                // The tool's reader takes the two characters `\t` for a tab.
                '\t' => r"\t".to_string(),
                other => other.to_string(),
            };
            let delimiter = quote(&delimiter)?;
            format!("read_csv({path}, delim = {delimiter}, header = {header})")
        }
        Load::Parquet => format!("read_parquet({path})"),
        Load::Spreadsheet => {
            lines.push("LOAD excel;".to_string());
            format!("read_xlsx({path}, header = {header}, ignore_errors = true)")
        }
    };
    lines.extend([
        format!("CREATE TABLE t AS SELECT * FROM {read};"),
        "SET enable_external_access = false;".to_string(),
        "SET lock_configuration = true;".to_string(),
        ".safe_mode".to_string(),
        format!("SELECT '{QUERY_SENTINEL}' AS l;"),
    ]);
    Ok(lines.join("\n"))
}

/// The table's file is still a file under its root.
fn still_granted(source: &TableSource) -> Result<(), &'static str> {
    let path = std::fs::canonicalize(&source.path).map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => GONE,
        _ => REFUSED,
    })?;
    let root = std::fs::canonicalize(&source.root).map_err(|_| REFUSED)?;
    if path.starts_with(&root) && path.is_file() {
        Ok(())
    } else {
        Err(REFUSED)
    }
}

/// Refuses a query the tool must never see: too long, or with a line its shell would run.
fn sql_refusal(sql: &str) -> Option<&'static str> {
    if sql.len() > QUERY_MAX_BYTES {
        return Some(SQL_TOO_LONG);
    }
    sql.split(['\n', '\r'])
        .any(|line| line.trim_start().starts_with('.'))
        .then_some(QUERY_DOT_LINE)
}

/// A running query's place in the two allowed, given back on drop.
struct Busy<'a> {
    state: &'a QueryToolState,
    table_id: String,
    stop: Arc<AtomicBool>,
}

impl<'a> Busy<'a> {
    fn claim(state: &'a QueryToolState, table_id: &str) -> Result<Busy<'a>, &'static str> {
        let mut running = lock(&state.running);
        if running.contains_key(table_id) {
            return Err(QUERY_BUSY_TABLE);
        }
        if running.len() >= QUERIES_MAX {
            return Err(QUERY_BUSY);
        }
        let stop = Arc::new(AtomicBool::new(false));
        running.insert(table_id.to_string(), Arc::clone(&stop));
        Ok(Busy {
            state,
            table_id: table_id.to_string(),
            stop,
        })
    }
}

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        lock(&self.state.running).remove(&self.table_id);
    }
}

/// A run's own folder, with an empty `init.sql` and `tmp/`, removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn create(parent: &Path, run: &Path) -> io::Result<Scratch> {
        make_dir(parent, true)?;
        make_dir(run, false)?;
        let scratch = Scratch(run.to_path_buf());
        let init = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(run.join("init.sql"))?;
        #[cfg(unix)]
        only_ours(parent, run, &init)?;
        drop(init);
        std::fs::create_dir(run.join("tmp"))?;
        Ok(scratch)
    }
}

fn make_dir(path: &Path, recursive: bool) -> io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(recursive);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path)
}

/// No one else can swap the run's folder or its `init.sql`: the parent is a real folder of the
/// owner's that only the owner may change.
#[cfg(unix)]
fn only_ours(parent: &Path, run: &Path, init: &std::fs::File) -> io::Result<()> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let uid = init.metadata()?.uid();
    let refuse = || io::Error::other("the scratch folder is not private");
    let folder = std::fs::symlink_metadata(parent)?;
    if !folder.is_dir() || folder.uid() != uid {
        return Err(refuse());
    }
    if folder.mode() & 0o022 != 0 {
        std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700))?;
    }
    let made = std::fs::symlink_metadata(run)?;
    let file = std::fs::symlink_metadata(run.join("init.sql"))?;
    if made.is_dir() && made.uid() == uid && file.is_file() && file.uid() == uid && file.len() == 0
    {
        Ok(())
    } else {
        Err(refuse())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // A just-ended process can hold its folder for a moment on Windows.
        for _ in 0..20 {
            if std::fs::remove_dir_all(&self.0).is_ok() || !self.0.exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

fn run_name() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    format!("run-{:x}-{nanos:x}-{n}", std::process::id())
}

/// Removes run folders an earlier, killed app left behind; their `tmp/` can hold spilled rows.
/// The app runs one instance at a time, so a folder of another process id is no one's.
fn remove_leftovers(parent: &Path, pid: u32) {
    if !std::fs::symlink_metadata(parent).is_ok_and(|m| m.is_dir()) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(parent) else {
        return;
    };
    let ours = format!("run-{pid:x}-");
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let leftover = name.starts_with("run-") && !name.starts_with(&ours);
        if leftover && entry.file_type().is_ok_and(|t| t.is_dir()) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

pub fn query_with(deps: &QueryDeps<'_>, table_id: &str, sql: &str) -> Result<QueryOutcome, String> {
    if let Some(line) = sql_refusal(sql) {
        return Ok(refused(line));
    }
    let (program, spreadsheet) = match deps.tool.usable() {
        Ok(found) => found,
        Err(line) => return Ok(QueryOutcome::Refused { line }),
    };
    let Some(source) = deps.tables.source_of(table_id) else {
        deps.tables.status_with(table_id)?;
        return Ok(refused(QUERY_NO_READER));
    };
    if let Err(line) = still_granted(&source) {
        return Ok(refused(line));
    }
    let run = deps.scratch.join(run_name());
    let prelude = match prelude(&source, &run, spreadsheet) {
        Ok(prelude) => prelude,
        Err(line) => return Ok(refused(line)),
    };
    let busy = match Busy::claim(deps.tool, table_id) {
        Ok(busy) => busy,
        Err(line) => return Ok(refused(line)),
    };
    let scratch = Scratch::create(deps.scratch, &run).map_err(|_| NOT_STARTED.to_string())?;
    let mut command = Command::new(&program);
    command
        .arg("-init")
        .arg(run.join("init.sql"))
        .args(["-bail", "-json"])
        .current_dir(&run)
        .env_clear()
        .envs(tool_vars(deps.env));
    let limits = Limits {
        timeout: deps.timeout,
        stdout: QUERY_MAX_STDOUT,
        stderr: QUERY_MAX_STDERR,
    };
    let input = format!("{prelude}\n{sql}").into_bytes();
    let ran = run_program(command, Some(input), &limits, Some(&busy.stop));
    drop(scratch);
    drop(busy);
    let ran = ran?;
    Ok(match ran.ended {
        Ended::Stopped => QueryOutcome::Stopped,
        Ended::TimedOut => failed(QUERY_TIMED_OUT),
        Ended::TooMuch => failed(QUERY_TOO_MUCH),
        Ended::Exited { ok: false } => QueryOutcome::Error {
            text: error_text(&ran.stderr),
        },
        Ended::Exited { ok: true } => result_of(deps.tables, table_id, &ran.stdout)?,
    })
}

pub fn stop_with(deps: &QueryDeps<'_>, table_id: &str) {
    if let Some(stop) = lock(&deps.tool.running).get(table_id) {
        stop.store(true, Ordering::SeqCst);
    }
}

/// Standard error without the lines that repeat the lock or advertise the agent mode, cut.
fn error_text(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    let kept: Vec<&str> = text
        .lines()
        .map(|l| l.trim_end_matches('\r'))
        .filter(|l| {
            !REDUNDANT_LOCKS.iter().any(|r| l.starts_with(r))
                && !l.trim_start().starts_with("hint: -agent")
        })
        .collect();
    let text = kept.join("\n");
    let text = text.trim();
    if text.is_empty() {
        return NO_REASON.to_string();
    }
    text.chars().take(QUERY_ERROR_SHOWN).collect()
}

struct Limits {
    timeout: Duration,
    stdout: usize,
    stderr: usize,
}

enum Ended {
    Exited { ok: bool },
    Stopped,
    TimedOut,
    TooMuch,
}

struct Ran {
    ended: Ended,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// The process and what it starts: its own group on Unix, a job that kills on close on Windows.
struct Tree {
    #[cfg(unix)]
    group: u32,
    #[cfg(windows)]
    job: peroun_winproc::Job,
}

impl Tree {
    #[cfg(unix)]
    fn hold(child: &Child) -> io::Result<Tree> {
        Ok(Tree { group: child.id() })
    }

    #[cfg(windows)]
    fn hold(child: &Child) -> io::Result<Tree> {
        let job = peroun_winproc::Job::kill_on_close()?;
        job.assign(child.id())?;
        Ok(Tree { job })
    }

    fn end(&self) {
        #[cfg(unix)]
        crate::guard::kill_tree(self.group);
        #[cfg(windows)]
        let _ = self.job.terminate();
    }
}

fn own_group(command: &mut Command) {
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(command, 0);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::os::windows::process::CommandExt::creation_flags(command, CREATE_NO_WINDOW);
    }
}

/// Reads to the end, or until past `cap`, when it sets `over` and stops reading.
fn capture(
    from: impl Read + Send + 'static,
    cap: usize,
    over: &Arc<AtomicBool>,
) -> io::Result<JoinHandle<Vec<u8>>> {
    let over = Arc::clone(over);
    std::thread::Builder::new()
        .name("query-tool-output".to_string())
        .spawn(move || {
            let mut from = from;
            let mut kept = Vec::new();
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                match from.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) if kept.len() + n > cap => {
                        over.store(true, Ordering::SeqCst);
                        break;
                    }
                    Ok(n) => kept.extend_from_slice(&buf[..n]),
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    Err(_) => break,
                }
            }
            kept
        })
}

struct Pipes {
    stdout: JoinHandle<Vec<u8>>,
    stderr: JoinHandle<Vec<u8>>,
    stdin: Option<JoinHandle<()>>,
}

fn pipes(
    child: &mut Child,
    input: Option<Vec<u8>>,
    limits: &Limits,
    over: &Arc<AtomicBool>,
) -> io::Result<Pipes> {
    let missing = || io::Error::other("a pipe is missing");
    let out: ChildStdout = child.stdout.take().ok_or_else(missing)?;
    let err: ChildStderr = child.stderr.take().ok_or_else(missing)?;
    let stdout = capture(out, limits.stdout, over)?;
    let stderr = capture(err, limits.stderr, over)?;
    let stdin = match (input, child.stdin.take()) {
        (Some(bytes), Some(mut pipe)) => Some(
            std::thread::Builder::new()
                .name("query-tool-input".to_string())
                .spawn(move || {
                    let _ = pipe.write_all(&bytes);
                })?,
        ),
        _ => None,
    };
    Ok(Pipes {
        stdout,
        stderr,
        stdin,
    })
}

/// Runs `command` to its end, or ends its tree at a stop, the time limit or an output cap.
fn run_program(
    mut command: Command,
    input: Option<Vec<u8>>,
    limits: &Limits,
    stop: Option<&AtomicBool>,
) -> Result<Ran, String> {
    command
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    own_group(&mut command);
    let start = Instant::now();
    let mut child = command.spawn().map_err(|_| NOT_STARTED.to_string())?;
    // Without its tree held, what the tool starts could outlive a stop.
    let Ok(tree) = Tree::hold(&child) else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(NOT_STARTED.to_string());
    };
    let over = Arc::new(AtomicBool::new(false));
    let pipes = match pipes(&mut child, input, limits, &over) {
        Ok(pipes) => pipes,
        Err(_) => {
            tree.end();
            let _ = child.kill();
            let _ = child.wait();
            return Err(NOT_STARTED.to_string());
        }
    };
    let mut ended = None;
    loop {
        match child.try_wait() {
            Ok(Some(_)) | Err(_) => break,
            Ok(None) => {}
        }
        ended = if stop.is_some_and(|s| s.load(Ordering::SeqCst)) {
            Some(Ended::Stopped)
        } else if over.load(Ordering::SeqCst) {
            Some(Ended::TooMuch)
        } else if start.elapsed() >= limits.timeout {
            Some(Ended::TimedOut)
        } else {
            None
        };
        if ended.is_some() {
            tree.end();
            let _ = child.kill();
            break;
        }
        std::thread::sleep(POLL);
    }
    let status = child.wait().ok();
    // What the tool left running ends with it, so the pipes close.
    tree.end();
    if let Some(stdin) = pipes.stdin {
        let _ = stdin.join();
    }
    let stdout = pipes.stdout.join().unwrap_or_default();
    let stderr = pipes.stderr.join().unwrap_or_default();
    let ended = match ended {
        Some(ended) => ended,
        None if over.load(Ordering::SeqCst) => Ended::TooMuch,
        None => Ended::Exited {
            ok: status.is_some_and(|s| s.success()),
        },
    };
    Ok(Ran {
        ended,
        stdout,
        stderr,
    })
}

/// A JSON value as the tool writes it: numbers (and bare `NaN`, `Infinity`) as their text, and
/// objects as ordered pairs that may repeat a name.
#[derive(Debug, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Number(String),
    Text(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
}

struct Parser<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Parser<'_> {
    fn space(&mut self) {
        while matches!(self.bytes.get(self.at), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.at += 1;
        }
    }

    fn eat(&mut self, byte: u8) -> bool {
        self.space();
        let found = self.bytes.get(self.at) == Some(&byte);
        if found {
            self.at += 1;
        }
        found
    }

    fn word(&mut self, word: &str) -> bool {
        let found = self.bytes[self.at..].starts_with(word.as_bytes());
        if found {
            self.at += word.len();
        }
        found
    }

    fn value(&mut self, depth: usize) -> Option<Json> {
        if depth > NESTING_MAX {
            return None;
        }
        self.space();
        match *self.bytes.get(self.at)? {
            b'[' => {
                self.at += 1;
                let mut items = Vec::new();
                if self.eat(b']') {
                    return Some(Json::List(items));
                }
                loop {
                    items.push(self.value(depth + 1)?);
                    if self.eat(b']') {
                        return Some(Json::List(items));
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            b'{' => {
                self.at += 1;
                let mut pairs = Vec::new();
                if self.eat(b'}') {
                    return Some(Json::Object(pairs));
                }
                loop {
                    self.space();
                    let name = self.text()?;
                    if !self.eat(b':') {
                        return None;
                    }
                    pairs.push((name, self.value(depth + 1)?));
                    if self.eat(b'}') {
                        return Some(Json::Object(pairs));
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            b'"' => self.text().map(Json::Text),
            _ if self.word("null") => Some(Json::Null),
            _ if self.word("true") => Some(Json::Bool(true)),
            _ if self.word("false") => Some(Json::Bool(false)),
            _ if self.word("NaN") => Some(Json::Number("NaN".to_string())),
            _ if self.word("Infinity") => Some(Json::Number("Infinity".to_string())),
            _ if self.word("-Infinity") => Some(Json::Number("-Infinity".to_string())),
            b'-' | b'0'..=b'9' => {
                let start = self.at;
                while matches!(
                    self.bytes.get(self.at),
                    Some(b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')
                ) {
                    self.at += 1;
                }
                let text = std::str::from_utf8(&self.bytes[start..self.at]).ok()?;
                Some(Json::Number(text.to_string()))
            }
            _ => None,
        }
    }

    fn hex(&mut self) -> Option<u32> {
        let digits = self.bytes.get(self.at..self.at + 4)?;
        let unit = u32::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()?;
        self.at += 4;
        Some(unit)
    }

    fn text(&mut self) -> Option<String> {
        if self.bytes.get(self.at) != Some(&b'"') {
            return None;
        }
        self.at += 1;
        let mut out = Vec::new();
        loop {
            let run = self.bytes[self.at..]
                .iter()
                .position(|b| matches!(b, b'"' | b'\\'))?;
            out.extend_from_slice(&self.bytes[self.at..self.at + run]);
            self.at += run;
            if self.bytes[self.at] == b'"' {
                self.at += 1;
                return Some(String::from_utf8_lossy(&out).into_owned());
            }
            self.at += 1;
            let escaped = *self.bytes.get(self.at)?;
            self.at += 1;
            let c = match escaped {
                b'"' => '"',
                b'\\' => '\\',
                b'/' => '/',
                b'b' => '\u{8}',
                b'f' => '\u{c}',
                b'n' => '\n',
                b'r' => '\r',
                b't' => '\t',
                b'u' => {
                    let unit = self.hex()?;
                    let paired = (0xD800..0xDC00).contains(&unit)
                        && self.bytes[self.at..].starts_with(b"\\u");
                    let unit = if paired {
                        self.at += 2;
                        let low = self.hex()?;
                        if (0xDC00..0xE000).contains(&low) {
                            0x10000 + ((unit - 0xD800) << 10) + (low - 0xDC00)
                        } else {
                            u32::from(char::REPLACEMENT_CHARACTER)
                        }
                    } else {
                        unit
                    };
                    char::from_u32(unit).unwrap_or(char::REPLACEMENT_CHARACTER)
                }
                _ => return None,
            };
            let mut buf = [0u8; 4];
            out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
        }
    }
}

/// The first array the tool printed and the last one after it.
fn arrays(stdout: &[u8]) -> Result<(Option<Json>, Option<Json>), ()> {
    let mut parser = Parser {
        bytes: stdout,
        at: 0,
    };
    let (mut first, mut last) = (None, None);
    loop {
        parser.space();
        if parser.at >= stdout.len() {
            return Ok((first, last));
        }
        let value = parser.value(0).ok_or(())?;
        if !matches!(value, Json::List(_)) {
            return Err(());
        }
        if first.is_none() {
            first = Some(value);
        } else {
            last = Some(value);
        }
    }
}

fn is_sentinel(value: &Json) -> bool {
    let Json::List(rows) = value else {
        return false;
    };
    match rows.as_slice() {
        [Json::Object(pairs)] => match pairs.as_slice() {
            [(name, Json::Text(text))] => name == "l" && text == QUERY_SENTINEL,
            _ => false,
        },
        _ => false,
    }
}

fn compact(value: &Json, out: &mut String) {
    let quoted = |text: &str| serde_json::to_string(text).unwrap_or_default();
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Json::Number(text) => out.push_str(text),
        Json::Text(text) => out.push_str(&quoted(text)),
        Json::List(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                compact(item, out);
            }
            out.push(']');
        }
        Json::Object(pairs) => {
            out.push('{');
            for (i, (name, item)) in pairs.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&quoted(name));
                out.push(':');
                compact(item, out);
            }
            out.push('}');
        }
    }
}

fn cell(value: &Json) -> Option<String> {
    match value {
        Json::Null => None,
        Json::Bool(b) => Some(b.to_string()),
        Json::Number(text) | Json::Text(text) => Some(text.clone()),
        nested => {
            let mut out = String::new();
            compact(nested, &mut out);
            Some(out)
        }
    }
}

fn kind_of(values: &[Vec<&Json>], column: usize) -> Kind {
    let (mut number, mut boolean, mut text) = (false, false, false);
    for row in values {
        match row.get(column) {
            Some(Json::Number(_)) => number = true,
            Some(Json::Bool(_)) => boolean = true,
            Some(Json::Null) | None => {}
            Some(_) => text = true,
        }
    }
    match (text, number, boolean) {
        (false, true, false) => Kind::Number,
        (false, false, true) => Kind::Bool,
        (false, true, true) => Kind::Mixed,
        _ => Kind::Text,
    }
}

/// The owner's result after the sentinel's, as a result table of the source.
fn result_of(tables: &TableState, table_id: &str, stdout: &[u8]) -> Result<QueryOutcome, String> {
    let Ok((first, last)) = arrays(stdout) else {
        return Ok(failed(NO_ANSWER));
    };
    if !first.as_ref().is_some_and(is_sentinel) {
        return Ok(failed(QUERY_NOT_LOCKED));
    }
    let mut items = match last {
        Some(Json::List(items)) => items,
        _ => Vec::new(),
    };
    let cut = items.len() > QUERY_MAX_ROWS;
    items.truncate(QUERY_MAX_ROWS);
    let values: Vec<Vec<&Json>> = items
        .iter()
        .map(|item| match item {
            Json::Object(pairs) => pairs.iter().map(|(_, v)| v).collect(),
            other => vec![other],
        })
        .collect();
    let names: Vec<String> = match items.first() {
        Some(Json::Object(pairs)) => pairs.iter().map(|(name, _)| name.clone()).collect(),
        Some(_) => vec![peroun_tables::column_name(0)],
        None => Vec::new(),
    };
    let rows: Vec<Row> = values
        .iter()
        .map(|row| row.iter().map(|v| cell(v)).collect())
        .collect();
    let columns = names
        .into_iter()
        .enumerate()
        .map(|(i, name)| Column {
            kind: kind_of(&values, i),
            name,
        })
        .collect();
    let table = Table::from_rows(columns, rows, Some(RESULT_NOTE.to_string()));
    let id = tables.insert_result(table_id, Box::new(table))?;
    Ok(QueryOutcome::Result {
        table: tables.status_with(&id)?,
        cut,
    })
}

fn home() -> PathBuf {
    peroun_paths::Env::current().home
}

fn config_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_config_dir().map_err(|e| e.to_string())
}

/// The system's file dialog, opened by the core so the webview never names the program.
fn pick_dialog(app: &AppHandle) -> Option<PathBuf> {
    use tauri_plugin_dialog::DialogExt;
    let mut dialog = app.dialog().file().set_title("Choose a query tool");
    #[cfg(windows)]
    {
        dialog = dialog.add_filter("Programs", &["exe"]);
    }
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    dialog.blocking_pick_file()?.into_path().ok()
}

async fn blocking<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&AppHandle, &QueryToolState) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || match app.try_state::<QueryToolState>() {
        Some(state) => f(&app, &state),
        None => Err("Peroun is still starting".to_string()),
    })
    .await
    .map_err(|e| e.to_string())?
}

fn with_deps<T>(
    app: &AppHandle,
    tool: &QueryToolState,
    f: impl FnOnce(&QueryDeps<'_>) -> T,
) -> Result<T, String> {
    let tables = app.try_state::<TableState>().ok_or(NOT_AVAILABLE)?;
    let login = crate::agents::settings::login_path(false);
    tool_with(tool, &login, tool.chosen().as_deref(), &home());
    let env = login_env(&login);
    let scratch = app
        .path()
        .app_cache_dir()
        .map_err(|e| e.to_string())?
        .join(SCRATCH_FOLDER);
    static SWEPT: std::sync::Once = std::sync::Once::new();
    SWEPT.call_once(|| remove_leftovers(&scratch, std::process::id()));
    let deps = QueryDeps {
        tables: &tables,
        tool,
        env: &env,
        scratch: &scratch,
        timeout: QUERY_TIMEOUT,
    };
    Ok(f(&deps))
}

#[tauri::command]
pub async fn table_query(
    app: AppHandle,
    table_id: String,
    sql: String,
) -> Result<QueryOutcome, String> {
    blocking(app, move |app, tool| {
        with_deps(app, tool, |deps| query_with(deps, &table_id, &sql))?
    })
    .await
}

#[tauri::command]
pub async fn table_query_stop(app: AppHandle, table_id: String) -> Result<(), String> {
    blocking(app, move |app, tool| {
        let tables = app.try_state::<TableState>().ok_or(NOT_AVAILABLE)?;
        let deps = QueryDeps {
            tables: &tables,
            tool,
            env: &[],
            scratch: Path::new(""),
            timeout: QUERY_TIMEOUT,
        };
        stop_with(&deps, &table_id);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn query_tool(app: AppHandle) -> Result<QueryTool, String> {
    blocking(app, |_, state| {
        let login = crate::agents::settings::login_path(false);
        Ok(tool_with(state, &login, state.chosen().as_deref(), &home()))
    })
    .await
}

#[tauri::command]
pub async fn query_tool_pick(app: AppHandle) -> Result<QueryTool, String> {
    blocking(app, |app, state| {
        let login = crate::agents::settings::login_path(false);
        let pick = || pick_dialog(app);
        Ok(pick_with(state, &config_dir(app)?, &login, &home(), &pick))
    })
    .await
}

#[tauri::command]
pub async fn query_tool_reset(app: AppHandle) -> Result<QueryTool, String> {
    blocking(app, |app, state| {
        let login = crate::agents::settings::login_path(false);
        Ok(reset_with(state, &config_dir(app)?, &login, &home()))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn csv_at(path: &str) -> TableSource {
        TableSource {
            path: PathBuf::from(path),
            root: PathBuf::from("/granted"),
            format: TableFormat::Csv,
            delimiter: None,
            header: true,
        }
    }

    #[test]
    fn pattern_characters_in_a_path_are_refused() {
        let scratch = Path::new("/scratch/run");
        for bad in [
            "/granted/data*/a.csv",
            "/granted/a?.csv",
            "/granted/[ab].csv",
        ] {
            assert_eq!(
                prelude(&csv_at(bad), scratch, false),
                Err(QUERY_BAD_PATH),
                "{bad}"
            );
        }
        assert!(prelude(&csv_at("/granted/plain (1).csv"), scratch, false).is_ok());
    }

    #[test]
    fn a_run_folder_starts_empty_and_is_removed() {
        let dir = tempfile::tempdir().unwrap();
        let parent = dir.path().join("queries");
        let run = parent.join("run-1");
        let scratch = Scratch::create(&parent, &run).unwrap();
        assert_eq!(std::fs::read(run.join("init.sql")).unwrap(), b"");
        assert!(run.join("tmp").is_dir());
        drop(scratch);
        assert!(!run.exists());
    }

    #[test]
    fn a_run_folder_already_there_is_not_reused() {
        let dir = tempfile::tempdir().unwrap();
        let run = dir.path().join("run-1");
        std::fs::create_dir(&run).unwrap();
        std::fs::write(run.join("init.sql"), ".shell x").unwrap();
        assert!(Scratch::create(dir.path(), &run).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn the_scratch_folder_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let parent = dir.path().join("queries");
        std::fs::create_dir(&parent).unwrap();
        std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o777)).unwrap();
        let run = parent.join("run-1");
        let scratch = Scratch::create(&parent, &run).unwrap();
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&parent), 0o700);
        assert_eq!(mode(&run), 0o700);
        drop(scratch);

        let real = dir.path().join("real");
        std::fs::create_dir(&real).unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert!(Scratch::create(&link, &link.join("run-2")).is_err());
        assert!(std::fs::read_dir(&real).unwrap().next().is_none());
    }

    #[test]
    fn leftover_runs_of_another_process_are_removed() {
        let dir = tempfile::tempdir().unwrap();
        let parent = dir.path();
        for name in ["run-1f-0-0", "run-a-1-2", "notes"] {
            std::fs::create_dir_all(parent.join(name).join("tmp")).unwrap();
            std::fs::write(parent.join(name).join("tmp").join("spill"), "rows").unwrap();
        }
        std::fs::write(parent.join("run-b-0-0"), "a file").unwrap();
        remove_leftovers(parent, 0x1f);
        let mut left: Vec<_> = std::fs::read_dir(parent)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(left, ["notes", "run-1f-0-0", "run-b-0-0"]);
        remove_leftovers(&parent.join("missing"), 1);
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_queries_folder_is_not_swept() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real");
        std::fs::create_dir_all(real.join("run-1-0-0")).unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        remove_leftovers(&link, 2);
        assert!(real.join("run-1-0-0").is_dir());
    }
}
