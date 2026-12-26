use std::path::Path;
use std::sync::atomic::AtomicBool;

use crate::{GitError, Limits};

pub const MAX_GREP_MATCHES: usize = 2_000;
pub const MAX_GREP_FILES: usize = 500;
pub const MAX_QUERY_CHARS: usize = 1_000;
pub const HIT_TEXT_CHARS: usize = 300;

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

pub fn grep(
    _dir: &Path,
    _git: &Path,
    _query: &GrepQuery,
    _limits: Limits,
    _stop: &AtomicBool,
) -> Result<GrepResult, GitError> {
    Err(GitError::Failed("not available yet".into()))
}
