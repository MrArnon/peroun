use std::path::{Path, PathBuf};
use std::time::Duration;

use peroun_cli::mcp::{MASK, redact_detail};
use peroun_cli::run::{RunError, RunSpec};
use peroun_cli::text::clean_line;

use super::core::Ctx;
use super::errors::{JobError, lines};
use super::settings::HealthCommand;

pub(crate) const INTERVALS: [u32; 4] = [0, 5, 15, 60];
const TIMEOUT: Duration = Duration::from_secs(10);
const OUTPUT_LIMIT: usize = 64 * 1024;
const LINE: usize = 200;
const MAX_ARGS: usize = 32;
const MAX_ARG: usize = 1024;
pub(crate) const MINUTE_MS: u64 = 60_000;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthResult {
    pub server: String,
    pub healthy: bool,
    pub line: String,
    pub ran_at_ms: u64,
}

pub(crate) fn check_args(args: &[String]) -> Result<(), JobError> {
    let ok = |a: &String| a.len() <= MAX_ARG && !a.contains('\0');
    if !(args.len() <= MAX_ARGS && args.iter().all(ok)) {
        return Err(JobError::invalid("an argument is not valid"));
    }
    // The webview gets arguments redacted, so a mask sent back would replace the real value.
    if args.iter().any(|a| a.contains(MASK)) {
        return Err(JobError::invalid("Enter the hidden arguments again"));
    }
    Ok(())
}

/// The first non-empty line, redacted whole before it is cut.
fn first_line(text: &str) -> Option<String> {
    lines(text)
        .map(|line| clean_line(&redact_detail(line), LINE))
        .find(|line| !line.is_empty())
}

fn run_one(ctx: &Ctx, command: &HealthCommand, cwd: &Path) -> (bool, String) {
    let program = PathBuf::from(&command.program);
    if !program.is_absolute() || !program.is_file() {
        return (false, "program not found".to_string());
    }
    let spec = RunSpec {
        program,
        args: command.args.clone(),
        cwd: cwd.to_path_buf(),
        env_set: ctx.env_extra().to_vec(),
        env_remove: peroun_paths::NESTED_SESSION_VARS
            .iter()
            .map(|s| s.to_string())
            .collect(),
        timeout: TIMEOUT,
        stdout_limit: OUTPUT_LIMIT,
        stdin: None,
    };
    match ctx.runner().run(&spec) {
        Ok(out) => {
            let line = first_line(&String::from_utf8_lossy(&out.stdout))
                .or_else(|| first_line(&out.stderr))
                .unwrap_or_default();
            (out.success(), line)
        }
        Err(RunError::Timeout(_)) => (false, "timed out".to_string()),
        Err(RunError::TooLarge) => (false, "output too large".to_string()),
        Err(RunError::NotFound | RunError::Spawn) => (false, "could not start".to_string()),
    }
}

/// Every command in server order, one after another.
pub(crate) fn run(ctx: &Ctx, cwd: &Path) -> Vec<HealthResult> {
    let commands = ctx.settings.read(|s| s.health().commands);
    commands
        .iter()
        .map(|(server, command)| {
            let (healthy, line) = run_one(ctx, command, cwd);
            HealthResult {
                server: server.clone(),
                healthy,
                line,
                ran_at_ms: (ctx.clock)(),
            }
        })
        .collect()
}

/// Timed checks: the watched folder (`Some(None)` is home) and when the last one was due.
#[derive(Debug, Default)]
pub(crate) struct Schedule {
    pub watched: Option<Option<String>>,
    pub last_ms: u64,
    /// The highest watch call number applied, so a call that arrives late is ignored.
    pub seq: u64,
}

impl Schedule {
    /// The folder to check now, when one is watched and `interval` minutes have passed.
    pub fn due(&mut self, interval: u32, now_ms: u64) -> Option<Option<String>> {
        let watched = self.watched.clone()?;
        let every = u64::from(interval) * MINUTE_MS;
        if every == 0 || now_ms.saturating_sub(self.last_ms) < every {
            return None;
        }
        self.last_ms = now_ms;
        Some(watched)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn due_only_when_watched_and_on() {
        let mut s = Schedule {
            watched: None,
            last_ms: 0,
            seq: 0,
        };
        assert_eq!(s.due(5, 10 * MINUTE_MS), None);
        s.watched = Some(None);
        assert_eq!(s.due(0, 10 * MINUTE_MS), None);
        assert_eq!(s.due(5, 4 * MINUTE_MS), None);
        assert_eq!(s.due(5, 5 * MINUTE_MS), Some(None));
        assert_eq!(s.due(5, 9 * MINUTE_MS), None);
        assert_eq!(
            s.due(5, 2 * MINUTE_MS),
            None,
            "a clock that goes back runs nothing"
        );
    }

    #[test]
    fn first_line_skips_blank_and_redacts() {
        assert_eq!(first_line("\n  \nok\nmore").as_deref(), Some("ok"));
        assert_eq!(first_line("\u{1b}\n"), None);
        let line = first_line("see https://u:p@h.invalid/x").unwrap();
        assert!(!line.contains("u:p"), "{line}");
    }
}
