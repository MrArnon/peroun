#![allow(unsafe_code)]
//! The shell's "Open with" dialog.

#[cfg(windows)]
use std::ffi::OsString;
#[cfg(windows)]
use std::io;
#[cfg(windows)]
use std::os::windows::ffi::OsStrExt;
#[cfg(windows)]
use std::path::Path;

#[cfg(windows)]
use ::windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
#[cfg(windows)]
use ::windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
#[cfg(windows)]
use ::windows::Win32::UI::Shell::{
    OAIF_ALLOW_REGISTRATION, OAIF_EXEC, OPEN_AS_INFO_FLAGS, OPENASINFO, SHOpenWithDialog,
};
#[cfg(windows)]
use ::windows::core::PCWSTR;

/// Shows the dialog for `file` over `parent`, on a thread of its own; `Ok(false)` when cancelled.
#[cfg(windows)]
pub fn open_with_dialog(parent: isize, file: &Path) -> io::Result<bool> {
    let (parent, path, flags) = open_with_info(parent, file);
    if path.is_empty() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    std::thread::spawn(move || show(parent, &path, flags))
        .join()
        .map_err(|_| io::Error::other("the Open with dialog failed"))?
}

/// The parent, the NUL-terminated plain path and the flags [`open_with_dialog`] passes.
#[cfg(windows)]
pub fn open_with_info(parent: isize, file: &Path) -> (isize, Vec<u16>, u32) {
    let path = crate::shell::shell_path(file.as_os_str().encode_wide().collect());
    let flags = OAIF_EXEC.0 | OAIF_ALLOW_REGISTRATION.0;
    (parent, path.unwrap_or_default(), flags.cast_unsigned())
}

#[cfg(windows)]
fn show(parent: isize, path: &[u16], flags: u32) -> io::Result<bool> {
    // SAFETY: the reserved pointer is null, as the call requires; it takes nothing else.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
        .ok()
        .map_err(io::Error::from)?;
    let _apartment = Apartment;
    let info = OPENASINFO {
        pcszFile: PCWSTR(path.as_ptr()),
        pcszClass: PCWSTR::null(),
        oaifInFlags: OPEN_AS_INFO_FLAGS(flags.cast_signed()),
    };
    let window = (parent != 0).then(|| {
        HWND(std::ptr::with_exposed_provenance_mut(
            parent.cast_unsigned(),
        ))
    });
    // SAFETY: `info` and the NUL-terminated `path` it points to outlive the call, which only
    // reads them; the parent is a window handle or none.
    match unsafe { SHOpenWithDialog(window, &raw const info) } {
        Ok(()) => Ok(true),
        Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => Ok(false),
        Err(e) => Err(io::Error::from(e)),
    }
}

/// Ends the COM apartment this thread began.
#[cfg(windows)]
struct Apartment;

#[cfg(windows)]
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: pairs with this thread's successful `CoInitializeEx`, and the dialog's
        // interfaces are released before it drops.
        unsafe { CoUninitialize() };
    }
}

#[cfg(windows)]
pub fn split_command_line(line: &str) -> Vec<OsString> {
    // The system parser's rules: the program name ends at its closing quote or at a blank, with
    // no backslash escapes; later words take `\"` for a quote and `""` for one inside quotes.
    let blank = |c: char| c == ' ' || c == '\t';
    let mut chars = line.trim_start_matches(blank).chars().peekable();
    let mut out = Vec::new();
    if chars.peek().is_none() {
        return out;
    }
    let mut program = String::new();
    if chars.peek() == Some(&'"') {
        chars.next();
        program.extend(chars.by_ref().take_while(|&c| c != '"'));
    } else {
        while let Some(&c) = chars.peek() {
            if blank(c) {
                break;
            }
            program.push(c);
            chars.next();
        }
    }
    out.push(OsString::from(program));
    loop {
        while chars.peek().is_some_and(|&c| blank(c)) {
            chars.next();
        }
        if chars.peek().is_none() {
            return out;
        }
        let mut word = String::new();
        let mut quoted = false;
        while let Some(&c) = chars.peek() {
            match c {
                '\\' => {
                    let mut slashes = 0;
                    while chars.peek() == Some(&'\\') {
                        slashes += 1;
                        chars.next();
                    }
                    if chars.peek() == Some(&'"') {
                        word.extend(std::iter::repeat_n('\\', slashes / 2));
                        if slashes % 2 == 1 {
                            word.push('"');
                            chars.next();
                        }
                    } else {
                        word.extend(std::iter::repeat_n('\\', slashes));
                    }
                }
                '"' => {
                    chars.next();
                    if quoted && chars.peek() == Some(&'"') {
                        word.push('"');
                        chars.next();
                    } else {
                        quoted = !quoted;
                    }
                }
                c if blank(c) && !quoted => break,
                c => {
                    word.push(c);
                    chars.next();
                }
            }
        }
        out.push(OsString::from(word));
    }
}
