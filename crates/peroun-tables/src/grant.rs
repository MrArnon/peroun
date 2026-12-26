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

    /// Opens the file again, refused once its path resolves elsewhere or outside the root.
    pub(crate) fn open(&self) -> Result<File, TableError> {
        if let Some(root) = &self.root {
            let real = self
                .path
                .canonicalize()
                .map_err(|_| TableError::Unreadable)?;
            if real != self.path || !real.starts_with(root) {
                return Err(TableError::Unreadable);
            }
        }
        open_regular(&self.path).map_err(|_| TableError::Unreadable)
    }
}
