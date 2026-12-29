//! Source control steps from the Changes view: the known-folder checks, the questions, the Trash
//! and the failure codes over `peroun-git`'s steps.

use std::path::PathBuf;

use peroun_edit::files::Trash;
use peroun_git::branch::BranchList;
use peroun_git::state::RepoState;
use peroun_git::step::StepCancel;
use serde::Serialize;

use crate::NOT_AVAILABLE;
use crate::editor::consent::EditConsent;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum GitStep {
    Done {
        summary: Option<String>,
        output: String,
    },
    Failed {
        code: FailCode,
        reason: String,
        hook: Option<String>,
        output: String,
    },
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FailCode {
    SignIn,
    Diverged,
    Rejected,
    Hook,
    Busy,
    Timeout,
    Changed,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HunkStep {
    Stage,
    Unstage,
    Discard,
}

pub struct StepDeps<'a> {
    pub known: &'a [PathBuf],
    pub git: &'a std::path::Path,
    pub consent: &'a dyn EditConsent,
    pub trash: &'a dyn Trash,
    pub cancel: &'a StepCancel,
}

fn not_available<T>() -> Result<T, String> {
    Err(NOT_AVAILABLE.to_string())
}

pub fn git_stage_with(
    _deps: &StepDeps<'_>,
    _cwd: &str,
    _paths: &[String],
) -> Result<GitStep, String> {
    not_available()
}

pub fn git_unstage_with(
    _deps: &StepDeps<'_>,
    _cwd: &str,
    _paths: &[String],
) -> Result<GitStep, String> {
    not_available()
}

pub fn git_discard_with(
    _deps: &StepDeps<'_>,
    _cwd: &str,
    _paths: &[String],
) -> Result<GitStep, String> {
    not_available()
}

pub fn git_hunk_with(
    _deps: &StepDeps<'_>,
    _cwd: &str,
    _path: &str,
    _index: usize,
    _hunk_id: &str,
    _step: HunkStep,
) -> Result<GitStep, String> {
    not_available()
}

#[tauri::command]
pub fn git_stage(cwd: String, paths: Vec<String>) -> Result<GitStep, String> {
    let _ = (cwd, paths);
    not_available()
}

#[tauri::command]
pub fn git_unstage(cwd: String, paths: Vec<String>) -> Result<GitStep, String> {
    let _ = (cwd, paths);
    not_available()
}

#[tauri::command]
pub fn git_discard(cwd: String, paths: Vec<String>) -> Result<GitStep, String> {
    let _ = (cwd, paths);
    not_available()
}

#[tauri::command]
pub fn git_stage_hunk(
    cwd: String,
    path: String,
    index: usize,
    hunk_id: String,
) -> Result<GitStep, String> {
    let _ = (cwd, path, index, hunk_id);
    not_available()
}

#[tauri::command]
pub fn git_unstage_hunk(
    cwd: String,
    path: String,
    index: usize,
    hunk_id: String,
) -> Result<GitStep, String> {
    let _ = (cwd, path, index, hunk_id);
    not_available()
}

#[tauri::command]
pub fn git_discard_hunk(
    cwd: String,
    path: String,
    index: usize,
    hunk_id: String,
) -> Result<GitStep, String> {
    let _ = (cwd, path, index, hunk_id);
    not_available()
}

#[tauri::command]
pub fn git_repo_state(cwd: String) -> Result<RepoState, String> {
    let _ = cwd;
    not_available()
}

#[tauri::command]
pub fn git_commit(
    cwd: String,
    message: String,
    amend: bool,
    step_id: String,
) -> Result<GitStep, String> {
    let _ = (cwd, message, amend, step_id);
    not_available()
}

#[tauri::command]
pub fn git_branches(cwd: String) -> Result<BranchList, String> {
    let _ = cwd;
    not_available()
}

#[tauri::command]
pub fn git_switch(cwd: String, name: String, step_id: String) -> Result<GitStep, String> {
    let _ = (cwd, name, step_id);
    not_available()
}

#[tauri::command]
pub fn git_create_branch(cwd: String, name: String, step_id: String) -> Result<GitStep, String> {
    let _ = (cwd, name, step_id);
    not_available()
}

#[tauri::command]
pub fn git_push(cwd: String, remote: Option<String>, step_id: String) -> Result<GitStep, String> {
    let _ = (cwd, remote, step_id);
    not_available()
}

#[tauri::command]
pub fn git_pull(cwd: String, step_id: String) -> Result<GitStep, String> {
    let _ = (cwd, step_id);
    not_available()
}

#[tauri::command]
pub fn git_fetch(cwd: String, step_id: String) -> Result<GitStep, String> {
    let _ = (cwd, step_id);
    not_available()
}

#[tauri::command]
pub fn git_step_cancel(step_id: String) -> Result<(), String> {
    let _ = step_id;
    not_available()
}
