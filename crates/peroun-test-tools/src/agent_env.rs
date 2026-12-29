//! The environment a test gives an agent program: every home and configuration variable under
//! a temporary root, never the owner's own.

use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

pub const AGENT_KEY_VAR: &str = "ANTHROPIC_API_KEY";
const MADE_UP_KEY: &str = "sk-ant-fake-isolated-test-key-0000";

pub fn isolated_agent_env(root: &Path) -> Vec<(String, OsString)> {
    let home = real_home();
    let agent = std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|h| h.join(".claude")));
    let none = PathBuf::new();
    isolated_agent_env_in(
        root,
        home.as_deref().unwrap_or(&none),
        agent.as_deref().unwrap_or(&none),
    )
}

pub fn isolated_agent_env_in(
    root: &Path,
    real_home: &Path,
    real_agent_dir: &Path,
) -> Vec<(String, OsString)> {
    for real in [real_home, real_agent_dir] {
        assert!(
            !lies_in(root, real),
            "the isolated root {} lies inside the real folder {}",
            root.display(),
            real.display()
        );
    }
    let root = plain(root);
    let home = folder(&root, "home");
    let config = folder(&root, "agent-config");
    let (drive, rest) = split_drive(&home);
    let mut env = vec![
        ("HOME".to_string(), home.clone().into_os_string()),
        ("USERPROFILE".to_string(), home.into_os_string()),
        ("HOMEDRIVE".to_string(), drive),
        ("HOMEPATH".to_string(), rest),
        (
            "CLAUDE_CONFIG_DIR".to_string(),
            config.clone().into_os_string(),
        ),
        // The agent names its keychain entry after this folder, which no real entry matches.
        (
            "CLAUDE_SECURESTORAGE_CONFIG_DIR".to_string(),
            config.into_os_string(),
        ),
    ];
    for (name, rel) in [
        ("XDG_CONFIG_HOME", "xdg/config"),
        ("XDG_DATA_HOME", "xdg/data"),
        ("XDG_STATE_HOME", "xdg/state"),
        ("APPDATA", "appdata/roaming"),
        ("LOCALAPPDATA", "appdata/local"),
        ("CLAUDE_CODE_TMPDIR", "agent-tmp"),
    ] {
        env.push((name.to_string(), folder(&root, rel).into_os_string()));
    }
    env.push((AGENT_KEY_VAR.to_string(), OsString::from(MADE_UP_KEY)));
    env
}

fn real_home() -> Option<PathBuf> {
    let name = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn lies_in(path: &Path, real: &Path) -> bool {
    if real.as_os_str().is_empty() {
        return false;
    }
    let real_c = std::fs::canonicalize(real).unwrap_or_else(|_| real.to_path_buf());
    let path_c = canonical_prefix(path);
    path.starts_with(real) || path_c.starts_with(&real_c) || path_c.starts_with(real)
}

// The canonical form of the deepest existing ancestor, with the rest appended.
fn canonical_prefix(path: &Path) -> PathBuf {
    let mut rest = Vec::new();
    let mut at = path;
    loop {
        if let Ok(c) = std::fs::canonicalize(at) {
            return rest
                .iter()
                .rev()
                .fold(c, |acc: PathBuf, part| acc.join(part));
        }
        match (at.parent(), at.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_os_string());
                at = parent;
            }
            _ => return path.to_path_buf(),
        }
    }
}

// `\\?\C:\…` becomes `C:\…`, which the agent and the drive variables read alike.
fn plain(root: &Path) -> PathBuf {
    if let Some(tail) = root.to_str().and_then(|t| t.strip_prefix(r"\\?\"))
        && tail.as_bytes().get(1) == Some(&b':')
    {
        return PathBuf::from(tail);
    }
    root.to_path_buf()
}

fn folder(root: &Path, rel: &str) -> PathBuf {
    let path = rel
        .split('/')
        .fold(root.to_path_buf(), |p, part| p.join(part));
    std::fs::create_dir_all(&path)
        .unwrap_or_else(|e| panic!("could not make {}: {e}", path.display()));
    path
}

fn split_drive(home: &Path) -> (OsString, OsString) {
    let mut parts = home.components();
    if let Some(Component::Prefix(prefix)) = parts.next() {
        return (
            prefix.as_os_str().to_os_string(),
            parts.as_path().as_os_str().to_os_string(),
        );
    }
    (OsString::new(), home.as_os_str().to_os_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_agent_scratch_folder_lies_under_the_root() {
        let root = std::env::temp_dir().join(format!("peroun-agent-tmp-{}", std::process::id()));
        let none = PathBuf::new();
        let env = isolated_agent_env_in(&root, &none, &none);
        let tmp = env
            .iter()
            .find(|(n, _)| n == "CLAUDE_CODE_TMPDIR")
            .map(|(_, v)| PathBuf::from(v))
            .expect("CLAUDE_CODE_TMPDIR is set");
        assert!(tmp.starts_with(&root) && tmp.is_dir());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
