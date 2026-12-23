use peroun_index::{ListQuery, SearchHit, SessionRow, Store, TranscriptItem, read_transcript};

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use peroun_git::{WorktreeRequest, WorktreeRule};
use peroun_paths::Env;

use crate::links::{
    OpenAction, PathRefusal, ResolvedPaths, is_executable, open_action, resolve_inside,
};
use crate::pty::{Emit, PtyInfo, resume_spec};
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

pub fn get_transcript(s: &AppState, id: String) -> Result<Vec<TranscriptItem>, String> {
    let meta = s
        .with_store(|st| st.get(&id))?
        .ok_or_else(|| format!("unknown session {id}"))?;
    read_transcript(&meta.file).map_err(|e| format!("could not read {}: {e}", meta.file.display()))
}

const RESUME_PARENT: &str = "Resume the parent session";

fn claude_not_found(env: &Env) -> String {
    let mut places: Vec<String> = env.path.iter().map(|p| p.display().to_string()).collect();
    places.push(env.home.join(".local").join("bin").display().to_string());
    format!(
        "Claude Code was not found. Looked in: {}",
        places.join(", ")
    )
}

pub fn pty_open_resume(
    s: &AppState,
    session_id: String,
    cols: u16,
    rows: u16,
    emit: Emit,
) -> Result<String, String> {
    let meta = s
        .with_store(|st| st.get(&session_id))?
        .ok_or_else(|| format!("unknown session {session_id}"))?;
    if meta.parent_id.is_some() {
        return Err(RESUME_PARENT.to_string());
    }
    let env = Env::current();
    let claude = peroun_paths::find_claude(&env).ok_or_else(|| claude_not_found(&env))?;
    let spec = resume_spec(&claude, &meta, &env.home, cols, rows)
        .map_err(|_| "This session id cannot be resumed".to_string())?;
    s.ptys()
        .open_session(&session_id, spec, emit)
        .map_err(|e| format!("could not start {}: {e}", claude.display()))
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
    #[cfg(windows)]
    {
        let text = path.to_string_lossy();
        if let Some(rest) = text.strip_prefix(r"\\?\")
            && rest.as_bytes().get(1) == Some(&b':')
        {
            return PathBuf::from(rest);
        }
    }
    path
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
    let inside = Command::new("git")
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

/// `path` as the UI should show it, when it exists inside `cwd` and `cwd` is a live session's
/// folder. Only paths returned here can be opened or revealed later.
pub fn resolve_path<'a>(
    links: &ResolvedPaths,
    session_cwds: impl IntoIterator<Item = &'a str>,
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
    let Some(real) = resolve_inside(root, path) else {
        return Ok(None);
    };
    let Ok(root_real) = std::fs::canonicalize(root) else {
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
    match open_action(&real, meta.is_file(), is_executable(&meta)) {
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
