use std::path::{Path, PathBuf};

use peroun_cli::command::Scope;

use super::errors::JobError;

/// The real, existing folder behind `path`, without Windows' verbatim prefix on drive paths.
pub(crate) fn canonical(path: &Path) -> Option<PathBuf> {
    let real = std::fs::canonicalize(path).ok().filter(|p| p.is_dir())?;
    Some(plain(real))
}

fn plain(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        let text = path.to_string_lossy();
        if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{rest}"));
        }
        if let Some(rest) = text.strip_prefix(r"\\?\")
            && rest.as_bytes().get(1) == Some(&b':')
        {
            return PathBuf::from(rest);
        }
    }
    path
}

/// One spelling per folder for matching records; `extensions.json` may hold any spelling.
pub(crate) fn key(folder: &str) -> String {
    let path = Path::new(folder);
    match path.is_absolute().then(|| canonical(path)).flatten() {
        Some(real) => spelled(&real),
        None => by_text(path),
    }
}

/// A folder that is gone or relative is matched by its tidied text, never resolved.
fn by_text(path: &Path) -> String {
    let tidy = path
        .components()
        .filter(|c| *c != std::path::Component::CurDir)
        .collect();
    spelled(&plain(tidy))
}

/// Windows compares paths without case and with either separator.
fn spelled(path: &Path) -> String {
    let text = path.to_string_lossy().into_owned();
    if cfg!(windows) {
        text.replace('/', r"\").to_lowercase()
    } else {
        text
    }
}

/// Canonical known folders, sorted and without duplicates; entries that do not resolve are left out.
pub(crate) fn known_folders(known: &[PathBuf]) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = known.iter().filter_map(|p| canonical(p)).collect();
    all.sort();
    all.dedup();
    all
}

/// The folder a command runs in: `home` when none is given, else a known folder.
pub(crate) fn resolve(
    folder: Option<&str>,
    scope: Option<Scope>,
    home: &Path,
    known: &[PathBuf],
) -> Result<PathBuf, JobError> {
    let Some(folder) = folder else {
        return match scope {
            Some(Scope::Project | Scope::Local) => {
                Err(JobError::invalid("Choose a folder for this scope"))
            }
            _ => Ok(home.to_path_buf()),
        };
    };
    let path = Path::new(folder);
    if !path.is_absolute() {
        return Err(JobError::unknown_folder());
    }
    let real = canonical(path).ok_or_else(JobError::unknown_folder)?;
    if known_folders(known).contains(&real) {
        Ok(real)
    } else {
        Err(JobError::unknown_folder())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_folder_refused() {
        let home = std::env::temp_dir();
        let known = vec![PathBuf::from(".")];
        assert_eq!(
            resolve(Some("."), None, &home, &known),
            Err(JobError::unknown_folder())
        );
    }

    #[test]
    fn user_scope_without_folder_uses_home() {
        let home = std::env::temp_dir();
        assert_eq!(
            resolve(None, Some(Scope::User), &home, &[]),
            Ok(home.clone())
        );
        assert_eq!(resolve(None, None, &home, &[]), Ok(home));
    }

    #[cfg(windows)]
    #[test]
    fn a_missing_unc_folder_matches_its_plain_spelling() {
        let plain = by_text(Path::new(r"\\host.invalid\share\gone"));
        assert_eq!(plain, r"\\host.invalid\share\gone");
        assert_eq!(
            by_text(Path::new(r"\\?\UNC\HOST.invalid\share\gone\")),
            plain
        );
        assert_ne!(by_text(Path::new(r"\\host.invalid\share\other")), plain);
    }
}
