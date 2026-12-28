#[cfg(windows)]
use std::ffi::OsString;
#[cfg(windows)]
use std::path::Path;

#[cfg(windows)]
pub fn open_with_dialog(_parent: isize, _file: &Path) -> std::io::Result<bool> {
    Ok(false)
}

#[cfg(windows)]
pub fn open_with_info(_parent: isize, _file: &Path) -> (isize, Vec<u16>, u32) {
    (0, Vec::new(), 0)
}

#[cfg(windows)]
pub fn split_command_line(_line: &str) -> Vec<OsString> {
    Vec::new()
}
