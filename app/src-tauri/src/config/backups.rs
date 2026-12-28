//! Backups taken before each config write: `<dir>/<id>/<ms>[-<n>].bak`, `<id>` the first 16 hex
//! digits of the SHA-256 of the file's canonical path, beside a `path` file naming it.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use peroun_edit::text::hash_hex;

use super::types::{BACKUPS_PER_FILE, Backup, MAX_BACKUP_BYTES};
use super::write::canonical_form;

pub struct Backups {
    dir: PathBuf,
}

// One backup on disk, ordered by `(ms, n)`.
struct Found {
    ms: u64,
    n: u64,
    path: PathBuf,
    bytes: u64,
}

impl Backups {
    pub fn new(dir: PathBuf) -> Backups {
        Backups { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn folder(&self, path: &Path) -> PathBuf {
        let id = hash_hex(canonical(path).to_string_lossy().as_bytes());
        self.dir.join(&id[..16])
    }

    /// Copies the file's bytes, unless it is missing or equal to its newest backup, then prunes.
    pub fn before(&self, path: &Path, now_ms: u64) -> io::Result<()> {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e),
        };
        let folder = self.folder(path);
        private_dir(&self.dir)?;
        private_dir(&folder)?;
        let named = folder.join("path");
        if fs::symlink_metadata(&named).is_err() {
            write_new(&named, canonical(path).to_string_lossy().as_bytes())?;
        }
        let existing = found_in(&folder);
        if let Some(newest) = existing.first()
            && fs::read(&newest.path).is_ok_and(|b| b == bytes)
        {
            return Ok(());
        }
        let made = (0..u64::MAX)
            .map(|n| (n, backup_name(now_ms, n)))
            .find(|(_, name)| fs::symlink_metadata(folder.join(name)).is_err())
            .map(|(n, name)| (n, folder.join(name)))
            .ok_or_else(|| io::Error::other("no free backup name"))?;
        write_new(&made.1, &bytes)?;
        self.prune(&folder, &made.1);
        Ok(())
    }

    // The newest per file are kept, then the oldest of any file go until all fit; never `made`.
    fn prune(&self, folder: &Path, made: &Path) {
        for old in found_in(folder).into_iter().skip(BACKUPS_PER_FILE) {
            if old.path != made {
                let _ = fs::remove_file(&old.path);
            }
        }
        let mut all: Vec<Found> = fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .flat_map(|entry| found_in(&entry.path()))
            .collect();
        all.sort_by_key(|b| (b.ms, b.n));
        let mut total: u64 = all.iter().map(|b| b.bytes).sum();
        for old in all {
            if total <= MAX_BACKUP_BYTES {
                break;
            }
            if old.path != made && fs::remove_file(&old.path).is_ok() {
                total -= old.bytes;
            }
        }
    }

    /// The file's backups, newest first.
    pub fn list(&self, path: &Path) -> Vec<Backup> {
        found_in(&self.folder(path))
            .into_iter()
            .map(|b| Backup {
                id: backup_name(b.ms, b.n).trim_end_matches(".bak").to_string(),
                ms: b.ms,
                bytes: b.bytes,
            })
            .collect()
    }

    pub fn read(&self, path: &Path, id: &str) -> io::Result<Vec<u8>> {
        if parse_id(id).is_none() {
            return Err(io::ErrorKind::NotFound.into());
        }
        let file = self.folder(path).join(format!("{id}.bak"));
        match fs::symlink_metadata(&file) {
            Ok(meta) if meta.is_file() => fs::read(&file),
            _ => Err(io::ErrorKind::NotFound.into()),
        }
    }

    /// Writes `bytes` in place of the backup `id`: a new file in the same folder, renamed over it.
    pub fn replace(&self, path: &Path, id: &str, bytes: &[u8]) -> io::Result<()> {
        if parse_id(id).is_none() {
            return Err(io::ErrorKind::NotFound.into());
        }
        let folder = self.folder(path);
        let file = folder.join(format!("{id}.bak"));
        match fs::symlink_metadata(&file) {
            Ok(meta) if meta.is_file() => {}
            _ => return Err(io::ErrorKind::NotFound.into()),
        }
        let next = folder.join(format!(".{id}.next"));
        let _ = fs::remove_file(&next);
        write_new(&next, bytes)?;
        fs::rename(&next, &file).inspect_err(|_| {
            let _ = fs::remove_file(&next);
        })
    }

    pub fn forget(&self, path: &Path) -> io::Result<()> {
        match fs::remove_dir_all(self.folder(path)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }
}

// A caller may pass a path that is not canonical; key by the canonical one.
fn canonical(path: &Path) -> PathBuf {
    canonical_form(path).unwrap_or_else(|| path.to_path_buf())
}

fn backup_name(ms: u64, n: u64) -> String {
    match n {
        0 => format!("{ms}.bak"),
        n => format!("{ms}-{n}.bak"),
    }
}

fn parse_id(id: &str) -> Option<(u64, u64)> {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    match id.split_once('-') {
        None if digits(id) => Some((id.parse().ok()?, 0)),
        Some((ms, n)) if digits(ms) && digits(n) => Some((ms.parse().ok()?, n.parse().ok()?)),
        _ => None,
    }
}

// The plain backup files of one folder, newest first.
fn found_in(folder: &Path) -> Vec<Found> {
    let mut found: Vec<Found> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            let (ms, n) = parse_id(name.to_str()?.strip_suffix(".bak")?)?;
            let meta = fs::symlink_metadata(entry.path()).ok()?;
            meta.is_file().then(|| Found {
                ms,
                n,
                path: entry.path(),
                bytes: meta.len(),
            })
        })
        .collect();
    found.sort_by_key(|b| std::cmp::Reverse((b.ms, b.n)));
    found
}

fn private_dir(dir: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        builder.mode(0o700);
        builder.create(dir)?;
        // Closed to others; an owner who took away their own write keeps it taken.
        let mode = fs::metadata(dir)?.permissions().mode() & 0o700;
        fs::set_permissions(dir, fs::Permissions::from_mode(mode))
    }
    #[cfg(not(unix))]
    builder.create(dir)
}

fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    if written.is_err() {
        let _ = fs::remove_file(path);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_and_its_other_spellings_share_backups() {
        let tmp = tempfile::tempdir().unwrap();
        let real = fs::canonicalize(tmp.path()).unwrap();
        let file = real.join("sub").join("settings.json");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, b"{}\n").unwrap();
        let backups = Backups::new(real.join("backups"));
        backups.before(&file, 1).unwrap();
        let dotted = real
            .join("sub")
            .join(".")
            .join("..")
            .join("sub")
            .join("settings.json");
        assert_eq!(backups.list(&dotted).len(), 1);
        #[cfg(unix)]
        {
            let link = real.join("link");
            std::os::unix::fs::symlink(real.join("sub"), &link).unwrap();
            assert_eq!(backups.list(&link.join("settings.json")).len(), 1);
        }
        let named = fs::read(backups.folder(&file).join("path")).unwrap();
        assert_eq!(named, file.to_string_lossy().as_bytes());
    }
}
