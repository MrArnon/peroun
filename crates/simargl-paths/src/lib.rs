//! Where coding agents keep their files and programs, on each OS.
use std::collections::HashMap;
use std::path::{Path, PathBuf};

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
        let home = std::env::var_os(home_var)
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from)
            .unwrap_or_default();
        let vars = std::env::vars().collect();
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
    let local_bin = env.home.join(".local").join("bin");
    env.path
        .iter()
        .chain(std::iter::once(&local_bin))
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
    }
}
