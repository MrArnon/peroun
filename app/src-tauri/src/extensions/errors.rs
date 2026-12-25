use peroun_cli::mcp::redact_detail;
use peroun_cli::run::{Output, RunError};
use peroun_cli::text::clean_line;

pub(crate) const LINE_LIMIT: usize = 300;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobError {
    pub code: ErrorCode,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
    NotFound,
    Timeout,
    TooLarge,
    Spawn,
    Failed,
    NeedsTerminal,
    Declined,
    InvalidInput,
    UnknownFolder,
    Parse,
    /// A remove without a scope found the server in several scopes.
    ManyScopes,
}

impl JobError {
    pub(crate) fn new(code: ErrorCode, message: impl Into<String>) -> JobError {
        JobError {
            code,
            message: message.into(),
        }
    }

    pub(crate) fn invalid(message: impl Into<String>) -> JobError {
        JobError::new(ErrorCode::InvalidInput, message)
    }

    pub(crate) fn not_found() -> JobError {
        JobError::from(RunError::NotFound)
    }

    pub(crate) fn unknown_folder() -> JobError {
        JobError::new(ErrorCode::UnknownFolder, "Not a folder Peroun knows")
    }

    pub(crate) fn declined() -> JobError {
        JobError::new(ErrorCode::Declined, "Cancelled")
    }

    pub(crate) fn parse() -> JobError {
        JobError::new(ErrorCode::Parse, "Could not read the agent's answer")
    }

    pub(crate) fn needs_terminal() -> JobError {
        JobError::new(
            ErrorCode::NeedsTerminal,
            "This plugin runs an install command. Install it in a terminal to review that \
             command first.",
        )
    }

    /// A run that exited non-zero, described by the first line of its stderr.
    pub(crate) fn failed(out: &Output) -> JobError {
        let message = match first_stderr_line(&out.stderr) {
            Some(line) => format!("The command failed: {line}"),
            None => "The command failed".to_string(),
        };
        JobError::new(ErrorCode::Failed, message)
    }
}

impl From<RunError> for JobError {
    fn from(err: RunError) -> JobError {
        let code = match err {
            RunError::NotFound => ErrorCode::NotFound,
            RunError::Timeout(_) => ErrorCode::Timeout,
            RunError::TooLarge => ErrorCode::TooLarge,
            RunError::Spawn => ErrorCode::Spawn,
        };
        JobError::new(code, err.to_string())
    }
}

impl From<peroun_cli::command::InvalidInput> for JobError {
    fn from(err: peroun_cli::command::InvalidInput) -> JobError {
        JobError::invalid(err.0)
    }
}

/// Redacts the whole text before it is cut, so a cut cannot split a secret past recognition.
pub(crate) fn shown(text: &str) -> String {
    clean_line(&redact_detail(text), LINE_LIMIT)
}

pub(crate) fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split(['\n', '\r'])
}

fn first_stderr_line(stderr: &str) -> Option<String> {
    lines(stderr)
        .map(|line| clean_line(&redact_detail(line), LINE_LIMIT))
        .find(|line| !line.is_empty())
}

pub fn needs_terminal(out: &Output) -> bool {
    const MARKERS: [&str; 3] = ["has not been reviewed", "--yes", "command_source_refused"];
    if out.success() {
        return false;
    }
    let stdout = String::from_utf8_lossy(&out.stdout).to_lowercase();
    let stderr = out.stderr.to_lowercase();
    MARKERS
        .iter()
        .any(|m| stdout.contains(m) || stderr.contains(m))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_only_stderr_lines_are_skipped() {
        assert_eq!(
            first_stderr_line("\u{1b}\u{7}\n\u{0}\nreal error\n").as_deref(),
            Some("real error")
        );
        assert_eq!(first_stderr_line("\u{1b}\u{7}\n \n"), None);
    }
}
