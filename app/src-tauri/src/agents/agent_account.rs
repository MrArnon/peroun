//! Another agent's account in a folder of its own: its environment, status, sign-in tab,
//! sign-out and delete.

use std::ffi::OsStr;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Instant;

use peroun_agents::table::{
    AccountSpec, AgentRow, Answer, FixedConfig, SignOut, StatusProbe, windows_extensions,
};
use peroun_edit::files::Trash;
use peroun_paths::Os;
use serde::Serialize;
use tauri::{AppHandle, Manager};

use super::account::{self, AccountDeps, AccountState, AccountStatus};
use super::signin::{SignedOut, TerminalOpened};
use crate::editor::consent::EditConsent;
use crate::profiles::{ProfileKind, is_link, private_dir, write_private};
use crate::{ProfileStore, PtySpec};

pub const CLEARING_MARKER: &str = ".peroun-clearing";
const CONFIG_MAX: u64 = 64 * 1024;
const RUN_MS: u64 = 30_000;
pub(crate) const TEXT_NOT_HERE: &str =
    "Connections for this agent are not available on this system";
const WHY_NOT_HERE: &str = "connections for this agent are not available on this system";
const WHY_NOT_OURS: &str = "its folder is a link or not Peroun's own";
pub(crate) const TEXT_SESSIONS: &str = "Close this connection's sessions first";
pub(crate) const TEXT_NOT_FINISHED: &str = "The last sign-out did not finish; sign out again.";
const TEXT_UNSAFE: &str = "This connection's settings file could not be made safe";
pub(crate) const TEXT_NOT_ALLOWED: &str = "This agent's program has not been allowed to run yet";
const TEXT_NOT_AGENT: &str = "Not an agent connection";
const WHY_NOT_ALLOWED: &str = "its program has not been allowed to run yet";

/// What a connection's runs set and remove over the owner's environment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConnectionEnv {
    pub set: Vec<(String, String)>,
    pub unset: Vec<String>,
    pub unset_prefixes: Vec<String>,
}

pub struct AgentAccountDeps<'a> {
    pub program: &'a Path,
    pub folder: &'a Path,
    pub spec: &'a AccountSpec,
    pub owner_env: &'a [(String, String)],
    pub consent: &'a dyn EditConsent,
    pub trash: &'a dyn Trash,
    /// Whether the program's resolved path is consented, so a status may run it unasked.
    pub consented: bool,
}

/// A sign-out's answer, with the line that says why it did not finish.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSignedOut {
    pub supported: bool,
    pub done: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

impl AgentSignedOut {
    fn refused(message: String) -> AgentSignedOut {
        AgentSignedOut {
            supported: true,
            done: false,
            message: Some(message),
        }
    }

    /// The command's answer: a refusal with its line is an error the page shows.
    pub(crate) fn answer(self) -> Result<SignedOut, String> {
        match self.message {
            Some(line) if !self.done => Err(line),
            _ => Ok(SignedOut {
                supported: self.supported,
                done: self.done,
            }),
        }
    }
}

pub(crate) fn this_os() -> Os {
    if cfg!(windows) {
        Os::Windows
    } else if cfg!(target_os = "macos") {
        Os::Macos
    } else {
        Os::Linux
    }
}

fn same_name(a: &str, b: &str) -> bool {
    if cfg!(windows) {
        a.eq_ignore_ascii_case(b)
    } else {
        a == b
    }
}

fn has_prefix(name: &str, prefix: &str) -> bool {
    let (name, prefix) = (name.as_bytes(), prefix.as_bytes());
    name.len() >= prefix.len()
        && if cfg!(windows) {
            name[..prefix.len()].eq_ignore_ascii_case(prefix)
        } else {
            name.starts_with(prefix)
        }
}

pub fn connection_env(
    folder: &Path,
    spec: &AccountSpec,
    owner_env: &[(String, String)],
) -> ConnectionEnv {
    let mut set = vec![(
        spec.home_var.to_string(),
        folder.to_string_lossy().into_owned(),
    )];
    set.extend(
        spec.fixed_env
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string())),
    );
    let unset_prefixes: Vec<String> = spec
        .clear_env
        .iter()
        .filter_map(|entry| entry.strip_suffix('*'))
        .filter(|prefix| !prefix.is_empty())
        .map(str::to_string)
        .collect();
    let plain = spec.clear_env.iter().copied().filter(|e| !e.ends_with('*'));
    let prefixed = owner_env
        .iter()
        .map(|(name, _)| name.as_str())
        .filter(|name| unset_prefixes.iter().any(|p| has_prefix(name, p)));
    let mut unset: Vec<String> = Vec::new();
    for name in plain.chain(prefixed) {
        let kept = set.iter().any(|(k, _)| same_name(k, name));
        if !kept && !unset.iter().any(|u| same_name(u, name)) {
            unset.push(name.to_string());
        }
    }
    ConnectionEnv {
        set,
        unset,
        unset_prefixes,
    }
}

/// The environment of a `Command` run for the connection.
pub fn command_env(env: &ConnectionEnv, owner_env: &[(String, String)]) -> Vec<(String, String)> {
    let removed = |name: &str| {
        peroun_paths::is_nested_session_var(OsStr::new(name))
            || env.unset.iter().any(|u| same_name(u, name))
            || env.unset_prefixes.iter().any(|p| has_prefix(name, p))
            || env.set.iter().any(|(k, _)| same_name(k, name))
    };
    owner_env
        .iter()
        .filter(|(name, _)| !removed(name))
        .cloned()
        .chain(env.set.iter().cloned())
        .collect()
}

/// What the sign-in tab sets over Peroun's own environment.
pub fn tab_env(env: &ConnectionEnv) -> Vec<(String, String)> {
    env.set
        .iter()
        .cloned()
        .chain(env.unset.iter().map(|name| (name.clone(), String::new())))
        .collect()
}

fn check_folder(folder: &Path) -> Result<(), String> {
    let accounts = folder.parent().ok_or(WHY_NOT_OURS)?;
    private_dir(folder, accounts)
}

pub fn write_fixed_config(folder: &Path, spec: &AccountSpec) -> Result<(), String> {
    let Some(fixed) = spec.fixed_config else {
        return Ok(());
    };
    check_folder(folder)?;
    let path = folder.join(fixed.file);
    let before = read_config(&path)?.unwrap_or_default();
    write_private(&path, with_key(&before, &fixed).as_bytes())
        .map_err(|_| TEXT_UNSAFE.to_string())?;
    match read_config(&path)? {
        Some(back) if config_is_safe(&back, &fixed) => Ok(()),
        _ => Err(TEXT_UNSAFE.to_string()),
    }
}

/// The file read through one handle opened without following a link: `None` when missing.
fn read_config(path: &Path) -> Result<Option<String>, String> {
    let refused = || TEXT_UNSAFE.to_string();
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(nix::libc::O_NOFOLLOW);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let file = match options.open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(refused()),
    };
    let meta = file.metadata().map_err(|_| refused())?;
    if !meta.is_file() || is_link(&meta) || meta.len() > CONFIG_MAX {
        return Err(refused());
    }
    let mut text = String::new();
    file.take(CONFIG_MAX + 1)
        .read_to_string(&mut text)
        .map_err(|_| refused())?;
    if text.len() as u64 > CONFIG_MAX {
        return Err(refused());
    }
    Ok(Some(text))
}

fn is_header(line: &str) -> bool {
    line.trim_start().starts_with('[')
}

/// A key/value line's key as written, quotes kept.
fn key_of(line: &str) -> Option<&str> {
    let t = line.trim();
    if t.starts_with('#') || t.starts_with('[') {
        return None;
    }
    t.split_once('=').map(|(key, _)| key.trim())
}

fn value_of(line: &str) -> Option<&str> {
    key_of(line)?;
    line.split_once('=').map(|(_, value)| value.trim())
}

/// The key's line before the first header replaced where it stands, else put first.
fn with_key(text: &str, fixed: &FixedConfig) -> String {
    let line = format!("{} = \"{}\"", fixed.key, fixed.value);
    let mut lines: Vec<String> = text.split_inclusive('\n').map(str::to_string).collect();
    let header = lines
        .iter()
        .position(|l| is_header(l))
        .unwrap_or(lines.len());
    match lines[..header]
        .iter()
        .position(|l| key_of(l) == Some(fixed.key))
    {
        Some(at) => {
            let old = &lines[at];
            let end = &old[old.trim_end_matches(['\r', '\n']).len()..];
            lines[at] = format!("{line}{end}");
        }
        None => lines.insert(0, format!("{line}\n")),
    }
    lines.concat()
}

/// Whether a value opens an array or table it does not close on its line, so a later line that
/// starts with `[` would not be a header.
fn opens_value(value: &str) -> bool {
    let (mut depth, mut quote, mut escaped) = (0i32, None, false);
    for c in value.chars() {
        match quote {
            Some(q) => {
                if escaped {
                    escaped = false;
                } else if c == '\\' && q == '"' {
                    escaped = true;
                } else if c == q {
                    quote = None;
                }
            }
            None => match c {
                '"' | '\'' => quote = Some(c),
                '[' | '{' => depth += 1,
                ']' | '}' => depth -= 1,
                '#' => break,
                _ => {}
            },
        }
    }
    depth > 0 || quote.is_some()
}

/// Only the bare key before the first header decides the store, and nothing can override it.
fn config_is_safe(text: &str, fixed: &FixedConfig) -> bool {
    let want = format!("\"{}\"", fixed.value);
    let header = text.lines().position(is_header).unwrap_or(usize::MAX);
    let mut ours = 0;
    for (at, line) in text.lines().enumerate() {
        let root = at < header;
        let key = key_of(line);
        if root && key == Some(fixed.key) && value_of(line) == Some(want.as_str()) {
            ours += 1;
            continue;
        }
        let t = line.trim();
        let escaped =
            key.is_some_and(|k| k.contains('\\')) || (is_header(line) && t.contains('\\'));
        let profile = root && key.is_some_and(|k| k.trim_matches(['"', '\'']) == "profile");
        let multi_line = root
            && (t.contains("\"\"\"")
                || t.contains("'''")
                || value_of(line).is_some_and(opens_value));
        if t.contains(fixed.key) || escaped || profile || multi_line {
            return false;
        }
    }
    ours == 1
}

fn marked(folder: &Path) -> bool {
    fs::symlink_metadata(folder.join(CLEARING_MARKER)).is_ok()
}

/// Missing, or holding only the fixed file: a status run would write into it.
fn fresh(folder: &Path, spec: &AccountSpec) -> bool {
    let fixed = spec.fixed_config.map(|f| f.file);
    match fs::read_dir(folder) {
        Ok(entries) => entries
            .flatten()
            .all(|e| fixed.is_some_and(|f| e.file_name() == OsStr::new(f))),
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}

/// The folder checked and the fixed config written, before every run.
pub(crate) fn prepare(deps: &AgentAccountDeps<'_>) -> Result<(), String> {
    check_folder(deps.folder)?;
    write_fixed_config(deps.folder, deps.spec)
}

fn run(deps: &AgentAccountDeps<'_>, args: &[&str]) -> Option<(i32, String)> {
    let env = command_env(
        &connection_env(deps.folder, deps.spec, deps.owner_env),
        deps.owner_env,
    );
    let no_tab = |_: Option<&str>| Err(String::new());
    let run_deps = AccountDeps {
        program: deps.program,
        env: &env,
        open_url: &|_| {},
        consent: deps.consent,
        version: "",
        now: &Instant::now,
        open_tab: &no_tab,
    };
    account::run_answer(&run_deps, args, RUN_MS)
}

/// The signed-in answer, then the signed-out one, on lines with escapes and CR removed and
/// leading spaces trimmed.
pub fn read_answer(spec: &StatusProbe, code: i32, out: &str) -> AccountState {
    let text = account::strip_escapes(out);
    let lines: Vec<String> = text
        .split('\n')
        .map(|line| line.replace('\r', "").trim_start().to_string())
        .collect();
    let meets = |answer: &Answer| {
        answer.exit == code
            && answer
                .line
                .is_none_or(|want| lines.iter().any(|l| l.starts_with(want)))
    };
    if meets(&spec.signed_in) {
        AccountState::SignedIn
    } else if meets(&spec.signed_out) {
        AccountState::SignedOut
    } else {
        AccountState::Unknown
    }
}

/// A spec's companion: beside the row's found program first, then on `path`.
pub fn companion(
    _row: &AgentRow,
    program: &str,
    found: Option<&Path>,
    path: &OsStr,
) -> Option<PathBuf> {
    let extensions = if cfg!(windows) {
        windows_extensions(None)
    } else {
        vec![String::new()]
    };
    // Looked up in the folder itself: a search path would fail on a folder holding its separator.
    let beside = found
        .and_then(Path::parent)
        .filter(|dir| dir.is_absolute())
        .and_then(|dir| {
            extensions
                .iter()
                .map(|ext| dir.join(format!("{program}{ext}")))
                .find(|candidate| runnable(candidate))
        });
    beside.or_else(|| peroun_paths::find_program_as(&[program], path, &extensions))
}

#[cfg(unix)]
fn runnable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn runnable(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file())
}

fn with_message(state: AccountState, message: &str) -> AccountStatus {
    AccountStatus {
        message: Some(message.to_string()),
        ..AccountStatus::of(state)
    }
}

pub fn status_with(deps: &AgentAccountDeps<'_>) -> AccountStatus {
    if marked(deps.folder) {
        return with_message(AccountState::Unknown, TEXT_NOT_FINISHED);
    }
    if fresh(deps.folder, deps.spec) {
        return AccountStatus::of(AccountState::SignedOut);
    }
    if !deps.consented {
        return AccountStatus::of(AccountState::NotChecked);
    }
    if let Err(line) = prepare(deps) {
        return with_message(AccountState::Unknown, &line);
    }
    match run(deps, deps.spec.status.args) {
        Some((code, out)) => AccountStatus::of(read_answer(&deps.spec.status, code, &out)),
        None => AccountStatus::unknown(),
    }
}

/// The tab runs the program's sign-in in the owner's home, the connection's variables set and
/// each cleared name blanked over the environment the tab inherits.
pub fn sign_in_tab_spec(deps: &AgentAccountDeps<'_>) -> PtySpec {
    let _ = prepare(deps);
    let env = connection_env(deps.folder, deps.spec, deps.owner_env);
    let mut tab = command_env(&env, deps.owner_env);
    tab.extend(env.unset.iter().map(|name| (name.clone(), String::new())));
    PtySpec {
        program: deps.program.to_path_buf(),
        args: deps.spec.sign_in.iter().map(|a| a.to_string()).collect(),
        cwd: account::home_of(deps.owner_env).unwrap_or_else(std::env::temp_dir),
        env: tab,
        cols: 120,
        rows: 40,
    }
}

/// The connection a folder belongs to: its own name.
fn profile_of(folder: &Path) -> String {
    folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub fn sign_out_with(
    deps: &AgentAccountDeps<'_>,
    name: &str,
    live: &dyn Fn(&str) -> bool,
) -> AgentSignedOut {
    sign_out_allowing(deps, name, live, &|| Err(TEXT_NOT_ALLOWED.to_string()))
}

/// As `sign_out_with`; `allow` asks the program's first-run question, only when a run is next.
fn sign_out_allowing(
    deps: &AgentAccountDeps<'_>,
    name: &str,
    live: &dyn Fn(&str) -> bool,
    allow: &dyn Fn() -> Result<(), String>,
) -> AgentSignedOut {
    if live(&profile_of(deps.folder)) {
        return AgentSignedOut::refused(TEXT_SESSIONS.to_string());
    }
    let title = account::sign_out_title(name);
    if !deps.consent.confirm_run(&title, account::TEXT_SIGN_OUT) {
        return AgentSignedOut {
            supported: true,
            done: false,
            message: None,
        };
    }
    let allowed;
    let runs = matches!(deps.spec.sign_out, SignOut::Args(_)) && !fresh(deps.folder, deps.spec);
    let deps = if runs && !deps.consented {
        if let Err(line) = allow() {
            return AgentSignedOut::refused(line);
        }
        allowed = AgentAccountDeps {
            consented: true,
            ..*deps
        };
        &allowed
    } else {
        deps
    };
    match sign_out_now(deps, name) {
        Ok(()) => AgentSignedOut {
            supported: true,
            done: true,
            message: None,
        },
        Err(line) => AgentSignedOut::refused(line),
    }
}

fn sign_out_now(deps: &AgentAccountDeps<'_>, name: &str) -> Result<(), String> {
    let failed = |why: String| format!("Could not sign out of {name}: {why}");
    let args = match deps.spec.sign_out {
        SignOut::ClearFolder => return clear_folder(deps.folder).map_err(failed),
        SignOut::Args(args) => args,
    };
    if fresh(deps.folder, deps.spec) {
        return Ok(());
    }
    if !deps.consented {
        return Err(TEXT_NOT_ALLOWED.to_string());
    }
    prepare(deps).map_err(failed)?;
    match run(deps, args) {
        Some((0, _)) => Ok(()),
        Some((code, _)) => Err(failed(format!("the sign-out ended with code {code}"))),
        None => Err(failed("the agent program did not answer".to_string())),
    }
}

/// Removes every entry of the folder for good behind a marker, so a partial clear is never
/// read as a state; the marker goes last.
fn clear_folder(folder: &Path) -> Result<(), String> {
    match fs::symlink_metadata(folder) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.to_string()),
        Ok(meta) if !meta.is_dir() || is_link(&meta) => return Err(WHY_NOT_OURS.to_string()),
        Ok(_) => {}
    }
    let marker = folder.join(CLEARING_MARKER);
    write_private(&marker, b"").map_err(|e| e.to_string())?;
    let mut left = None;
    for entry in fs::read_dir(folder).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        if entry.file_name() == OsStr::new(CLEARING_MARKER) {
            continue;
        }
        if let Err(e) = remove_for_good(&entry.path()) {
            let shown = entry.file_name().to_string_lossy().into_owned();
            left.get_or_insert(format!("{shown} could not be removed ({e})"));
        }
    }
    if let Some(why) = left {
        return Err(why);
    }
    fs::remove_file(&marker).map_err(|e| e.to_string())
}

/// A link goes as the link, a folder with everything in it; nothing outside is followed.
fn remove_for_good(path: &Path) -> std::io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if is_link(&meta) {
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
            if meta.file_attributes() & FILE_ATTRIBUTE_DIRECTORY != 0 {
                return fs::remove_dir(path);
            }
        }
        return fs::remove_file(path);
    }
    if meta.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

fn real_dir(folder: &Path) -> bool {
    fs::symlink_metadata(folder).is_ok_and(|m| m.is_dir() && !is_link(&m))
}

/// Asks, signs the connection out, removes its record, then its folder for good. A session on
/// it, before or while the record is away, keeps both.
pub fn delete_with(
    store: &ProfileStore,
    id: &str,
    deps: Option<&AgentAccountDeps<'_>>,
    consent: &dyn EditConsent,
    live: &dyn Fn(&str) -> bool,
) -> Result<bool, String> {
    delete_because(store, id, deps, consent, live, None)
}

/// As `delete_with`; `why` says why there are no `deps` when the program was found.
pub(crate) fn delete_because(
    store: &ProfileStore,
    id: &str,
    deps: Option<&AgentAccountDeps<'_>>,
    consent: &dyn EditConsent,
    live: &dyn Fn(&str) -> bool,
    why: Option<&str>,
) -> Result<bool, String> {
    let profile = store.profile(id)?;
    let ProfileKind::AgentAccount { agent } = &profile.kind else {
        return Err(TEXT_NOT_AGENT.to_string());
    };
    let name = profile.name.clone();
    if live(id) {
        return Err(TEXT_SESSIONS.to_string());
    }
    if !consent.confirm_delete(&name, None) {
        return Ok(false);
    }
    let folder = store.account_dir(id).ok_or(WHY_NOT_OURS)?;
    let here = peroun_agents::table::row(agent)
        .and_then(|row| peroun_agents::table::account_on(row, this_os()))
        .is_some();
    let why = match why {
        _ if !here => WHY_NOT_HERE,
        Some(why) => why,
        None => account::WHY_NO_PROGRAM,
    };
    let anyway = |why| account::confirm_anyway_then(consent, &name, why, account::FOR_GOOD_ANYWAY);
    match deps {
        None if !anyway(why) => return Ok(false),
        None => {}
        Some(deps) if real_dir(deps.folder) => sign_out_now(deps, &name)?,
        Some(deps) => {
            let left = fs::symlink_metadata(deps.folder).is_ok();
            let args = matches!(deps.spec.sign_out, SignOut::Args(_));
            if left && args && !anyway(WHY_NOT_OURS) {
                return Ok(false);
            }
        }
    }
    let (at, record) = store.take(id)?;
    if live(id) {
        store.put_back(at, record)?;
        return Err(TEXT_SESSIONS.to_string());
    }
    if account::own_entry(&folder)
        && let Err(e) = remove_for_good(&folder)
    {
        store.put_back(at, record)?;
        return Err(format!("Could not remove the folder of {name}: {e}"));
    }
    Ok(true)
}

const TEXT_STARTING: &str = "Peroun is still starting";
const TEXT_NO_PROGRAM: &str = "The agent program was not found";

/// What a command finds for a connection: its row's spec here, its folder, the program it runs
/// and whether that program may run unasked.
struct Parts {
    spec: &'static AccountSpec,
    folder: PathBuf,
    program: Option<PathBuf>,
    consented: bool,
}

impl Parts {
    fn deps<'a>(
        &'a self,
        program: &'a Path,
        consent: &'a dyn EditConsent,
        trash: &'a dyn Trash,
    ) -> AgentAccountDeps<'a> {
        AgentAccountDeps {
            program,
            folder: &self.folder,
            spec: self.spec,
            owner_env: account::owner_env(),
            consent,
            trash,
            consented: self.consented,
        }
    }
}

/// `ask` puts the program's first-run question when it is not consented yet.
fn parts(app: &AppHandle, connection: &str, agent: &str, ask: bool) -> Result<Parts, String> {
    use super::settings::{login_path, pathext};
    use peroun_agents::resolve::{Resolved, resolve};
    let row = peroun_agents::table::row(agent).ok_or(TEXT_NOT_HERE)?;
    let spec = peroun_agents::table::account_on(row, this_os()).ok_or(TEXT_NOT_HERE)?;
    let store = app.try_state::<ProfileStore>().ok_or(TEXT_STARTING)?;
    let (_, folder) = store.agent_account(connection)?;
    let agents = app.try_state::<super::AgentsState>().ok_or(TEXT_STARTING)?;
    let path = login_path(false);
    let settings = agents
        .settings
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let found = match resolve(&settings, row.id, &path, pathext()) {
        Resolved::Ready(launch) | Resolved::NeedsConsent(launch) => Some(launch.program),
        _ => None,
    };
    let program = match spec.program {
        Some(name) => companion(row, name, found.as_deref(), &path),
        None => found,
    };
    let mut consented = program.as_deref().is_some_and(|p| settings.is_consented(p));
    drop(settings);
    if let Some(program) = program.as_ref().filter(|_| ask && !consented) {
        allow(app, agent, program)?;
        consented = true;
    }
    Ok(Parts {
        spec,
        folder,
        program,
        consented,
    })
}

/// The program's first-run question for its resolved path.
fn allow(app: &AppHandle, agent: &str, program: &Path) -> Result<(), String> {
    let row = peroun_agents::table::row(agent).ok_or(TEXT_NOT_HERE)?;
    let spec = peroun_agents::table::account_on(row, this_os()).ok_or(TEXT_NOT_HERE)?;
    let agents = app.try_state::<super::AgentsState>().ok_or(TEXT_STARTING)?;
    let launch = peroun_agents::resolve::Launch {
        agent_id: row.id.to_string(),
        name: spec
            .program
            .map_or_else(|| peroun_agents::table::command(row), str::to_string),
        program: program.to_path_buf(),
        args: Vec::new(),
    };
    let consent = super::consent::NativeConsent::new(app.clone());
    super::settings::ensure_consent(&agents, &launch, &consent)
}

/// Whether a session still open runs on the connection `profile`.
fn live_in(app: &AppHandle) -> impl Fn(&str) -> bool + '_ {
    move |profile: &str| {
        app.try_state::<crate::agent::commands::AgentState>()
            .is_some_and(|state| {
                state
                    .host()
                    .list()
                    .iter()
                    .any(|s| s.profile_id.as_deref() == Some(profile) && s.state != "closed")
            })
    }
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())?
}

/// `account_auth_status` for a connection of `agent`.
pub(crate) async fn auth_status(
    app: AppHandle,
    connection: String,
    agent: String,
    _during: Option<bool>,
    check: Option<bool>,
) -> Result<AccountStatus, String> {
    blocking(move || {
        let parts = parts(&app, &connection, &agent, check == Some(true))?;
        let Some(program) = parts.program.as_deref() else {
            if fresh(&parts.folder, parts.spec) && !marked(&parts.folder) {
                return Ok(AccountStatus::of(AccountState::SignedOut));
            }
            return Ok(with_message(AccountState::Unknown, TEXT_NO_PROGRAM));
        };
        let consent = crate::editor::consent::NativeConsent(app.clone());
        Ok(status_with(&parts.deps(
            program,
            &consent,
            &peroun_edit::files::SystemTrash,
        )))
    })
    .await
}

/// `account_sign_in_terminal` for a connection of `agent`.
pub(crate) async fn sign_in_terminal(
    app: AppHandle,
    connection: String,
    agent: String,
) -> Result<TerminalOpened, String> {
    blocking(move || {
        let parts = parts(&app, &connection, &agent, true)?;
        let program = parts.program.as_deref().ok_or(TEXT_NO_PROGRAM)?;
        let state = app.try_state::<crate::AppState>().ok_or(TEXT_STARTING)?;
        let consent = crate::editor::consent::NativeConsent(app.clone());
        let deps = parts.deps(program, &consent, &peroun_edit::files::SystemTrash);
        account::agent_sign_in_terminal_with(
            &deps,
            state.ptys(),
            account::sign_in_tabs(),
            &connection,
        )
    })
    .await
}

/// `account_sign_out` for a connection of `agent`.
pub(crate) async fn sign_out(
    app: AppHandle,
    connection: String,
    agent: String,
) -> Result<SignedOut, String> {
    blocking(move || {
        let row = peroun_agents::table::row(&agent).ok_or(TEXT_NOT_HERE)?;
        let runs = row
            .account
            .is_some_and(|spec| matches!(spec.sign_out, SignOut::Args(_)));
        let parts = parts(&app, &connection, &agent, false)?;
        let program = match (&parts.program, runs) {
            (Some(program), _) => program.clone(),
            (None, false) => PathBuf::new(),
            (None, true) => return Err(TEXT_NO_PROGRAM.to_string()),
        };
        let store = app.try_state::<ProfileStore>().ok_or(TEXT_STARTING)?;
        let name = store.profile(&connection)?.name;
        let state = app.try_state::<crate::AppState>().ok_or(TEXT_STARTING)?;
        let consent = crate::editor::consent::NativeConsent(app.clone());
        let deps = parts.deps(&program, &consent, &peroun_edit::files::SystemTrash);
        let live = live_in(&app);
        account::end_agent_tab(state.ptys(), account::sign_in_tabs(), &connection);
        sign_out_allowing(&deps, &name, &live, &|| allow(&app, &agent, &program)).answer()
    })
    .await
}

/// `delete_account` for a connection of `agent`: off its systems, or with no program that may
/// run, it asks the second question and removes the connection with no run.
pub(crate) async fn delete(app: AppHandle, id: String, agent: String) -> Result<bool, String> {
    blocking(move || {
        let store = app.try_state::<ProfileStore>().ok_or(TEXT_STARTING)?;
        let state = app.try_state::<crate::AppState>().ok_or(TEXT_STARTING)?;
        let consent = account::DeleteConsent(crate::editor::consent::NativeConsent(app.clone()));
        let live = live_in(&app);
        let parts = parts(&app, &id, &agent, false).ok();
        let clears = parts
            .as_ref()
            .is_some_and(|p| matches!(p.spec.sign_out, SignOut::ClearFolder));
        let program = parts.as_ref().and_then(|p| match (&p.program, clears) {
            (Some(program), _) if p.consented => Some(program.clone()),
            (_, true) => Some(PathBuf::new()),
            _ => None,
        });
        let why = parts
            .as_ref()
            .filter(|p| p.program.is_some() && program.is_none())
            .map(|_| WHY_NOT_ALLOWED);
        let deps = parts
            .as_ref()
            .zip(program.as_deref())
            .map(|(p, program)| p.deps(program, &consent, &peroun_edit::files::SystemTrash));
        account::end_agent_tab(state.ptys(), account::sign_in_tabs(), &id);
        delete_because(&store, &id, deps.as_ref(), &consent, &live, why)
    })
    .await
}

#[cfg(test)]
mod config_checks {
    use super::*;

    const FIXED: FixedConfig = FixedConfig {
        file: "config.toml",
        key: "fake_store",
        value: "file",
    };

    #[test]
    fn a_root_value_left_open_is_refused() {
        let safe =
            "fake_store = \"file\"\nx = [1, [2]] # [\nname = \"[x\"\n[section]\nprofile = \"y\"\n";
        assert!(config_is_safe(safe, &FIXED));
        for text in [
            "fake_store = \"file\"\nx = [\n[1],\n]\nprofile = \"other\"\n",
            "fake_store = \"file\"\nx = [\r\n[1],\r\n]\r\n",
            "fake_store = \"file\"\nx = { a = [\n",
            "fake_store = \"file\"\nx = \"open\n",
        ] {
            assert!(!config_is_safe(text, &FIXED), "{text:?}");
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn the_companion_is_found_beside_a_folder_holding_the_path_separator() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("fake:bin");
        fs::create_dir_all(&dir).unwrap();
        let write = |name: &str| {
            let file = dir.join(name);
            fs::write(&file, "#!/bin/sh\n").unwrap();
            fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
            file
        };
        let row_program = write("fake-row");
        let near = write("fake-companion");
        let row = peroun_agents::table::row("codex-acp").unwrap();
        let got = companion(row, "fake-companion", Some(&row_program), OsStr::new(""));
        assert_eq!(got, Some(near));
    }

    #[derive(Default)]
    struct Asked(std::sync::Mutex<Vec<String>>);

    impl EditConsent for Asked {
        fn confirm_delete(&self, _: &str, _: Option<(u32, bool)>) -> bool {
            true
        }
        fn confirm_discard(&self, _: &[String], _: &[String], _: bool) -> bool {
            true
        }
        fn confirm_run(&self, _: &str, text: &str) -> bool {
            self.0.lock().unwrap().push(text.to_string());
            true
        }
    }

    struct NoTrash;

    impl Trash for NoTrash {
        fn delete(&self, _: &Path) -> Result<(), peroun_edit::files::FileError> {
            panic!("never the Trash")
        }
    }

    const ID: &str = "conn-fake-codex";

    fn saved(tmp: &tempfile::TempDir) -> (ProfileStore, PathBuf) {
        let store = ProfileStore::new(
            &tmp.path().join("profiles.json"),
            Box::new(peroun_secrets::MemoryStore::new()),
        );
        let profile = crate::profiles::Profile {
            id: ID.into(),
            name: "Fake codex".into(),
            kind: ProfileKind::AgentAccount {
                agent: "codex-acp".into(),
            },
            models: None,
            default_model: None,
            has_secret: false,
        };
        store.save(profile, None).unwrap();
        let (_, folder) = store.agent_account(ID).unwrap();
        (store, folder)
    }

    #[test]
    fn the_second_question_says_the_folder_goes_for_good() {
        let tmp = tempfile::tempdir().unwrap();
        let (store, folder) = saved(&tmp);
        let asked = Asked::default();
        let why = Some(WHY_NOT_ALLOWED);
        assert_eq!(
            delete_because(&store, ID, None, &asked, &|_| false, why),
            Ok(true)
        );
        let texts = asked.0.lock().unwrap().clone();
        assert_eq!(texts.len(), 1, "{texts:?}");
        assert!(texts[0].contains(WHY_NOT_ALLOWED), "{}", texts[0]);
        assert!(texts[0].ends_with(account::FOR_GOOD_ANYWAY), "{}", texts[0]);
        assert!(!texts[0].contains("Trash"), "{}", texts[0]);
        assert!(fs::symlink_metadata(&folder).is_err(), "removed for good");

        let default = Asked::default();
        assert!(account::confirm_anyway(&default, "Fake", "fake reason"));
        assert!(default.0.lock().unwrap()[0].ends_with("to the Trash anyway?"));
    }

    #[test]
    fn a_folder_that_cannot_be_removed_keeps_the_connection() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let (store, folder) = saved(&tmp);
        let locked = folder.join("locked");
        fs::create_dir(&locked).unwrap();
        fs::write(locked.join("auth.json"), "{\"fake\":\"FAKE_0000\"}").unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o500)).unwrap();
        let removable = fs::remove_file(locked.join("auth.json")).is_ok();
        let answer = delete_with(&store, ID, None, &Asked::default(), &|_| false);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o700)).unwrap();
        if removable {
            return;
        }
        assert!(answer.is_err(), "{answer:?}");
        assert!(store.profile(ID).is_ok(), "the record is put back");
    }

    fn sign_out_of(folder: &Path, allow: &dyn Fn() -> Result<(), String>) -> AgentSignedOut {
        let row = peroun_agents::table::row("codex-acp").unwrap();
        let deps = AgentAccountDeps {
            program: Path::new("/nonexistent/fake-codex"),
            folder,
            spec: peroun_agents::table::account_on(row, this_os()).unwrap(),
            owner_env: &[],
            consent: &Asked::default(),
            trash: &NoTrash,
            consented: false,
        };
        sign_out_allowing(&deps, "Fake codex", &|_| false, allow)
    }

    #[test]
    fn the_first_run_question_comes_only_before_a_run() {
        let tmp = tempfile::tempdir().unwrap();
        let (_store, folder) = saved(&tmp);
        let asked = std::sync::atomic::AtomicUsize::new(0);
        let allow = || {
            asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Err("fake refusal".to_string())
        };
        assert!(
            sign_out_of(&folder, &allow).done,
            "a fresh folder needs no run"
        );
        assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 0);

        fs::write(folder.join("auth.json"), "{\"fake\":\"FAKE_0000\"}").unwrap();
        let refused = sign_out_of(&folder, &allow);
        assert_eq!(refused.message.as_deref(), Some("fake refusal"));
        assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 1);
    }
}
