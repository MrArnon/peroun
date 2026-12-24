use std::ffi::OsStr;

const MAX_ID_LEN: usize = 128;

// An id starting with "-" would be read as an option, and cmd.exe treats shell metacharacters specially.
pub(crate) fn valid_session_id(id: &str) -> bool {
    let mut chars = id.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && id.len() <= MAX_ID_LEN
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

pub(crate) fn is_session_var(name: &OsStr) -> bool {
    peroun_paths::is_nested_session_var(name)
}

#[cfg(unix)]
pub(crate) fn kill_tree(pid: u32) {
    if let Ok(raw) = i32::try_from(pid) {
        let _ = nix::sys::signal::killpg(
            nix::unistd::Pid::from_raw(raw),
            nix::sys::signal::Signal::SIGKILL,
        );
    }
}

#[cfg(windows)]
pub(crate) fn kill_tree(pid: u32) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let _ = std::process::Command::new(taskkill_path(std::env::var_os("SystemRoot")))
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
}

/// A full path, so a taskkill.exe in the working folder or on PATH is never run.
#[cfg(any(windows, test))]
fn taskkill_path(system_root: Option<std::ffi::OsString>) -> std::path::PathBuf {
    system_root
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"))
        .join("System32")
        .join("taskkill.exe")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taskkill_path_needs_an_absolute_system_root() {
        let fallback = std::path::PathBuf::from(r"C:\Windows")
            .join("System32")
            .join("taskkill.exe");
        for relative in [None, Some(""), Some("Windows"), Some("C:")] {
            assert_eq!(
                taskkill_path(relative.map(Into::into)),
                fallback,
                "{relative:?}"
            );
        }
        let absolute = if cfg!(windows) { r"D:\Win" } else { "/win" };
        assert_eq!(
            taskkill_path(Some(absolute.into())),
            std::path::PathBuf::from(absolute)
                .join("System32")
                .join("taskkill.exe")
        );
    }

    #[test]
    fn session_ids() {
        assert!(valid_session_id("abc-123_X"));
        assert!(!valid_session_id("-rf"));
        assert!(!valid_session_id(""));
        assert!(!valid_session_id("a b"));
        assert!(!valid_session_id(&"a".repeat(129)));
    }

    #[test]
    fn session_vars_match_case_insensitively() {
        for name in [
            "CLAUDECODE",
            "claudecode",
            "CLAUDE_CODE_ENTRYPOINT",
            "Claude_Code_Sse_Port",
        ] {
            assert!(is_session_var(OsStr::new(name)), "{name}");
        }
        for name in [
            "CLAUDE_CONFIG_DIR",
            "CLAUDE",
            "CLAUDECODEX",
            "PATH",
            "CLAUDE_CODE_USE_BEDROCK",
        ] {
            assert!(!is_session_var(OsStr::new(name)), "{name}");
        }
    }
}
