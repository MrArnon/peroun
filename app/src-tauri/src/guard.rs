use std::ffi::OsStr;

const MAX_ID_LEN: usize = 128;

// An id starting with "-" would be read as an option, and cmd.exe treats shell metacharacters specially.
pub(crate) fn valid_session_id(id: &str) -> bool {
    let mut chars = id.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && id.len() <= MAX_ID_LEN
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

// Set by a running agent session; a child that inherits them believes it is nested inside one.
pub(crate) fn is_session_var(name: &OsStr) -> bool {
    name.to_str().is_some_and(|n| {
        n.eq_ignore_ascii_case("CLAUDECODE")
            || n.get(..12)
                .is_some_and(|p| p.eq_ignore_ascii_case("CLAUDE_CODE_"))
    })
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
    // A full path, so a taskkill.exe in the working directory or on PATH is never run.
    let system_root = std::env::var_os("SystemRoot")
        .filter(|v| !v.is_empty())
        .map_or_else(
            || std::path::PathBuf::from(r"C:\Windows"),
            std::path::PathBuf::from,
        );
    let _ = std::process::Command::new(system_root.join("System32").join("taskkill.exe"))
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
}

#[cfg(test)]
mod tests {
    use super::*;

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
            "Claude_Code_x",
        ] {
            assert!(is_session_var(OsStr::new(name)), "{name}");
        }
        for name in ["CLAUDE_CONFIG_DIR", "CLAUDE", "CLAUDECODEX", "PATH"] {
            assert!(!is_session_var(OsStr::new(name)), "{name}");
        }
    }
}
