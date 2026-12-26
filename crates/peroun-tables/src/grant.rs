//! The file a table reads, as the app granted it.

use std::fs::{File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use crate::model::TableError;

/// Opens `path` for reading only when the opened handle is a regular file. On Unix the open
/// does not wait, so a file swapped for a FIFO never holds the thread.
pub(crate) fn open_regular(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(nix::libc::O_NONBLOCK);
    }
    let file = options.open(path)?;
    if file.metadata()?.is_file() {
        Ok(file)
    } else {
        Err(io::ErrorKind::InvalidInput.into())
    }
}

/// A table's file and, when the app granted it under one, the folder it must stay inside.
#[derive(Clone, Debug)]
pub(crate) struct Grant {
    path: PathBuf,
    root: Option<PathBuf>,
}

impl Grant {
    pub(crate) fn new(path: &Path, root: Option<&Path>) -> Self {
        Self {
            path: path.to_path_buf(),
            root: root.map(Path::to_path_buf),
        }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// Opens the file again, refused once its path resolves elsewhere or outside the root, or
    /// once the handle opened is not the file the path names.
    pub(crate) fn open(&self) -> Result<File, TableError> {
        self.open_with(open_regular)
    }

    fn open_with(&self, open: impl FnOnce(&Path) -> io::Result<File>) -> Result<File, TableError> {
        let Some(root) = &self.root else {
            return open(&self.path).map_err(|_| TableError::Unreadable);
        };
        self.resolves_in(root)?;
        let file = open(&self.path).map_err(|_| TableError::Unreadable)?;
        self.resolves_in(root)?;
        if same_file(&file, &self.path) {
            Ok(file)
        } else {
            Err(TableError::Unreadable)
        }
    }

    fn resolves_in(&self, root: &Path) -> Result<(), TableError> {
        let real = self
            .path
            .canonicalize()
            .map_err(|_| TableError::Unreadable)?;
        if real == self.path && real.starts_with(root) {
            Ok(())
        } else {
            Err(TableError::Unreadable)
        }
    }
}

#[cfg(unix)]
fn same_file(file: &File, path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (file.metadata(), std::fs::metadata(path)) {
        (Ok(held), Ok(named)) => held.dev() == named.dev() && held.ino() == named.ino(),
        _ => false,
    }
}

// Elsewhere std gives a handle's file identity only through unstable APIs, so only the path is
// checked there.
#[cfg(not(unix))]
fn same_file(_: &File, _: &Path) -> bool {
    true
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use super::*;

    fn granted() -> (tempfile::TempDir, Grant, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().canonicalize().unwrap();
        let root = base.join("root");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("a.csv"), "a\n1\n").unwrap();
        fs::write(base.join("secret.csv"), "fake\n").unwrap();
        let grant = Grant::new(&root.join("a.csv"), Some(&root));
        (dir, grant, base.join("secret.csv"))
    }

    #[test]
    fn a_granted_file_opens() {
        let (_dir, grant, _) = granted();
        assert!(grant.open().is_ok());
    }

    #[test]
    fn a_link_swapped_in_while_opening_is_refused() {
        let (_dir, grant, secret) = granted();
        let opened = grant.open_with(|path| {
            fs::remove_file(path)?;
            symlink(&secret, path)?;
            open_regular(path)
        });
        assert_eq!(opened.err(), Some(TableError::Unreadable));
    }

    #[test]
    fn a_link_swapped_in_and_back_while_opening_is_refused() {
        let (_dir, grant, secret) = granted();
        let opened = grant.open_with(|path| {
            fs::remove_file(path)?;
            symlink(&secret, path)?;
            let file = open_regular(path);
            fs::remove_file(path)?;
            fs::write(path, "a\n1\n")?;
            file
        });
        assert_eq!(opened.err(), Some(TableError::Unreadable));
    }
}
