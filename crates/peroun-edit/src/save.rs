use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::text::{Disk, EditError, Stamp, hash_hex, read_disk, stamp_of};

const TEMP_TRIES: usize = 8;
const STALE_TEMP: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Saved {
    Written(Stamp),
    /// The file changed on disk since it was read: `disk` is what it holds now, or `None` when it
    /// is gone or past the limit.
    Conflict {
        disk: Option<Stamp>,
    },
}

/// Replaces the file at `path` with `bytes` when it still holds the bytes hashed as `base_hash`.
pub fn save(path: &Path, bytes: &[u8], base_hash: &str, limit: u64) -> Result<Saved, EditError> {
    if bytes.len() as u64 > limit {
        return Err(EditError::TooLarge);
    }
    let meta = match unchanged(path, base_hash, limit)? {
        Ok(meta) => meta,
        Err(conflict) => return Ok(conflict),
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.nlink() > 1 {
            return Err(EditError::Linked);
        }
    }
    // A rename in a writable folder would replace a read-only file without an error.
    if read_only(path) {
        return Err(EditError::ReadOnly);
    }
    remove_stale_temps(folder_of(path), STALE_TEMP);
    let (tmp, file) = create_temp(folder_of(path))?;
    let result = write_and_replace(path, &tmp, file, bytes, base_hash, limit, &meta);
    if !matches!(result, Ok(Saved::Written(_))) {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Creates the file at `path` with `bytes`, never replacing one that exists; `private` keeps it
/// to the owner.
pub fn create(path: &Path, bytes: &[u8], private: bool) -> Result<Stamp, EditError> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(nix::fcntl::OFlag::O_NOFOLLOW.bits());
        if private {
            options.mode(0o600);
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    #[cfg(not(unix))]
    let _ = private;
    let mut file = match options.open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::AlreadyExists => return Err(EditError::Exists),
        Err(e) => return Err(io_error(&e)),
    };
    let written = file
        .write_all(bytes)
        .and_then(|()| file.sync_all())
        .and_then(|()| file.metadata());
    drop(file);
    let meta = match written {
        Ok(meta) => meta,
        Err(e) => {
            let _ = fs::remove_file(path);
            return Err(io_error(&e));
        }
    };
    #[cfg(unix)]
    if let Ok(dir) = File::open(folder_of(path)) {
        let _ = dir.sync_all();
    }
    Ok(stamp_of(bytes, &meta))
}

/// Whether this process may not write the file: effective access on Unix, so a file another
/// user owns or without the owner's write bit counts; the read-only attribute elsewhere.
#[cfg(unix)]
pub fn read_only(path: &Path) -> bool {
    use nix::unistd::{AccessFlags, access};
    access(path, AccessFlags::W_OK).is_err()
}

#[cfg(not(unix))]
pub fn read_only(path: &Path) -> bool {
    fs::metadata(path).map_or(true, |meta| meta.permissions().readonly())
}

// The file's metadata when it still has `base_hash`, else the conflict to answer.
fn unchanged(
    path: &Path,
    base_hash: &str,
    limit: u64,
) -> Result<Result<Metadata, Saved>, EditError> {
    match read_disk(path, limit) {
        Disk::Read { bytes, meta } => {
            let disk = stamp_of(&bytes, &meta);
            if disk.hash == base_hash {
                Ok(Ok(meta))
            } else {
                Ok(Err(Saved::Conflict { disk: Some(disk) }))
            }
        }
        Disk::Missing | Disk::TooLarge => Ok(Err(Saved::Conflict { disk: None })),
        Disk::NotRegular | Disk::Failed => Err(EditError::Unreadable),
    }
}

// Temporary files a crash or a kill left between their creation and the rename; a save still
// running is younger than `age`. Only names `create_temp` makes, and only plain files.
fn remove_stale_temps(dir: &Path, age: Duration) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let ours = entry.file_name().to_str().is_some_and(|name| {
            name.strip_prefix(".peroun-")
                .and_then(|rest| rest.strip_suffix(".tmp"))
                .is_some_and(|hex| hex.len() == 16 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        });
        if !ours {
            continue;
        }
        let old = fs::symlink_metadata(entry.path())
            .ok()
            .filter(Metadata::is_file)
            .and_then(|meta| meta.modified().ok())
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|since| since >= age);
        if old {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn create_temp(dir: &Path) -> Result<(PathBuf, File), EditError> {
    for _ in 0..TEMP_TRIES {
        let tmp = dir.join(format!(".peroun-{}.tmp", random_hex()));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        match options.open(&tmp) {
            Ok(file) => return Ok((tmp, file)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(io_error(&e)),
        }
    }
    Err(EditError::Failed)
}

fn folder_of(path: &Path) -> &Path {
    match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    }
}

fn write_and_replace(
    path: &Path,
    tmp: &Path,
    mut file: File,
    bytes: &[u8],
    base_hash: &str,
    limit: u64,
    meta: &Metadata,
) -> Result<Saved, EditError> {
    #[cfg(unix)]
    file.set_permissions(meta.permissions())
        .map_err(|e| io_error(&e))?;
    #[cfg(not(unix))]
    let _ = meta;
    file.write_all(bytes).map_err(|e| io_error(&e))?;
    file.sync_all().map_err(|e| io_error(&e))?;
    drop(file);
    if let Err(conflict) = unchanged(path, base_hash, limit)? {
        return Ok(conflict);
    }
    replace(tmp, path)?;
    #[cfg(unix)]
    if let Ok(dir) = File::open(folder_of(path)) {
        let _ = dir.sync_all();
    }
    Ok(Saved::Written(read_back(path, bytes, limit)))
}

// The written bytes' stamp: bytes another writer put there after the rename are never adopted
// as the base, so the next save conflicts with them.
fn read_back(path: &Path, bytes: &[u8], limit: u64) -> Stamp {
    match read_disk(path, limit) {
        Disk::Read { bytes: disk, meta } if disk == bytes => stamp_of(&disk, &meta),
        Disk::Read { meta, .. } => stamp_of(bytes, &meta),
        _ => match fs::metadata(path) {
            Ok(meta) => stamp_of(bytes, &meta),
            Err(_) => Stamp {
                hash: hash_hex(bytes),
                bytes: bytes.len() as u64,
                modified_ms: 0,
            },
        },
    }
}

#[cfg(not(windows))]
fn replace(tmp: &Path, path: &Path) -> Result<(), EditError> {
    fs::rename(tmp, path).map_err(|e| io_error(&e))
}

#[cfg(windows)]
fn replace(tmp: &Path, path: &Path) -> Result<(), EditError> {
    const ACCESS_DENIED: i32 = 5;
    const SHARING_VIOLATION: i32 = 32;
    const LOCK_VIOLATION: i32 = 33;
    const RETRIES: u32 = 3;
    let mut tries = 0;
    loop {
        match fs::rename(tmp, path) {
            Ok(()) => return Ok(()),
            Err(e)
                if matches!(
                    e.raw_os_error(),
                    Some(ACCESS_DENIED | SHARING_VIOLATION | LOCK_VIOLATION)
                ) =>
            {
                if tries == RETRIES {
                    return Err(EditError::InUse);
                }
                tries += 1;
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(e) => return Err(io_error(&e)),
        }
    }
}

fn io_error(error: &std::io::Error) -> EditError {
    if error.kind() == ErrorKind::PermissionDenied {
        EditError::ReadOnly
    } else {
        EditError::Failed
    }
}

fn random_hex() -> String {
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
    h.write_u128(
        SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    format!("{:016x}", h.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_later_writer_is_not_adopted_as_the_base() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("fake.txt");
        fs::write(&path, b"fake theirs\n").unwrap();
        let stamp = read_back(&path, b"fake mine\n", 1024);
        assert_eq!(stamp.hash, hash_hex(b"fake mine\n"));
        assert_eq!(stamp.bytes, 10);
        fs::write(&path, b"fake mine\n").unwrap();
        assert_eq!(
            read_back(&path, b"fake mine\n", 1024).hash,
            hash_hex(b"fake mine\n")
        );
    }
}
