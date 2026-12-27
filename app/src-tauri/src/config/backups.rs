//! Backups taken before each config write.

use std::io;
use std::path::{Path, PathBuf};

use super::types::Backup;

pub struct Backups {
    dir: PathBuf,
}

impl Backups {
    pub fn new(dir: PathBuf) -> Backups {
        Backups { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn before(&self, _path: &Path, _now_ms: u64) -> io::Result<()> {
        Err(not_available())
    }

    pub fn list(&self, _path: &Path) -> Vec<Backup> {
        Vec::new()
    }

    pub fn read(&self, _path: &Path, _id: &str) -> io::Result<Vec<u8>> {
        Err(not_available())
    }

    pub fn forget(&self, _path: &Path) -> io::Result<()> {
        Err(not_available())
    }
}

fn not_available() -> io::Error {
    io::Error::new(io::ErrorKind::Unsupported, crate::NOT_AVAILABLE)
}
