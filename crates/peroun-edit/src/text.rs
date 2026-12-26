use std::borrow::Cow;
use std::fs::{File, Metadata};
use std::io::{ErrorKind, Read};
use std::path::Path;

use sha2::{Digest, Sha256};

/// The viewer's text limit, in bytes.
pub const TEXT_LIMIT: u64 = 10_485_760;

const UTF8_BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];
const UTF16_LE_BOM: [u8; 2] = [0xFF, 0xFE];
const UTF16_BE_BOM: [u8; 2] = [0xFE, 0xFF];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
}

/// The line ends a file had before they were normalised to `\n`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEnds {
    Lf,
    Crlf,
    Mixed,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteEnds {
    Lf,
    Crlf,
}

/// The bytes a file had when it was read: their hash, size and the file's modified time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamp {
    pub hash: String,
    pub bytes: u64,
    pub modified_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded {
    /// With `\n` line ends only.
    pub text: String,
    pub encoding: Encoding,
    /// Some bytes could not be decoded and were replaced.
    pub lossy: bool,
    pub line_ends: LineEnds,
    pub stamp: Stamp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditError {
    Unreadable,
    TooLarge,
    ReadOnly,
    InUse,
    Linked,
    Failed,
}

/// SHA-256 of `bytes` as 64 lower-case hex digits.
pub fn hash_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Reads at most `limit` bytes of a regular file and decodes them as the viewer does.
pub fn load(path: &Path, limit: u64) -> Result<Loaded, EditError> {
    match read_disk(path, limit) {
        Disk::Read { bytes, meta } => Ok(decoded(&bytes, &meta)),
        Disk::TooLarge => Err(EditError::TooLarge),
        Disk::Missing | Disk::NotRegular | Disk::Failed => Err(EditError::Unreadable),
    }
}

/// `text` with `\n` turned into `ends`, in `encoding` with its byte order mark.
pub fn encode(text: &str, encoding: Encoding, ends: WriteEnds) -> Vec<u8> {
    let text = match ends {
        WriteEnds::Lf => Cow::Borrowed(text),
        WriteEnds::Crlf => Cow::Owned(text.replace('\n', "\r\n")),
    };
    match encoding {
        Encoding::Utf8 => text.as_bytes().to_vec(),
        Encoding::Utf8Bom => [&UTF8_BOM[..], text.as_bytes()].concat(),
        Encoding::Utf16Le => utf16_bytes(UTF16_LE_BOM, &text, u16::to_le_bytes),
        Encoding::Utf16Be => utf16_bytes(UTF16_BE_BOM, &text, u16::to_be_bytes),
    }
}

fn utf16_bytes(bom: [u8; 2], text: &str, write: fn(u16) -> [u8; 2]) -> Vec<u8> {
    let mut out = Vec::with_capacity(2 + text.len() * 2);
    out.extend(bom);
    text.encode_utf16().for_each(|u| out.extend(write(u)));
    out
}

/// What reading a file found.
pub(crate) enum Disk {
    Read { bytes: Vec<u8>, meta: Metadata },
    Missing,
    TooLarge,
    NotRegular,
    Failed,
}

pub(crate) fn read_disk(path: &Path, limit: u64) -> Disk {
    match std::fs::metadata(path) {
        Ok(meta) if !meta.is_file() => return Disk::NotRegular,
        Ok(_) => {}
        Err(e) if e.kind() == ErrorKind::NotFound => return Disk::Missing,
        Err(_) => return Disk::Failed,
    }
    let file = match open_regular(path) {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::NotFound => return Disk::Missing,
        Err(_) => return Disk::Failed,
    };
    let Ok(meta) = file.metadata() else {
        return Disk::Failed;
    };
    if !meta.is_file() {
        return Disk::NotRegular;
    }
    let cap = limit.saturating_add(1);
    let mut bytes = Vec::with_capacity(usize::try_from(meta.len().min(cap)).unwrap_or(0));
    if file.take(cap).read_to_end(&mut bytes).is_err() {
        return Disk::Failed;
    }
    if bytes.len() as u64 > limit {
        return Disk::TooLarge;
    }
    Disk::Read { bytes, meta }
}

// Opening a FIFO for reading waits for a writer unless the open is non-blocking. The values are
// the systems' own `O_NONBLOCK`.
#[cfg(any(target_os = "linux", target_os = "android"))]
const NONBLOCK: i32 = 0o4000;
#[cfg(any(
    target_os = "macos",
    target_os = "ios",
    target_os = "freebsd",
    target_os = "netbsd",
    target_os = "openbsd",
    target_os = "dragonfly"
))]
const NONBLOCK: i32 = 0x4;

fn open_regular(path: &Path) -> std::io::Result<File> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(any(
        target_os = "linux",
        target_os = "android",
        target_os = "macos",
        target_os = "ios",
        target_os = "freebsd",
        target_os = "netbsd",
        target_os = "openbsd",
        target_os = "dragonfly"
    ))]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(NONBLOCK);
    }
    options.open(path)
}

pub(crate) fn stamp_of(bytes: &[u8], meta: &Metadata) -> Stamp {
    Stamp {
        hash: hash_hex(bytes),
        bytes: bytes.len() as u64,
        modified_ms: meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX)),
    }
}

pub(crate) fn decoded(bytes: &[u8], meta: &Metadata) -> Loaded {
    let (raw, encoding, lossy) = decode(bytes);
    let line_ends = line_ends(&raw);
    let text = if raw.contains('\r') {
        raw.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        raw
    };
    Loaded {
        text,
        encoding,
        lossy,
        line_ends,
        stamp: stamp_of(bytes, meta),
    }
}

fn decode(bytes: &[u8]) -> (String, Encoding, bool) {
    if let Some(rest) = bytes.strip_prefix(&UTF8_BOM) {
        let (text, lossy) = utf8(rest);
        (text, Encoding::Utf8Bom, lossy)
    } else if let Some(rest) = bytes.strip_prefix(&UTF16_LE_BOM) {
        let (text, lossy) = utf16(rest, u16::from_le_bytes);
        (text, Encoding::Utf16Le, lossy)
    } else if let Some(rest) = bytes.strip_prefix(&UTF16_BE_BOM) {
        let (text, lossy) = utf16(rest, u16::from_be_bytes);
        (text, Encoding::Utf16Be, lossy)
    } else {
        let (text, lossy) = utf8(bytes);
        (text, Encoding::Utf8, lossy)
    }
}

fn utf8(bytes: &[u8]) -> (String, bool) {
    match std::str::from_utf8(bytes) {
        Ok(text) => (text.to_string(), false),
        Err(_) => (String::from_utf8_lossy(bytes).into_owned(), true),
    }
}

fn utf16(bytes: &[u8], read: fn([u8; 2]) -> u16) -> (String, bool) {
    let odd = bytes.len() % 2 == 1;
    let mut bad = odd;
    let units = bytes.as_chunks::<2>().0.iter().map(|p| read(*p));
    let mut text: String = char::decode_utf16(units)
        .map(|c| {
            c.unwrap_or_else(|_| {
                bad = true;
                char::REPLACEMENT_CHARACTER
            })
        })
        .collect();
    if odd {
        text.push(char::REPLACEMENT_CHARACTER);
    }
    (text, bad)
}

fn line_ends(text: &str) -> LineEnds {
    let bytes = text.as_bytes();
    let (mut crlf, mut lf, mut cr) = (false, false, false);
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\r' if bytes.get(i + 1) == Some(&b'\n') => {
                crlf = true;
                i += 1;
            }
            b'\r' => cr = true,
            b'\n' => lf = true,
            _ => {}
        }
        i += 1;
    }
    match (crlf, lf, cr) {
        (false, false, false) => LineEnds::None,
        (true, false, false) => LineEnds::Crlf,
        (false, true, false) => LineEnds::Lf,
        _ => LineEnds::Mixed,
    }
}
