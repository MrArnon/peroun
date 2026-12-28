//! Changes made outside Peroun to the files open sessions read.

use std::path::{Path, PathBuf};

use peroun_paths::Env;
use tauri::AppHandle;

use crate::LiveSession;

pub struct Watch {}

impl Watch {
    pub fn new() -> Watch {
        Watch {}
    }

    /// Takes a file Peroun wrote as the new baseline.
    pub fn wrote(&self, _path: &Path) {}

    /// Compares the watched files once; `post(session key, line)` gives a session its notice.
    pub fn poll_with(
        &self,
        _env: &Env,
        _known: &[PathBuf],
        _live: &[LiveSession],
        _post: &dyn Fn(&str, &str),
    ) {
    }
}

impl Default for Watch {
    fn default() -> Watch {
        Watch::new()
    }
}

pub fn start(_app: &AppHandle) {}
