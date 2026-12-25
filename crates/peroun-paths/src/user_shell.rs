use std::path::{Path, PathBuf};

use crate::{Env, Os};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellProgram {
    pub program: PathBuf,
    pub args: Vec<String>,
}

const LOGIN_SHELLS: [&str; 5] = ["bash", "zsh", "fish", "ksh", "tcsh"];
const UNIX_FALLBACK: &str = "/bin/sh";
const WINDOWS_FALLBACK: &str = r"C:\Windows\System32\cmd.exe";

/// The shell the user would get in their own terminal.
pub fn user_shell(
    env: &Env,
    is_file: impl Fn(&Path) -> bool,
    is_executable: impl Fn(&Path) -> bool,
) -> ShellProgram {
    match env.os {
        Os::Windows => windows_shell(env, &is_file),
        Os::Macos | Os::Linux => unix_shell(env, &is_file, &is_executable),
    }
}

fn unix_shell(
    env: &Env,
    is_file: &impl Fn(&Path) -> bool,
    is_executable: &impl Fn(&Path) -> bool,
) -> ShellProgram {
    let program = env
        .vars
        .get("SHELL")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute() && is_file(p) && is_executable(p))
        .unwrap_or_else(|| PathBuf::from(UNIX_FALLBACK));
    let login = program
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| LOGIN_SHELLS.contains(&n));
    let args = if login {
        vec!["-l".to_string()]
    } else {
        Vec::new()
    };
    ShellProgram { program, args }
}

fn windows_shell(env: &Env, is_file: &impl Fn(&Path) -> bool) -> ShellProgram {
    let on_path = |name: &str| env.path.iter().map(|d| d.join(name)).find(|p| is_file(p));
    let comspec = || {
        env.vars
            .get("COMSPEC")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute() && is_file(p))
    };
    let program = on_path("pwsh.exe")
        .or_else(|| on_path("powershell.exe"))
        .or_else(comspec)
        .unwrap_or_else(|| PathBuf::from(WINDOWS_FALLBACK));
    ShellProgram {
        program,
        args: Vec::new(),
    }
}
