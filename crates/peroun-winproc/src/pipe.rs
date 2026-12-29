#![allow(unsafe_code)]

//! A local named pipe that only the current user may open, read one client at a time.

use std::cell::Cell;
use std::ffi::{OsStr, c_void};
use std::fs::File;
use std::io::{self, Read};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr;
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    ERROR_BROKEN_PIPE, ERROR_NO_DATA, ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE, LocalFree,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
    TokenUser,
};
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_INBOUND};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT, PeekNamedPipe,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

const IN_BUFFER: u32 = 1_024;
const POLL: Duration = Duration::from_millis(5);

fn failed(call: &str) -> io::Error {
    named(call, io::Error::last_os_error())
}

fn named(call: &str, err: io::Error) -> io::Error {
    io::Error::new(err.kind(), format!("{call}: {err}"))
}

/// Memory the system allocated for the caller with `LocalAlloc`, kept as an address so the
/// listener is `Send` without an `unsafe impl`.
struct Local(usize);

impl Local {
    fn new(raw: *mut c_void) -> Local {
        Local(raw.expose_provenance())
    }

    fn ptr(&self) -> *mut c_void {
        ptr::with_exposed_provenance_mut(self.0)
    }
}

impl Drop for Local {
    fn drop(&mut self) {
        // SAFETY: the address is memory the system allocated for this value alone, which is
        // neither `Clone` nor `Copy`, so it is freed exactly once.
        let _ = unsafe { LocalFree(self.ptr()) };
    }
}

/// Owns a handle a call answered through an out pointer; `None` for null.
fn owned(raw: HANDLE) -> Option<OwnedHandle> {
    if raw.is_null() || raw == INVALID_HANDLE_VALUE {
        return None;
    }
    // SAFETY: `raw` is an open handle the call just answered, which nothing else owns.
    Some(unsafe { OwnedHandle::from_raw_handle(raw) })
}

/// The current user's security identifier, as text (`S-1-5-21-…`).
fn user_sid() -> io::Result<String> {
    // SAFETY: the call takes nothing and answers the process's pseudo handle, which needs no
    // closing.
    let me = unsafe { GetCurrentProcess() };
    let mut handle: HANDLE = ptr::null_mut();
    // SAFETY: `me` is valid for the whole process; the pointer is to `handle`, a live local the
    // call only writes.
    if unsafe { OpenProcessToken(me, TOKEN_QUERY, &raw mut handle) } == 0 {
        return Err(failed("OpenProcessToken"));
    }
    let token = owned(handle).ok_or_else(|| failed("OpenProcessToken"))?;
    let mut len = 0_u32;
    // SAFETY: `token` is open with `TOKEN_QUERY` and outlives the call; a null buffer of length
    // zero asks only for the size, written into `len`, a live local.
    let _ = unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            ptr::null_mut(),
            0,
            &raw mut len,
        )
    };
    let bytes = usize::try_from(len).map_err(|_| failed("GetTokenInformation"))?;
    if bytes < size_of::<TOKEN_USER>() {
        return Err(failed("GetTokenInformation"));
    }
    // Words, so the buffer is aligned for `TOKEN_USER`.
    let mut buf = vec![0_u64; bytes.div_ceil(8)];
    // SAFETY: `token` is open with `TOKEN_QUERY` and outlives the call; the buffer is live, at
    // least `len` bytes long, and the call only writes it and `len`.
    let ok = unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            buf.as_mut_ptr().cast(),
            len,
            &raw mut len,
        )
    };
    if ok == 0 {
        return Err(failed("GetTokenInformation"));
    }
    // SAFETY: the call wrote a `TOKEN_USER` at the start of `buf`, which is aligned for it and
    // at least its size.
    let user = unsafe { buf.as_ptr().cast::<TOKEN_USER>().read() };
    let mut text: *mut u16 = ptr::null_mut();
    // SAFETY: `user.User.Sid` points into `buf`, alive for the call; the pointer is to `text`, a
    // live local the call writes with a string it allocates.
    if unsafe { ConvertSidToStringSidW(user.User.Sid, &raw mut text) } == 0 {
        return Err(failed("ConvertSidToStringSidW"));
    }
    let text = Local::new(text.cast());
    // SAFETY: `text` holds the zero-ended string the call allocated, alive until `text` drops.
    unsafe { windows::core::PCWSTR(text.ptr().cast()).to_string() }
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// A descriptor whose only entry grants all access to the current user, inheriting none.
fn user_only() -> io::Result<Local> {
    let sddl: Vec<u16> = format!("D:P(A;;GA;;;{})", user_sid()?)
        .encode_utf16()
        .chain([0])
        .collect();
    let mut sd: PSECURITY_DESCRIPTOR = ptr::null_mut();
    // SAFETY: `sddl` is a live zero-ended string; the pointer is to `sd`, a live local the call
    // writes with a descriptor it allocates; the size pointer may be null.
    let ok = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            SDDL_REVISION_1,
            &raw mut sd,
            ptr::null_mut(),
        )
    };
    if ok == 0 || sd.is_null() {
        return Err(failed(
            "ConvertStringSecurityDescriptorToSecurityDescriptorW",
        ));
    }
    Ok(Local::new(sd))
}

/// A named pipe only the current user may open, refusing remote clients; each accepted client
/// gets its own instance.
pub struct PipeListener {
    name: Vec<u16>,
    descriptor: Local,
    pending: Option<OwnedHandle>,
}

impl PipeListener {
    /// Makes the pipe's first instance; fails when another process holds the name already.
    pub fn bind(name: &OsStr) -> io::Result<PipeListener> {
        let mut listener = PipeListener {
            name: name.encode_wide().chain([0]).collect(),
            descriptor: user_only()?,
            pending: None,
        };
        listener.pending = Some(listener.instance(true)?);
        Ok(listener)
    }

    fn instance(&self, first: bool) -> io::Result<OwnedHandle> {
        let attributes = SECURITY_ATTRIBUTES {
            nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).unwrap_or(u32::MAX),
            lpSecurityDescriptor: self.descriptor.ptr(),
            bInheritHandle: 0,
        };
        let only = if first {
            FILE_FLAG_FIRST_PIPE_INSTANCE
        } else {
            0
        };
        let open = PIPE_ACCESS_INBOUND | only;
        let mode = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
        // SAFETY: `name` is a live zero-ended string; `attributes` is a live local whose
        // descriptor `self.descriptor` keeps alive; the call only reads both.
        let raw = unsafe {
            CreateNamedPipeW(
                self.name.as_ptr(),
                open,
                mode,
                PIPE_UNLIMITED_INSTANCES,
                0,
                IN_BUFFER,
                0,
                &raw const attributes,
            )
        };
        owned(raw).ok_or_else(|| failed("CreateNamedPipeW"))
    }

    /// Waits for the next client, with another instance ready for the one after it.
    pub fn accept(&mut self) -> io::Result<PipeStream> {
        let pipe = match self.pending.take() {
            Some(pipe) => pipe,
            None => self.instance(false)?,
        };
        // SAFETY: `pipe` owns an open instance made without `FILE_FLAG_OVERLAPPED`, so a null
        // `OVERLAPPED` makes the call wait for a client; `pipe` outlives it.
        let ok = unsafe { ConnectNamedPipe(pipe.as_raw_handle(), ptr::null_mut()) };
        let err = (ok == 0).then(io::Error::last_os_error);
        self.pending = self.instance(false).ok();
        // A client that came first answers "connected", or "no data" once it has closed its
        // end; what it wrote can still be read.
        let came_first = [ERROR_PIPE_CONNECTED, ERROR_NO_DATA].map(|c| Some(c.cast_signed()));
        match err {
            Some(e) if !came_first.contains(&e.raw_os_error()) => Err(named("ConnectNamedPipe", e)),
            _ => Ok(PipeStream {
                file: File::from(pipe),
                timeout: Cell::new(None),
            }),
        }
    }
}

/// One client's end of the pipe, read like a file, with an optional read timeout.
pub struct PipeStream {
    file: File,
    timeout: Cell<Option<Duration>>,
}

impl PipeStream {
    pub fn set_read_timeout(&self, timeout: Option<Duration>) {
        self.timeout.set(timeout);
    }

    /// The bytes waiting to be read; `None` once the client has closed its end.
    fn waiting(&self) -> io::Result<Option<u32>> {
        let mut count = 0_u32;
        // SAFETY: `self.file` owns the open instance and outlives the call; a null buffer of
        // length zero reads nothing; the call writes only `count`, a live local.
        let ok = unsafe {
            PeekNamedPipe(
                self.file.as_raw_handle(),
                ptr::null_mut(),
                0,
                ptr::null_mut(),
                &raw mut count,
                ptr::null_mut(),
            )
        };
        if ok != 0 {
            return Ok(Some(count));
        }
        let err = io::Error::last_os_error();
        if err.raw_os_error() == Some(ERROR_BROKEN_PIPE.cast_signed()) {
            Ok(None)
        } else {
            Err(named("PeekNamedPipe", err))
        }
    }
}

impl Read for PipeStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let Some(timeout) = self.timeout.get() else {
            return self.file.read(buf);
        };
        if buf.is_empty() {
            return Ok(0);
        }
        // A synchronous read cannot time out, so it starts only once bytes are waiting.
        let deadline = Instant::now() + timeout;
        loop {
            match self.waiting()? {
                // Bytes the client wrote before it closed are still read; then the end.
                None => return self.file.read(buf),
                Some(0) if Instant::now() >= deadline => {
                    return Err(io::ErrorKind::TimedOut.into());
                }
                Some(0) => thread::sleep(POLL),
                Some(count) => {
                    let n = buf.len().min(usize::try_from(count).unwrap_or(usize::MAX));
                    return self.file.read(&mut buf[..n]);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn name(tag: &str) -> String {
        format!(r"\\.\pipe\peroun-winproc-test-{tag}-{}", std::process::id())
    }

    fn client(name: &str) -> File {
        std::fs::OpenOptions::new().write(true).open(name).unwrap()
    }

    #[test]
    fn a_taken_name_is_refused() {
        let name = name("taken");
        let _first = PipeListener::bind(OsStr::new(&name)).unwrap();
        assert!(PipeListener::bind(OsStr::new(&name)).is_err());
    }

    #[test]
    fn a_client_gone_before_the_accept_is_still_read() {
        let name = name("early");
        let mut listener = PipeListener::bind(OsStr::new(&name)).unwrap();
        let mut c = client(&name);
        c.write_all(b"fake line\n").unwrap();
        drop(c);
        let mut stream = listener.accept().unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut text = Vec::new();
        stream.read_to_end(&mut text).unwrap();
        assert_eq!(text, b"fake line\n");
    }

    #[test]
    fn a_silent_client_times_out() {
        let name = name("silent");
        let mut listener = PipeListener::bind(OsStr::new(&name)).unwrap();
        let _c = client(&name);
        let mut stream = listener.accept().unwrap();
        stream.set_read_timeout(Some(Duration::from_millis(300)));
        let began = Instant::now();
        let err = stream.read(&mut [0_u8; 8]).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::TimedOut);
        assert!(began.elapsed() < Duration::from_secs(5));
        let _next = client(&name);
    }
}
