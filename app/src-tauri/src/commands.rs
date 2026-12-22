use peroun_index::{ListQuery, SearchHit, SessionRow, Store, TranscriptItem, read_transcript};

use std::path::PathBuf;
use std::process::{Command, Stdio};

use peroun_git::{WorktreeRequest, WorktreeRule};
use peroun_paths::Env;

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

fn check_repo(repo: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(repo);
    if !path.is_absolute() {
        return Err(format!("{repo} is not an absolute path"));
    }
    if !path.is_dir() {
        return Err(format!("{repo} is not an existing directory"));
    }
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

pub fn worktree_rule(repo: &str, rules: &[WorktreeRule]) -> Result<Option<RuleInfo>, String> {
    let path = check_repo(repo)?;
    Ok(Some(RuleInfo {
        requires_ticket: peroun_git::rule_for(&path, rules).requires_ticket,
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
    let made = peroun_git::create(&request, &peroun_git::rule_for(&path, rules))?;
    Ok(WorktreeInfo {
        path: made.path.to_string_lossy().into_owned(),
        branch: made.branch,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ProfileInfo {
    pub id: String,
    pub name: String,
}

pub fn profiles_list() -> Vec<ProfileInfo> {
    vec![ProfileInfo {
        id: crate::profiles::INHERIT_ID.to_string(),
        name: crate::profiles::INHERIT_NAME.to_string(),
    }]
}
