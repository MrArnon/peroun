//! Where each level's files live.

use std::path::{Path, PathBuf};

use peroun_paths::{Env, Os};

/// The agent's config directory, the managed folders in the order the agent reads them, and the
/// project, as given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Roots {
    pub config: PathBuf,
    pub managed: Vec<PathBuf>,
    pub project: Option<PathBuf>,
}

pub fn roots(env: &Env, project: Option<&Path>) -> Roots {
    Roots {
        config: peroun_paths::claude_home(env),
        managed: managed_dirs(env),
        project: project.map(Path::to_path_buf),
    }
}

pub fn managed_dirs(env: &Env) -> Vec<PathBuf> {
    match env.os {
        Os::Macos => vec![PathBuf::from("/Library/Application Support/ClaudeCode")],
        Os::Linux => vec![PathBuf::from("/etc/claude-code")],
        Os::Windows => [
            ("ProgramFiles", "C:\\Program Files"),
            ("ProgramData", "C:\\ProgramData"),
        ]
        .into_iter()
        .map(|(name, fallback)| {
            let base = var_any_case(env, name)
                .filter(|v| !v.is_empty())
                .unwrap_or(fallback);
            PathBuf::from(base).join("ClaudeCode")
        })
        .collect(),
    }
}

fn var_any_case<'a>(env: &'a Env, name: &str) -> Option<&'a str> {
    env.vars.get(name).map(String::as_str).or_else(|| {
        env.vars
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    })
}

/// `<config>/projects/<slug>/memory`, the slug being `project` with every character outside
/// `[A-Za-z0-9-]` replaced by `-`. Callers pass the canonical folder, as the agent resolves links.
pub fn memory_dir(config: &Path, project: &Path) -> PathBuf {
    let text = project.to_string_lossy();
    // The agent names the folder from the plain form, so a canonical Windows path loses its prefix.
    let plain = match text.strip_prefix(r"\\?\UNC\") {
        Some(rest) => format!(r"\\{rest}"),
        None => text.strip_prefix(r"\\?\").unwrap_or(&text).to_string(),
    };
    let slug: String = plain
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect();
    config.join("projects").join(slug).join("memory")
}

#[cfg(test)]
mod memory_dir_tests {
    use super::memory_dir;
    use std::path::Path;

    #[test]
    fn verbatim_and_plain_forms_share_a_folder() {
        let config = Path::new("cfg");
        assert_eq!(
            memory_dir(config, Path::new(r"\\?\C:\Users\fake\work")),
            memory_dir(config, Path::new(r"C:\Users\fake\work"))
        );
        assert_eq!(
            memory_dir(config, Path::new(r"\\?\UNC\host\share\work")),
            memory_dir(config, Path::new(r"\\host\share\work"))
        );
        assert!(
            memory_dir(config, Path::new("/home/someone/work"))
                .ends_with("-home-someone-work/memory")
        );
    }
}
