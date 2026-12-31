use peroun_index::{ListQuery, SearchHit, SessionRow, Store, TranscriptItem, read_transcript};

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use peroun_git::{WorktreeRequest, WorktreeRule};
use peroun_paths::Env;

use crate::links::{
    OpenAction, PathRefusal, RealFs, ResolvedPaths, anchored, entry_facts, is_inside, open_action,
    resolve_inside_with,
};
use crate::pty::{Emit, PtyInfo, Runs, resume_spec};
use crate::state::{AppState, IndexStatus};

pub fn list_sessions(s: &AppState, q: ListQuery) -> Result<Vec<SessionRow>, String> {
    s.with_store(|st| st.list(&q))
}

pub fn search_sessions(s: &AppState, text: String, limit: u32) -> Result<Vec<SearchHit>, String> {
    s.with_store(|st| st.search(&text, limit))
}

pub fn session_children(s: &AppState, id: String) -> Result<Vec<SessionRow>, String> {
    s.with_store(|st| st.children(&id))
}

pub fn index_status(s: &AppState) -> IndexStatus {
    let mut status = s.status();
    match s.with_store(Store::count_sessions) {
        Ok(n) => status.sessions = n,
        Err(e) => status.last_error = Some(format!("could not count sessions: {e}")),
    }
    status
}

/// The answer for a session known only from its agent's own list, which has no transcript here.
pub const LISTED_SESSION: &str = "listed session";

pub fn get_transcript(s: &AppState, id: String) -> Result<Vec<TranscriptItem>, String> {
    let meta = s
        .with_store(|st| st.get(&id))?
        .ok_or_else(|| format!("unknown session {id}"))?;
    if meta.file.to_str().is_some_and(|f| f.starts_with("listed:")) {
        return Err(LISTED_SESSION.to_string());
    }
    read_transcript(&meta.file).map_err(|e| format!("could not read {}: {e}", meta.file.display()))
}

const RESUME_PARENT: &str = "Resume the parent session";
const RESUME_NO_CONNECTION: &str =
    "This session's connection is gone, so it cannot be resumed here";

fn claude_not_found(env: &Env) -> String {
    let mut places: Vec<String> = env.path.iter().map(|p| p.display().to_string()).collect();
    places.push(env.home.join(".local").join("bin").display().to_string());
    crate::agent::agent_not_found_in(&places)
}

pub fn pty_open_resume(
    s: &AppState,
    session_id: String,
    cols: u16,
    rows: u16,
    emit: Emit,
    config_dir_for: &dyn Fn(&str) -> Option<PathBuf>,
) -> Result<String, String> {
    let meta = s
        .with_store(|st| st.get(&session_id))?
        .ok_or_else(|| format!("unknown session {session_id}"))?;
    if meta.parent_id.is_some() {
        return Err(RESUME_PARENT.to_string());
    }
    let connection = s.connection_of(&meta.file);
    let config_dir = config_dir_for(&connection);
    if config_dir.is_none() && connection != peroun_index::OWN_CONNECTION {
        return Err(RESUME_NO_CONNECTION.to_string());
    }
    let env = Env::current();
    let claude = peroun_paths::find_claude(&env).ok_or_else(|| claude_not_found(&env))?;
    let mut spec = resume_spec(&claude, &meta, &env.home, cols, rows)
        .map_err(|_| "This session id cannot be resumed".to_string())?;
    spec.env.extend(resume_env(config_dir.as_deref()));
    s.ptys()
        .open_session(&session_id, spec, emit, Runs::Agent)
        .map_err(|e| format!("could not start {}: {e}", claude.display()))
}

// An account session's tab runs on the account's own folders, never on the owner's variables.
fn resume_env(config_dir: Option<&Path>) -> Vec<(String, String)> {
    config_dir
        .map(crate::agents::account::tab_env)
        .unwrap_or_default()
}

pub fn pty_write(s: &AppState, id: &str, data_base64: &str) -> Result<(), String> {
    s.ptys().write(id, data_base64)
}

pub fn pty_resize(s: &AppState, id: &str, cols: u16, rows: u16) -> Result<(), String> {
    s.ptys().resize(id, cols, rows)
}

pub fn pty_list(s: &AppState) -> Vec<PtyInfo> {
    s.ptys().list()
}

pub fn pty_close(s: &AppState, id: &str) {
    s.ptys().close(id);
}

pub fn session_parent(s: &AppState, id: String) -> Result<Option<String>, String> {
    let meta = s.with_store(|st| st.get(&id))?;
    Ok(meta.and_then(|m| m.parent_id))
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleInfo {
    pub requires_ticket: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct WorktreeInfo {
    pub path: String,
    pub branch: String,
}

pub fn known_repos(s: &AppState) -> Result<Vec<String>, String> {
    s.with_store(Store::project_cwds)
}

pub fn temp_roots() -> Vec<PathBuf> {
    #[cfg(unix)]
    let system = ["/tmp", "/private/tmp", "/private/var/folders"].map(PathBuf::from);
    #[cfg(not(unix))]
    let system: [PathBuf; 0] = [];
    let mut roots = vec![std::env::temp_dir()];
    roots.extend(system);
    roots
}

fn under_any(path: &Path, roots: &[PathBuf]) -> bool {
    roots.iter().any(|r| path.starts_with(r))
}

pub fn usable_repos(candidates: &[String], temp_roots: &[PathBuf]) -> Vec<String> {
    let canon: Vec<PathBuf> = temp_roots
        .iter()
        .filter_map(|r| std::fs::canonicalize(r).ok())
        .collect();
    candidates
        .iter()
        .filter(|c| {
            let path = Path::new(c.as_str());
            let Ok(real) = std::fs::canonicalize(path) else {
                return false;
            };
            real.is_dir() && !under_any(path, temp_roots) && !under_any(&real, &canon)
        })
        .cloned()
        .collect()
}

fn plain_path(path: PathBuf) -> PathBuf {
    crate::viewer::read::plain_path(path)
}

pub fn check_dir(dir: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(dir);
    if !path.is_absolute() {
        return Err(format!("{dir} is not an absolute path"));
    }
    std::fs::canonicalize(&path)
        .map(plain_path)
        .ok()
        .filter(|p| p.is_dir())
        .ok_or_else(|| format!("{dir} is not an existing directory"))
}

fn check_repo(repo: &str) -> Result<PathBuf, String> {
    let path = check_dir(repo)?;
    let mut git = Command::new("git");
    peroun_paths::shell::use_programs_path(&mut git, std::time::Duration::ZERO);
    let inside = git
        .arg("-C")
        .arg(&path)
        .args(["rev-parse", "--is-inside-work-tree"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("could not run git: {e}"))?;
    if inside.status.success() && inside.stdout.starts_with(b"true") {
        Ok(path)
    } else {
        Err(format!("{repo} is not a git work tree"))
    }
}

fn resolved_rule(path: &Path, rules: &[WorktreeRule]) -> WorktreeRule {
    let resolved: Vec<WorktreeRule> = rules
        .iter()
        .map(|r| WorktreeRule {
            path_prefix: std::fs::canonicalize(&r.path_prefix)
                .map(plain_path)
                .unwrap_or_else(|_| r.path_prefix.clone()),
            ..r.clone()
        })
        .collect();
    peroun_git::rule_for(path, &resolved)
}

pub fn worktree_rule(repo: &str, rules: &[WorktreeRule]) -> Result<Option<RuleInfo>, String> {
    let path = check_repo(repo)?;
    let rule = resolved_rule(&path, rules);
    Ok((rule != peroun_git::default_rule()).then_some(RuleInfo {
        requires_ticket: rule.requires_ticket,
    }))
}

pub fn worktree_create(
    repo: &str,
    description: &str,
    ticket: Option<&str>,
    rules: &[WorktreeRule],
) -> Result<WorktreeInfo, String> {
    let path = check_repo(repo)?;
    let slug = peroun_git::slugify(description);
    if slug.is_empty() {
        return Err("describe the work in a few words".to_string());
    }
    let ticket = ticket.map(str::trim).filter(|t| !t.is_empty());
    let request = WorktreeRequest {
        repo: path.clone(),
        slug,
        ticket: ticket.map(str::to_string),
    };
    let made = peroun_git::create(&request, &resolved_rule(&path, rules))?;
    Ok(WorktreeInfo {
        path: made.path.to_string_lossy().into_owned(),
        branch: made.branch,
    })
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// `path` as the UI should show it, when `cwd` is a live session's folder and the path exists
/// inside it, or, given absolute or from the home folder (`~/`), inside any `known` folder. Only
/// paths returned here can be opened or revealed later.
pub fn resolve_path<'a>(
    links: &ResolvedPaths,
    session_cwds: impl IntoIterator<Item = &'a str>,
    known: &[PathBuf],
    home: Option<&Path>,
    cwd: &str,
    path: &str,
) -> Result<Option<String>, String> {
    let root = Path::new(cwd);
    if !root.is_absolute()
        || !session_cwds
            .into_iter()
            .any(|c| same_dir(Path::new(c), root))
    {
        return Err("not a session folder".to_string());
    }
    let from_home = path.strip_prefix("~/").or_else(|| path.strip_prefix("~\\"));
    let candidate = match (from_home, home) {
        (Some(rest), Some(home)) if home.is_absolute() => home.join(rest),
        (Some(_), _) => return Ok(None),
        (None, _) => PathBuf::from(path),
    };
    let mut roots = vec![root.to_path_buf()];
    if anchored(&candidate) {
        roots.extend(known.iter().cloned());
    }
    let Some(candidate) = candidate.to_str() else {
        return Ok(None);
    };
    let Some(real) = resolve_inside_with(&RealFs, &roots, candidate) else {
        return Ok(None);
    };
    let Some(root_real) = roots
        .iter()
        .filter_map(|r| std::fs::canonicalize(r).ok())
        .find(|r| is_inside(&real, r))
    else {
        return Ok(None);
    };
    let Some(shown) = plain_path(real).to_str().map(str::to_string) else {
        return Ok(None);
    };
    links.remember(shown.clone(), root_real);
    Ok(Some(shown))
}

fn checked(links: &ResolvedPaths, path: &str) -> Result<(PathBuf, std::fs::Metadata), String> {
    let real = links.check(path).map_err(|e| e.to_string())?;
    let meta = std::fs::metadata(&real).map_err(|_| PathRefusal::NotFound.to_string())?;
    Ok((plain_path(real), meta))
}

pub fn open_path(links: &ResolvedPaths, path: &str) -> Result<(), String> {
    let (real, meta) = checked(links, path)?;
    match open_action(&real, entry_facts(&real, &meta)) {
        OpenAction::Open => tauri_plugin_opener::open_path(&real, None::<&str>)
            .map_err(|_| "could not open the file".to_string()),
        OpenAction::Reveal => reveal(&real),
    }
}

pub fn reveal_path(links: &ResolvedPaths, path: &str) -> Result<(), String> {
    let (real, _) = checked(links, path)?;
    reveal(&real)
}

fn reveal(path: &Path) -> Result<(), String> {
    tauri_plugin_opener::reveal_item_in_dir(path)
        .map_err(|_| "could not show the item in its folder".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;

    use crate::pty::PtyEvent;

    const MAIN: &str = "sess-main";

    fn line(id: &str, text: &str) -> String {
        format!(
            "{{\"type\":\"user\",\"sessionId\":\"{id}\",\"timestamp\":\"2026-03-01T10:00:00.000Z\",\
             \"cwd\":\"/tmp/proj\",\"message\":{{\"role\":\"user\",\"content\":\"{text}\"}}}}\n"
        )
    }

    // One main session and one of its subagents, indexed.
    fn indexed() -> (tempfile::TempDir, AppState) {
        let tmp = tempfile::tempdir().unwrap();
        let project = tmp.path().join("projects").join("-tmp-proj");
        let subagents = project.join(MAIN).join("subagents");
        std::fs::create_dir_all(&subagents).unwrap();
        std::fs::write(
            project.join(format!("{MAIN}.jsonl")),
            line(MAIN, "first ask"),
        )
        .unwrap();
        std::fs::write(subagents.join("agent-a.jsonl"), line(MAIN, "helper ask")).unwrap();
        let roots = [("inherit".to_string(), tmp.path().join("projects"))];
        let state = AppState::new(&tmp.path().join("index.db"), &roots).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        state.start_background(move |r| {
            let _ = tx.send(r);
        });
        rx.recv_timeout(Duration::from_secs(20)).unwrap();
        (tmp, state)
    }

    fn sub_id() -> String {
        format!("{MAIN}/subagents/agent-a")
    }

    #[test]
    fn transcripts_and_parents_come_from_the_index() {
        let (_tmp, state) = indexed();
        let items = get_transcript(&state, MAIN.into()).unwrap();
        assert!(
            matches!(items.as_slice(), [TranscriptItem::User { text, .. }] if text == "first ask"),
            "{items:?}"
        );
        assert_eq!(
            get_transcript(&state, "sess-none".into()).unwrap_err(),
            "unknown session sess-none"
        );

        assert_eq!(session_parent(&state, sub_id()).unwrap(), Some(MAIN.into()));
        assert_eq!(session_parent(&state, MAIN.into()).unwrap(), None);
        assert_eq!(session_parent(&state, "sess-none".into()).unwrap(), None);
    }

    #[test]
    fn only_known_main_sessions_can_be_resumed() {
        let (_tmp, state) = indexed();
        let emit: Emit = Arc::new(|_| {});
        let err = pty_open_resume(
            &state,
            "sess-none".into(),
            80,
            24,
            Arc::clone(&emit),
            &|_| None,
        );
        assert_eq!(err.unwrap_err(), "unknown session sess-none");
        let err = pty_open_resume(&state, sub_id(), 80, 24, emit, &|_| None);
        assert_eq!(err.unwrap_err(), RESUME_PARENT);
        assert!(pty_list(&state).is_empty());
    }

    #[test]
    fn an_account_session_without_its_folder_is_not_resumed() {
        let tmp = tempfile::tempdir().unwrap();
        let account = tmp.path().join("accounts").join("acct-fake-1");
        let project = account.join("projects").join("-tmp-proj");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::create_dir_all(tmp.path().join("projects")).unwrap();
        std::fs::write(project.join("sess-acct.jsonl"), line("sess-acct", "ask")).unwrap();
        let roots = [
            ("inherit".to_string(), tmp.path().join("projects")),
            ("acct-fake-1".to_string(), account.join("projects")),
        ];
        let state = AppState::new(&tmp.path().join("index.db"), &roots).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        state.start_background(move |r| {
            let _ = tx.send(r);
        });
        rx.recv_timeout(Duration::from_secs(20)).unwrap();
        let emit: Emit = Arc::new(|_| {});
        let err = pty_open_resume(&state, "sess-acct".into(), 80, 24, emit, &|_| None);
        assert_eq!(err.unwrap_err(), RESUME_NO_CONNECTION);
        assert!(pty_list(&state).is_empty());
    }

    #[test]
    fn an_account_session_tab_takes_none_of_the_owners_variables() {
        let folder = Path::new("/fake/app/accounts/acct-fake-1");
        let env = resume_env(Some(folder));
        let value = |name: &str| {
            env.iter()
                .rev()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.as_str())
        };
        for name in [
            "ANTHROPIC_API_KEY",
            "ANTHROPIC_AUTH_TOKEN",
            "ANTHROPIC_BASE_URL",
            "CLAUDE_CODE_USE_BEDROCK",
            "CLAUDE_CODE_OAUTH_TOKEN",
            "ANTHROPIC_BEDROCK_BASE_URL",
        ] {
            assert_eq!(value(name), Some(""), "{name}");
        }
        let shown = folder.to_string_lossy();
        assert_eq!(value("CLAUDE_CONFIG_DIR"), Some(shown.as_ref()));
        assert_eq!(
            value("CLAUDE_SECURESTORAGE_CONFIG_DIR"),
            Some(shown.as_ref())
        );
        assert!(
            resume_env(None).is_empty(),
            "the owner's sessions keep theirs"
        );
    }

    #[test]
    fn a_missing_agent_names_every_place_searched() {
        let mut env = Env::current();
        env.home = PathBuf::from("/fake/home");
        env.path = vec![PathBuf::from("/fake/one"), PathBuf::from("/fake/two")];
        let local = Path::new("/fake/home").join(".local").join("bin");
        assert_eq!(
            claude_not_found(&env),
            crate::agent::agent_not_found_in(&[
                Path::new("/fake/one").display().to_string(),
                Path::new("/fake/two").display().to_string(),
                local.display().to_string(),
            ])
        );
    }

    fn fake_terminal() -> peroun_pty::PtySpec {
        let path = std::env::var_os("PATH").unwrap();
        let node = std::env::split_paths(&path)
            .map(|d| d.join(if cfg!(windows) { "node.exe" } else { "node" }))
            .find(|c| c.is_file())
            .expect("node not found on PATH");
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake-terminal.mjs");
        peroun_pty::PtySpec {
            program: node,
            args: vec![script.to_string_lossy().into_owned()],
            cwd: std::env::temp_dir(),
            env: Vec::new(),
            cols: 80,
            rows: 24,
        }
    }

    fn wait_text(out: &Mutex<Vec<u8>>, needle: &str) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let text = String::from_utf8_lossy(&out.lock().unwrap()).into_owned();
            if text.contains(needle) {
                return;
            }
            assert!(Instant::now() < deadline, "{needle:?} never came: {text:?}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn terminal_commands_reach_the_state_hub() {
        let (_tmp, state) = indexed();
        let out = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&out);
        let emit: Emit = Arc::new(move |event| {
            if let PtyEvent::Data { data_base64, .. } = event {
                sink.lock()
                    .unwrap()
                    .extend(STANDARD.decode(data_base64).unwrap());
            }
        });
        let id = state
            .ptys()
            .open_session(MAIN, fake_terminal(), emit, Runs::Agent)
            .unwrap();
        pty_resize(&state, &id, 100, 30).unwrap();
        wait_text(&out, "ready");
        pty_write(&state, &id, &STANDARD.encode("via-state\r")).unwrap();
        wait_text(&out, "VIA-STATE");

        let listed = pty_list(&state);
        assert_eq!(listed.len(), 1);
        assert_eq!(
            (listed[0].id.as_str(), listed[0].session_id.as_str()),
            (id.as_str(), MAIN)
        );
        pty_close(&state, &id);
        assert!(pty_list(&state).is_empty());
        assert_eq!(
            pty_resize(&state, &id, 80, 24).unwrap_err(),
            format!("unknown terminal {id}")
        );

        state
            .ptys()
            .open_session(MAIN, fake_terminal(), Arc::new(|_| {}), Runs::Agent)
            .unwrap();
        state.close_terminals();
        assert!(pty_list(&state).is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn link_keys_and_tab_paths_share_one_form() {
        use crate::viewer::read::display_path;
        for (canonical, plain) in [
            (
                r"\\?\UNC\fake-host\fake-share\a.txt",
                r"\\fake-host\fake-share\a.txt",
            ),
            (r"\\?\C:\fake\a.txt", r"C:\fake\a.txt"),
        ] {
            let canonical = PathBuf::from(canonical);
            assert_eq!(plain_path(canonical.clone()), PathBuf::from(plain));
            assert_eq!(display_path(&canonical), plain);
        }
    }

    #[test]
    fn only_resolved_paths_that_still_exist_are_checked() {
        let root = tempfile::tempdir().unwrap();
        let real_root = std::fs::canonicalize(root.path()).unwrap();
        let file = real_root.join("notes.txt");
        std::fs::write(&file, "hi").unwrap();
        let shown = file.to_string_lossy().into_owned();
        let links = ResolvedPaths::new(8);
        assert_eq!(
            checked(&links, &shown).unwrap_err(),
            PathRefusal::NotResolved.to_string()
        );

        links.remember(shown.clone(), real_root);
        let (path, meta) = checked(&links, &shown).unwrap();
        assert_eq!(path, plain_path(std::fs::canonicalize(&file).unwrap()));
        assert!(meta.is_file());

        std::fs::remove_file(&file).unwrap();
        assert_eq!(
            checked(&links, &shown).unwrap_err(),
            PathRefusal::NotFound.to_string()
        );
    }
}
