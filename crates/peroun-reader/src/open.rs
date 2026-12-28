//! The one file this reader serves, checked against its granted folder.

use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};

use peroun_tables::{IsolatedFormat, Table, TableError};

fn unreadable() -> String {
    TableError::Unreadable.message().to_string()
}

fn inside(path: &Path, root: &Path) -> Option<PathBuf> {
    if !path.is_absolute() || !root.is_absolute() {
        return None;
    }
    let root = root.canonicalize().ok()?;
    let real = path.canonicalize().ok()?;
    real.starts_with(&root).then_some(root)
}

fn open_regular(path: &Path) -> Option<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(nix::libc::O_NONBLOCK);
    }
    let file = options.open(path).ok()?;
    file.metadata().ok()?.is_file().then_some(file)
}

/// The handle is the entry at `path` itself, not a file a link there points to.
#[cfg(unix)]
fn same_entry(file: &File, path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (file.metadata(), std::fs::symlink_metadata(path)) {
        (Ok(held), Ok(named)) => held.dev() == named.dev() && held.ino() == named.ino(),
        _ => false,
    }
}

#[cfg(not(unix))]
fn same_entry(_: &File, _: &Path) -> bool {
    true
}

/// `path` opened for reading when it is absolute, inside `root` once both are canonical, a
/// regular file, and the entry the path names.
pub fn check(path: &Path, root: &Path) -> Result<File, String> {
    checked(path, root).map(|(file, _)| file)
}

fn checked(path: &Path, root: &Path) -> Result<(File, PathBuf), String> {
    inside(path, root).ok_or_else(unreadable)?;
    let file = open_regular(path).ok_or_else(unreadable)?;
    match inside(path, root) {
        Some(root) if same_entry(&file, path) => Ok((file, root)),
        _ => Err(unreadable()),
    }
}

pub fn open(path: &Path, root: &Path, format: IsolatedFormat) -> Result<Table, String> {
    let (_, root) = checked(path, root)?;
    Table::open_isolated(path, &root, format).map_err(|e| e.message().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_relative_path_is_refused() {
        let root = std::env::temp_dir();
        assert_eq!(
            check(Path::new("a.parquet"), &root).err(),
            Some(unreadable())
        );
        assert_eq!(
            open(Path::new("a.parquet"), &root, IsolatedFormat::Parquet).err(),
            Some(unreadable())
        );
    }
}
