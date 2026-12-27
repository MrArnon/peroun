use std::path::{Path, PathBuf};

use peroun_cli::text::is_invisible_format;

use crate::settings::{AgentSettings, CustomAgent, MAX_CUSTOM};
pub use crate::settings::{MAX_CUSTOM_ARG_CHARS, MAX_CUSTOM_ARGS, MAX_CUSTOM_NAME_CHARS};

pub const PATH_HIDDEN: &str = "This program's path holds hidden characters";
pub const NOT_LOCAL: &str = "This program is not on this computer";
pub const NOT_RUNNABLE: &str = "Choose a program file that can run";
const NAME_EMPTY: &str = "The name is empty";
const NAME_LONG: &str = "The name is longer than 100 characters";
const NAME_HIDDEN: &str = "The name holds a hidden or control character";
const ARGS_MANY: &str = "There are more than 32 arguments";
const ARG_LONG: &str = "An argument is longer than 1,024 characters";
const ARG_HIDDEN: &str = "An argument holds a hidden or control character";
const TOO_MANY_CUSTOM: &str = "At most 32 custom agents can be added; remove one first";
const NO_SUCH_CUSTOM: &str = "This custom agent no longer exists";

pub fn has_hidden(text: &str) -> bool {
    text.chars()
        .any(|c| c.is_control() || is_invisible_format(c))
}

pub fn validate_custom(name: &str, args: &[String]) -> Result<(), String> {
    let line = if name.trim().is_empty() {
        Some(NAME_EMPTY)
    } else if name.chars().count() > MAX_CUSTOM_NAME_CHARS {
        Some(NAME_LONG)
    } else if has_hidden(name) {
        Some(NAME_HIDDEN)
    } else if args.len() > MAX_CUSTOM_ARGS {
        Some(ARGS_MANY)
    } else if args
        .iter()
        .any(|a| a.chars().count() > MAX_CUSTOM_ARG_CHARS)
    {
        Some(ARG_LONG)
    } else if args.iter().any(|a| has_hidden(a)) {
        Some(ARG_HIDDEN)
    } else {
        None
    };
    line.map_or(Ok(()), |line| Err(line.to_string()))
}

/// Checked on the text alone, before anything touches the path.
pub fn program_refusal(program: &Path) -> Option<&'static str> {
    let Some(text) = program.to_str() else {
        return Some(PATH_HIDDEN);
    };
    if has_hidden(text) {
        Some(PATH_HIDDEN)
    } else if text.starts_with(r"\\") || text.starts_with("//") {
        Some(NOT_LOCAL)
    } else {
        None
    }
}

/// An absolute path to a regular file, executable on Unix, as `find_program` accepts one.
pub fn is_runnable(program: &Path) -> bool {
    program.is_absolute()
        && std::fs::metadata(program).is_ok_and(|m| m.is_file() && is_executable(&m))
}

#[cfg(unix)]
fn is_executable(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn is_executable(_meta: &std::fs::Metadata) -> bool {
    true
}

/// `program` in the system's plain form: on Windows without a `\\?\` prefix where one is not
/// needed.
pub fn plain_form(program: &Path) -> &Path {
    dunce::simplified(program)
}

/// The program's path and the arguments, each word as it runs: empty or whitespace-holding
/// words in double quotes, nothing removed.
pub fn command_line(program: &Path, args: &[String]) -> String {
    let program = program.to_string_lossy();
    std::iter::once(program.as_ref())
        .chain(args.iter().map(String::as_str))
        .map(|word| {
            if word.is_empty() || word.contains(char::is_whitespace) {
                format!("\"{word}\"")
            } else {
                word.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Why `program` cannot be a custom agent's, checked before any dialog shows it.
pub fn custom_program_refusal(program: &Path) -> Option<&'static str> {
    program_refusal(program).or_else(|| (!is_runnable(program)).then_some(NOT_RUNNABLE))
}

pub fn add_custom(
    s: &mut AgentSettings,
    name: &str,
    program: PathBuf,
    args: Vec<String>,
) -> Result<String, String> {
    validate_custom(name, &args)?;
    if let Some(line) = custom_program_refusal(&program) {
        return Err(line.to_string());
    }
    if s.custom.len() >= MAX_CUSTOM {
        return Err(TOO_MANY_CUSTOM.to_string());
    }
    let n = s
        .next_custom
        .checked_add(1)
        .ok_or_else(|| TOO_MANY_CUSTOM.to_string())?;
    let id = format!("custom-{n}");
    s.next_custom = n;
    s.custom.push(CustomAgent {
        id: id.clone(),
        name: name.to_string(),
        program,
        args,
    });
    Ok(id)
}

/// The program stays as it was added.
pub fn update_custom(
    s: &mut AgentSettings,
    id: &str,
    name: &str,
    args: Vec<String>,
) -> Result<(), String> {
    validate_custom(name, &args)?;
    let agent = s
        .custom
        .iter_mut()
        .find(|c| c.id == id)
        .ok_or_else(|| NO_SUCH_CUSTOM.to_string())?;
    agent.name = name.to_string();
    agent.args = args;
    Ok(())
}

/// Also drops the rows' choices of its program; its consent stays until forgotten.
pub fn remove_custom(s: &mut AgentSettings, id: &str) {
    let Some(at) = s.custom.iter().position(|c| c.id == id) else {
        return;
    };
    let removed = s.custom.remove(at);
    s.chosen.retain(|_, program| *program != removed.program);
}

pub fn custom_agent<'a>(s: &'a AgentSettings, id: &str) -> Option<&'a CustomAgent> {
    s.custom.iter().find(|c| c.id == id)
}
