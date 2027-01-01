//! Where coding agents keep their files and programs, on each OS.
use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

pub mod node;
pub mod shell;
mod user_shell;

pub use shell::{
    LoginShell, find_node, login_shell_path, merge_paths, parse_shell_agent_vars, parse_shell_path,
    read_login_shell, with_login_path, with_login_shell,
};
pub use user_shell::{ShellProgram, user_shell};

/// Set by a running Claude Code for the processes it starts. A child agent that inherits them
/// believes it is nested inside that session, or talks to the parent's IDE and message channel.
/// Taken from the environment `claude` 2.1.355 gives its tools, less the names the user's own
/// settings set; every name is also in the CLI's string table. Re-derive on a CLI upgrade.
/// `PEROUN_TERMINAL_TAB` is Peroun's own: a Peroun started in one of its terminals never hands
/// that tab to its other children.
pub const NESTED_SESSION_VARS: [&str; 15] = [
    "CLAUDECODE",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_CODE_SSE_PORT",
    "CLAUDE_CODE_EXECPATH",
    "CLAUDE_CODE_SESSION_ID",
    "CLAUDE_CODE_CHILD_SESSION",
    "CLAUDE_CODE_CHILD_NOTES_DIR",
    "CLAUDE_CODE_SESSION_ATTENDED",
    "CLAUDE_CODE_MESSAGING_SOCKET",
    "CLAUDE_CODE_MESSAGING_TOKEN",
    "CLAUDE_CODE_STARTER_READS_FOLDER_SETTINGS",
    "CLAUDE_PID",
    "CLAUDE_EFFORT",
    "AI_AGENT",
    "PEROUN_TERMINAL_TAB",
];

/// Case-insensitive, as Windows compares variable names.
pub fn is_nested_session_var(name: &OsStr) -> bool {
    name.to_str().is_some_and(|n| {
        NESTED_SESSION_VARS
            .iter()
            .any(|m| m.eq_ignore_ascii_case(n))
    })
}

/// A terminal sets `TERM`; Finder, the Dock, a desktop launcher and the Start menu do not, and
/// then the process lacks what the user's shell startup files export.
pub fn launched_from_terminal(env: &Env) -> bool {
    env.vars
        .get("TERM")
        .is_some_and(|t| !t.is_empty() && t != "dumb")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Macos,
    Windows,
    Linux,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Env {
    pub os: Os,
    pub home: PathBuf,
    /// On Windows the names are upper-cased, because Windows matches them in any case.
    pub vars: HashMap<String, String>,
    pub path: Vec<PathBuf>,
}

impl Env {
    pub fn current() -> Env {
        let os = if cfg!(target_os = "macos") {
            Os::Macos
        } else if cfg!(windows) {
            Os::Windows
        } else {
            Os::Linux
        };
        let home_var = if os == Os::Windows {
            "USERPROFILE"
        } else {
            "HOME"
        };
        let home = resolve_home(
            [std::env::var_os(home_var), std::env::var_os("HOME")],
            std::env::home_dir,
        );
        let mut vars = utf8_vars(std::env::vars_os());
        if os == Os::Windows {
            vars = upper_case_names(vars);
        }
        let path = std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).collect())
            .unwrap_or_default();
        Env {
            os,
            home,
            vars,
            path,
        }
    }

    /// False when no home directory could be determined; `home` is then empty.
    pub fn has_home(&self) -> bool {
        !self.home.as_os_str().is_empty()
    }
}

// Variables whose name or value is not valid Unicode cannot be looked up by name, so they are dropped.
fn utf8_vars(vars: impl IntoIterator<Item = (OsString, OsString)>) -> HashMap<String, String> {
    vars.into_iter()
        .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
        .collect()
}

// Windows keeps the case a variable was created with (`Path`), and a lookup finds it under any case.
fn upper_case_names(vars: HashMap<String, String>) -> HashMap<String, String> {
    vars.into_iter()
        .map(|(k, v)| (k.to_ascii_uppercase(), v))
        .collect()
}

fn resolve_home(
    candidates: impl IntoIterator<Item = Option<OsString>>,
    fallback: impl FnOnce() -> Option<PathBuf>,
) -> PathBuf {
    candidates
        .into_iter()
        .flatten()
        .find(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(fallback)
        .unwrap_or_default()
}

pub fn claude_home(env: &Env) -> PathBuf {
    match env.vars.get("CLAUDE_CONFIG_DIR") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => env.home.join(".claude"),
    }
}

pub fn projects_dir(env: &Env) -> PathBuf {
    claude_home(env).join("projects")
}

pub fn find_claude(env: &Env) -> Option<PathBuf> {
    let names: &[&str] = match env.os {
        Os::Windows => &["claude.exe", "claude.cmd"],
        Os::Macos | Os::Linux => &["claude"],
    };
    let mut extra = vec![env.home.join(".local").join("bin")];
    extra.extend(shell::version_manager_dirs(env));
    env.path
        .iter()
        .chain(extra.iter())
        .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
        .find(|candidate| is_candidate(candidate, env.os))
}

fn is_candidate(path: &Path, os: Os) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    meta.is_file() && (os == Os::Windows || is_executable(&meta))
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

/// The first of `names` in the absolute folders of `path`, folder by folder in order; on
/// Windows each of `pathext`'s extensions, then the bare name. An executable regular file on
/// Unix, any regular file on Windows.
pub fn find_program(names: &[&str], path: &OsStr, pathext: Option<&OsStr>) -> Option<PathBuf> {
    find_program_as(names, path, &extensions(pathext))
}

/// `find_program` trying each name with exactly `extensions` appended (`""` for the bare name),
/// on every OS.
pub fn find_program_as(names: &[&str], path: &OsStr, extensions: &[String]) -> Option<PathBuf> {
    let folders: Vec<PathBuf> = std::env::split_paths(path)
        .filter(|dir| dir.is_absolute())
        .collect();
    names.iter().find_map(|name| {
        folders.iter().find_map(|dir| {
            extensions
                .iter()
                .map(|ext| dir.join(format!("{name}{ext}")))
                .find(|candidate| {
                    std::fs::metadata(candidate).is_ok_and(|m| m.is_file() && is_executable(&m))
                })
        })
    })
}

#[cfg(windows)]
fn extensions(pathext: Option<&OsStr>) -> Vec<String> {
    let list = pathext
        .and_then(OsStr::to_str)
        .unwrap_or(".COM;.EXE;.BAT;.CMD");
    let mut out: Vec<String> = list
        .split(';')
        .filter(|ext| !ext.is_empty())
        .map(str::to_string)
        .collect();
    out.push(String::new());
    out
}

#[cfg(not(windows))]
fn extensions(_pathext: Option<&OsStr>) -> Vec<String> {
    vec![String::new()]
}

/// Variables that change how a Node program or any dynamically linked program loads. The
/// sidecar must not run with the user's, so the core hands them over renamed and the sidecar
/// gives them back to the agents it starts.
pub const SIDECAR_LOADER_VARS: [&str; 15] = [
    "NODE_OPTIONS",
    "NODE_PATH",
    "NODE_REPL_EXTERNAL_MODULE",
    "NODE_PRESERVE_SYMLINKS",
    "NODE_PRESERVE_SYMLINKS_MAIN",
    "NODE_ICU_DATA",
    "NODE_V8_COVERAGE",
    "NODE_COMPILE_CACHE",
    "LD_PRELOAD",
    "LD_LIBRARY_PATH",
    "LD_AUDIT",
    "DYLD_INSERT_LIBRARIES",
    "DYLD_LIBRARY_PATH",
    "DYLD_FRAMEWORK_PATH",
    "DYLD_FALLBACK_LIBRARY_PATH",
];

pub const AGENT_ENV_PREFIX: &str = "PEROUN_AGENT_ENV_";

fn same_name(a: &str, b: &str) -> bool {
    if cfg!(windows) {
        a.eq_ignore_ascii_case(b)
    } else {
        a == b
    }
}

/// The sidecar's environment from `vars`: each loader variable renamed to `AGENT_ENV_PREFIX` +
/// its name, and every name that already carries the prefix dropped, so none is smuggled in.
pub fn sidecar_env(vars: Vec<(String, String)>) -> Vec<(String, String)> {
    vars.into_iter()
        .filter(|(name, _)| {
            !name
                .get(..AGENT_ENV_PREFIX.len())
                .is_some_and(|head| same_name(head, AGENT_ENV_PREFIX))
        })
        .map(
            |(name, value)| match SIDECAR_LOADER_VARS.iter().find(|v| same_name(v, &name)) {
                Some(loader) => (format!("{AGENT_ENV_PREFIX}{loader}"), value),
                None => (name, value),
            },
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_reflects_the_process_environment() {
        let env = Env::current();
        assert_eq!(env.os == Os::Windows, cfg!(windows));
        assert_eq!(env.os == Os::Macos, cfg!(target_os = "macos"));
        assert!(!env.home.as_os_str().is_empty());
        assert_eq!(
            env.vars.contains_key("PATH"),
            std::env::var_os("PATH").is_some()
        );
        assert!(!env.path.is_empty());
        assert!(env.has_home());
    }

    fn os(s: &str) -> OsString {
        OsString::from(s)
    }

    #[test]
    fn utf8_vars_keeps_unicode_pairs() {
        let vars = utf8_vars([(os("A"), os("1")), (os("CLAUDE_CONFIG_DIR"), os("/c/é"))]);
        assert_eq!(vars.len(), 2);
        assert_eq!(vars["CLAUDE_CONFIG_DIR"], "/c/é");
    }

    #[test]
    fn upper_case_names_matches_windows_lookup() {
        let vars = upper_case_names(HashMap::from([
            ("Path".to_string(), "C:\\bin".to_string()),
            ("claude_config_dir".to_string(), "C:\\c".to_string()),
        ]));
        assert_eq!(vars["PATH"], "C:\\bin");
        assert_eq!(vars["CLAUDE_CONFIG_DIR"], "C:\\c");
        assert_eq!(vars.len(), 2);
    }

    #[cfg(unix)]
    #[test]
    fn utf8_vars_drops_non_unicode_pairs() {
        use std::os::unix::ffi::OsStringExt;
        let bad = || OsString::from_vec(vec![b'x', 0xff]);
        let vars = utf8_vars([
            (os("KEEP"), os("v")),
            (bad(), os("v")),
            (os("BAD_VALUE"), bad()),
        ]);
        assert_eq!(
            vars.into_iter().collect::<Vec<_>>(),
            [("KEEP".into(), "v".into())]
        );
    }

    #[test]
    fn nested_session_markers_only() {
        for name in [
            "CLAUDECODE",
            "claudecode",
            "CLAUDE_CODE_SSE_PORT",
            "CLAUDE_PID",
            "AI_AGENT",
        ] {
            assert!(is_nested_session_var(OsStr::new(name)), "{name}");
        }
        for name in [
            "CLAUDE_CONFIG_DIR",
            "CLAUDE_CODE_USE_BEDROCK",
            "CLAUDE_CODE_OAUTH_TOKEN",
            "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC",
            "CLAUDECODEX",
            "PATH",
        ] {
            assert!(!is_nested_session_var(OsStr::new(name)), "{name}");
        }
    }

    #[test]
    fn terminal_launch_is_told_by_term() {
        let mut env = Env {
            os: Os::Macos,
            home: PathBuf::from("/h"),
            vars: HashMap::new(),
            path: Vec::new(),
        };
        assert!(!launched_from_terminal(&env));
        env.vars.insert("TERM".into(), "dumb".into());
        assert!(!launched_from_terminal(&env));
        env.vars.insert("TERM".into(), "xterm-256color".into());
        assert!(launched_from_terminal(&env));
    }

    #[test]
    fn home_prefers_first_non_empty_variable() {
        let home = resolve_home([Some(os("")), Some(os("/h"))], || Some(PathBuf::from("/f")));
        assert_eq!(home, PathBuf::from("/h"));
    }

    #[test]
    fn home_falls_back_to_os_lookup_when_variables_are_unset() {
        let home = resolve_home([None, None], || Some(PathBuf::from("/f")));
        assert_eq!(home, PathBuf::from("/f"));
    }

    #[test]
    fn home_is_empty_when_nothing_is_found() {
        let env = Env {
            os: Os::Linux,
            home: resolve_home([None, Some(os(""))], || None),
            vars: HashMap::new(),
            path: Vec::new(),
        };
        assert!(env.home.as_os_str().is_empty());
        assert!(!env.has_home());
    }
}
