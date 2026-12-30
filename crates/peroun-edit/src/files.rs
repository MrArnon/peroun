//! Creating, renaming and moving files and folders, and sending them to the Trash.

use std::fs;
use std::path::{Path, PathBuf};

pub const MAX_NAME_BYTES: usize = 255;
pub const MAX_COUNTED: u32 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameError {
    Empty,
    Dots,
    Separator,
    Control,
    Git,
    TooLong,
    Reserved,
    BadChar,
    TrailingDot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileError {
    Exists,
    CrossDevice,
    NotFound,
    NoTrash,
    Unsupported,
    InUse,
    LinkResolved,
    Io,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counted {
    pub items: u32,
    pub capped: bool,
    pub nested_git: bool,
}

const RESERVED: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];
const BAD_CHARS: [char; 7] = ['<', '>', ':', '"', '|', '?', '*'];

/// Whether `name` may be a new file or folder name; `windows_rules` adds that system's rules.
pub fn check_name(name: &str, windows_rules: bool) -> Result<(), NameError> {
    if name.is_empty() {
        return Err(NameError::Empty);
    }
    if name == "." || name == ".." {
        return Err(NameError::Dots);
    }
    if name.contains(['/', '\\']) {
        return Err(NameError::Separator);
    }
    if name.chars().any(char::is_control) {
        return Err(NameError::Control);
    }
    if name.eq_ignore_ascii_case(".git") {
        return Err(NameError::Git);
    }
    if name.len() > MAX_NAME_BYTES {
        return Err(NameError::TooLong);
    }
    if windows_rules {
        if name.contains(BAD_CHARS) {
            return Err(NameError::BadChar);
        }
        if name.ends_with(['.', ' ']) {
            return Err(NameError::TrailingDot);
        }
        if reserved_device(name) {
            return Err(NameError::Reserved);
        }
    }
    Ok(())
}

// `CON`, `com1.txt`: the part before the first dot, in any case, names a device.
fn reserved_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end_matches(' ');
    let upper = stem.to_ascii_uppercase();
    if RESERVED.contains(&upper.as_str()) {
        return true;
    }
    let numbered = |prefix: &str| {
        upper
            .strip_prefix(prefix)
            .is_some_and(|n| matches!(n.as_bytes(), [b'1'..=b'9']))
    };
    numbered("COM") || numbered("LPT")
}

/// Renames or moves `from` to `to`, never replacing what is at `to`; a link moves as the link.
pub fn rename_no_replace(from: &Path, to: &Path) -> Result<(), FileError> {
    rename_no_replace_with(from, to, &flag_rename)
}

/// [`rename_no_replace`] with the no-replace call given: it answers 0 or the system's error
/// number, and a number that says the file system refuses the flag takes the fallback.
pub fn rename_no_replace_with(
    from: &Path,
    to: &Path,
    call: &dyn Fn(&Path, &Path) -> i32,
) -> Result<(), FileError> {
    match call(from, to) {
        0 => Ok(()),
        code if flag_refused(code) => without_the_flag(from, to),
        code => Err(code_error(code)),
    }
}

#[cfg(unix)]
fn flag_refused(code: i32) -> bool {
    code == libc::EINVAL || (cfg!(target_os = "macos") && code == libc::ENOTSUP)
}

// A file system without hard links answers either of these to the link call.
#[cfg(windows)]
fn flag_refused(code: i32) -> bool {
    use windows_sys::Win32::Foundation::{ERROR_INVALID_FUNCTION, ERROR_NOT_SUPPORTED};
    u32::try_from(code).is_ok_and(|c| c == ERROR_INVALID_FUNCTION || c == ERROR_NOT_SUPPORTED)
}

#[cfg(unix)]
fn without_the_flag(from: &Path, to: &Path) -> Result<(), FileError> {
    let meta = fs::symlink_metadata(from).map_err(|e| io_error(&e))?;
    if meta.is_file() {
        rename_by_link(from, to)
    } else {
        Err(FileError::Unsupported)
    }
}

#[cfg(windows)]
fn without_the_flag(_from: &Path, _to: &Path) -> Result<(), FileError> {
    Err(FileError::Unsupported)
}

/// A regular file's new name by a hard link that never follows a link, then the old name removed.
#[cfg(unix)]
pub fn rename_by_link(from: &Path, to: &Path) -> Result<(), FileError> {
    use nix::fcntl::{AT_FDCWD, AtFlags};
    use nix::unistd::linkat;

    linkat(AT_FDCWD, from, AT_FDCWD, to, AtFlags::empty()).map_err(|e| code_error(e as i32))?;
    if let Err(e) = fs::remove_file(from) {
        let _ = fs::remove_file(to);
        return Err(io_error(&e));
    }
    Ok(())
}

#[cfg(unix)]
fn code_error(code: i32) -> FileError {
    match code {
        libc::EEXIST | libc::ENOTEMPTY => FileError::Exists,
        libc::EXDEV => FileError::CrossDevice,
        libc::ENOENT => FileError::NotFound,
        libc::EBUSY | libc::ETXTBSY => FileError::InUse,
        _ => FileError::Io,
    }
}

#[cfg(windows)]
fn code_error(code: i32) -> FileError {
    use windows_sys::Win32::Foundation as w;
    match u32::try_from(code).unwrap_or(u32::MAX) {
        w::ERROR_FILE_EXISTS | w::ERROR_ALREADY_EXISTS => FileError::Exists,
        w::ERROR_NOT_SAME_DEVICE => FileError::CrossDevice,
        w::ERROR_FILE_NOT_FOUND | w::ERROR_PATH_NOT_FOUND => FileError::NotFound,
        w::ERROR_SHARING_VIOLATION | w::ERROR_LOCK_VIOLATION => FileError::InUse,
        _ => FileError::Io,
    }
}

fn io_error(error: &std::io::Error) -> FileError {
    error.raw_os_error().map_or(FileError::Io, code_error)
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn flag_rename(from: &Path, to: &Path) -> i32 {
    use nix::fcntl::{AT_FDCWD, RenameFlags, renameat2};
    match renameat2(AT_FDCWD, from, AT_FDCWD, to, RenameFlags::RENAME_NOREPLACE) {
        Ok(()) => 0,
        Err(e) => e as i32,
    }
}

// The system's no-replace rename (`renamex_np` with `RENAME_EXCL` on macOS) through the
// temporary-file crate, as no code here may call the system directly. Its path object would
// remove the file when dropped, so it is forgotten whatever the answer.
#[cfg(all(unix, not(all(target_os = "linux", target_env = "gnu"))))]
fn flag_rename(from: &Path, to: &Path) -> i32 {
    let held = match tempfile::TempPath::try_from_path(from) {
        Ok(held) => held,
        Err(e) => return e.raw_os_error().unwrap_or(-1),
    };
    match held.persist_noclobber(to) {
        Ok(()) => 0,
        Err(e) => {
            let code = e.error.raw_os_error().unwrap_or(-1);
            std::mem::forget(e.path);
            code
        }
    }
}

// A regular file gets its new name by a hard link, which never replaces a name, and then loses
// the old one. A folder or a link keeps the checked rename: no code here may make the system's
// no-replace call, so a name made between the check and the rename is a same-user race.
#[cfg(windows)]
fn flag_rename(from: &Path, to: &Path) -> i32 {
    use windows_sys::Win32::Foundation::ERROR_ALREADY_EXISTS;
    let code = |e: std::io::Error| e.raw_os_error().unwrap_or(-1);
    let meta = match fs::symlink_metadata(from) {
        Ok(meta) => meta,
        Err(e) => return code(e),
    };
    if meta.is_file() {
        // Held for removal first: a program holding the file without sharing it is told now,
        // not after the link, and none can start to hold it until the old name is gone.
        let held = match removable(from) {
            Ok(held) => held,
            Err(e) => return code(e),
        };
        if let Err(e) = fs::hard_link(from, to) {
            return code(e);
        }
        let answer = match fs::remove_file(from) {
            Ok(()) => 0,
            Err(e) => {
                let _ = fs::remove_file(to);
                code(e)
            }
        };
        drop(held);
        return answer;
    }
    if fs::symlink_metadata(to).is_ok() {
        return ERROR_ALREADY_EXISTS as i32;
    }
    match fs::rename(from, to) {
        Ok(()) => 0,
        Err(e) => code(e),
    }
}

#[cfg(windows)]
fn removable(path: &Path) -> std::io::Result<fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem as f;
    fs::OpenOptions::new()
        .access_mode(f::DELETE)
        .share_mode(f::FILE_SHARE_READ | f::FILE_SHARE_WRITE | f::FILE_SHARE_DELETE)
        .custom_flags(f::FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}

/// Makes the folder at `path`, never replacing what is there, a dangling link included.
pub fn create_folder(path: &Path) -> Result<(), FileError> {
    fs::create_dir(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::AlreadyExists => FileError::Exists,
        std::io::ErrorKind::NotFound => FileError::NotFound,
        _ => io_error(&e),
    })
}

/// The items below `folder` up to `cap`, never following a link, and whether one is a `.git`.
/// A folder that cannot be read counts as capped: not every item was checked.
pub fn count_items(folder: &Path, cap: u32) -> Counted {
    let mut counted = Counted::default();
    let mut folders: Vec<PathBuf> = vec![folder.to_path_buf()];
    while let Some(dir) = folders.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            counted.capped = true;
            continue;
        };
        for entry in entries {
            let Ok(entry) = entry else {
                counted.capped = true;
                continue;
            };
            if counted.items == cap {
                counted.capped = true;
                return counted;
            }
            counted.items += 1;
            let git = entry.file_name().eq_ignore_ascii_case(".git");
            counted.nested_git |= git;
            if !git && entry.file_type().is_ok_and(|t| t.is_dir()) {
                folders.push(entry.path());
            }
        }
    }
    counted
}

pub trait Trash: Send + Sync {
    fn delete(&self, path: &Path) -> Result<(), FileError>;
}

/// The system's own Trash; a link goes as the link, or not at all.
pub struct SystemTrash;

impl Trash for SystemTrash {
    fn delete(&self, path: &Path) -> Result<(), FileError> {
        let link = fs::symlink_metadata(path)
            .map_err(|e| io_error(&e))?
            .file_type()
            .is_symlink();
        system_delete(path).map_err(|e| trash_error(&e, link))
    }
}

// The file manager call, never the default that scripts the file manager app.
#[cfg(target_os = "macos")]
fn system_delete(path: &Path) -> Result<(), trash::Error> {
    use trash::macos::{DeleteMethod, TrashContextExtMacos};
    let mut context = trash::TrashContext::default();
    context.set_delete_method(DeleteMethod::NsFileManager);
    context.delete(path)
}

// The crate starts COM single-threaded, so each call has a thread of its own.
#[cfg(windows)]
fn system_delete(path: &Path) -> Result<(), trash::Error> {
    let path = path.to_path_buf();
    std::thread::spawn(move || trash::delete(path))
        .join()
        .unwrap_or_else(|_| {
            Err(trash::Error::Unknown {
                description: "the Trash call ended".to_string(),
            })
        })
}

#[cfg(all(unix, not(target_os = "macos")))]
fn system_delete(path: &Path) -> Result<(), trash::Error> {
    trash::delete(path)
}

fn trash_error(error: &trash::Error, link: bool) -> FileError {
    match error {
        trash::Error::CouldNotAccess { .. } => FileError::NotFound,
        // The macOS call answers this for every refusal, so it says nothing about the Trash.
        #[cfg(target_os = "macos")]
        trash::Error::Unknown { .. } if link => FileError::LinkResolved,
        #[cfg(target_os = "macos")]
        trash::Error::Unknown { .. } => FileError::Io,
        #[cfg(not(target_os = "macos"))]
        trash::Error::Unknown { .. } => FileError::NoTrash,
        #[cfg(windows)]
        trash::Error::Os { code, .. } => windows_trash_code(*code),
        #[cfg(all(unix, not(target_os = "macos")))]
        trash::Error::FileSystem { source, .. } => match source.raw_os_error() {
            Some(libc::EXDEV) if link => FileError::LinkResolved,
            Some(libc::EXDEV) => FileError::NoTrash,
            _ => io_error(source),
        },
        _ if link => FileError::LinkResolved,
        _ => FileError::Io,
    }
}

// The shell answers with an HRESULT that wraps the system's error number.
#[cfg(windows)]
fn windows_trash_code(code: i32) -> FileError {
    let bits = code as u32;
    let plain = if bits >> 16 == 0x8007 {
        bits & 0xFFFF
    } else {
        bits
    };
    code_error(i32::try_from(plain).unwrap_or(-1))
}

#[cfg(all(test, any(target_os = "macos", windows)))]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn a_refused_macos_trash_call_is_not_a_missing_trash() {
        let refused = || trash::Error::Unknown {
            description: "fake refusal".to_string(),
        };
        assert_eq!(trash_error(&refused(), true), FileError::LinkResolved);
        assert_eq!(trash_error(&refused(), false), FileError::Io);
    }

    #[cfg(windows)]
    #[test]
    fn a_held_file_keeps_its_one_name() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let from = dir.path().join("held.txt");
        let to = dir.path().join("moved.txt");
        fs::write(&from, "fake held\n").unwrap();
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&from)
            .unwrap();
        assert_eq!(rename_no_replace(&from, &to), Err(FileError::InUse));
        drop(held);
        assert!(!to.exists());
        assert_eq!(fs::read_to_string(&from).unwrap(), "fake held\n");
    }

    #[cfg(windows)]
    #[test]
    fn a_read_only_file_is_renamed_whole() {
        let dir = tempfile::tempdir().unwrap();
        let from = dir.path().join("fixed.txt");
        let to = dir.path().join("renamed.txt");
        fs::write(&from, "fake fixed\n").unwrap();
        let mut perms = fs::metadata(&from).unwrap().permissions();
        perms.set_readonly(true);
        fs::set_permissions(&from, perms).unwrap();
        assert_eq!(rename_no_replace(&from, &to), Ok(()));
        assert!(!from.exists());
        assert_eq!(fs::read_to_string(&to).unwrap(), "fake fixed\n");
    }
}
