use std::path::Path;

use super::ViewKind;

pub const TEXT_LIMIT: u64 = 10 * 1024 * 1024;
pub const IMAGE_LIMIT: u64 = 64 * 1024 * 1024;
pub const PDF_LIMIT: u64 = 200 * 1024 * 1024;
pub const DOCX_LIMIT: u64 = 50 * 1024 * 1024;
pub const NOTEBOOK_LIMIT: u64 = 64 * 1024 * 1024;
pub const PPTX_LIMIT: u64 = 200 * 1024 * 1024;
pub const MAX_ZIP_ENTRIES: usize = 10_000;
/// How much of a file `detect` looks at.
pub const HEAD_BYTES: usize = 8 * 1024;

const PDF_WINDOW: usize = 1024;
const ODS_MIME: &[u8] = b"application/vnd.oasis.opendocument.spreadsheet";
const OLE_MAGIC: &[u8] = &[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
const AVIF_BRANDS: &[&[u8]] = &[b"avif", b"avis"];
const HEIC_BRANDS: &[&[u8]] = &[
    b"heic", b"heix", b"heim", b"heis", b"hevc", b"hevx", b"mif1", b"msf1",
];

/// The view a file opens in, from its first bytes and its name. A ZIP file is opened to read
/// its directory.
pub fn detect(path: &Path, head: &[u8]) -> ViewKind {
    if is_pdf(head) {
        return ViewKind::Pdf;
    }
    if image_type(head).is_some() {
        return ViewKind::Image;
    }
    if head.starts_with(b"PK\x03\x04") {
        return zip_kind(path, head);
    }
    if head.starts_with(b"PAR1") {
        return ViewKind::Table;
    }
    if head.starts_with(OLE_MAGIC) {
        return ViewKind::Other;
    }
    match head_text(head) {
        Some(text) => text_kind(path, &text),
        None => ViewKind::Other,
    }
}

pub fn media_type(kind: ViewKind, head: &[u8]) -> Option<&'static str> {
    match kind {
        ViewKind::Image => Some(image_type(head).unwrap_or("image/svg+xml")),
        ViewKind::Pdf => Some("application/pdf"),
        _ => None,
    }
}

/// A hint for the highlighter from the name, not a grammar.
pub fn language_hint(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?.to_ascii_lowercase();
    match name.as_str() {
        "dockerfile" | "containerfile" => return Some("dockerfile".into()),
        "makefile" | "gnumakefile" => return Some("makefile".into()),
        ".gitignore" => return Some("gitignore".into()),
        _ => {}
    }
    let ext = path.extension()?.to_str()?;
    (!ext.is_empty()).then(|| ext.to_ascii_lowercase())
}

pub fn limit_for(kind: ViewKind) -> Option<u64> {
    match kind {
        ViewKind::Code | ViewKind::Markdown | ViewKind::Html => Some(TEXT_LIMIT),
        ViewKind::Image => Some(IMAGE_LIMIT),
        ViewKind::Pdf => Some(PDF_LIMIT),
        ViewKind::Docx => Some(DOCX_LIMIT),
        ViewKind::Notebook => Some(NOTEBOOK_LIMIT),
        ViewKind::Pptx => Some(PPTX_LIMIT),
        ViewKind::Table | ViewKind::Other => None,
    }
}

fn is_pdf(head: &[u8]) -> bool {
    head[..head.len().min(PDF_WINDOW)]
        .windows(5)
        .any(|w| w == b"%PDF-")
}

fn image_type(head: &[u8]) -> Option<&'static str> {
    let at = |offset: usize, magic: &[u8]| head.get(offset..offset + magic.len()) == Some(magic);
    if at(0, b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if at(0, &[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if at(0, b"GIF87a") || at(0, b"GIF89a") {
        Some("image/gif")
    } else if at(0, b"RIFF") && at(8, b"WEBP") {
        Some("image/webp")
    } else if at(0, b"BM") && at(6, &[0, 0, 0, 0]) {
        Some("image/bmp")
    } else if at(0, &[0, 0, 1, 0]) && head.get(4..6).is_some_and(|n| n != [0, 0]) {
        Some("image/x-icon")
    } else if at(0, b"II*\0") || at(0, b"MM\0*") {
        Some("image/tiff")
    } else {
        ftyp_type(head)
    }
}

// The major brand and the compatible brands of an ISO media `ftyp` box.
fn ftyp_type(head: &[u8]) -> Option<&'static str> {
    if head.get(4..8) != Some(b"ftyp") {
        return None;
    }
    let size = u32::from_be_bytes(head.get(0..4)?.try_into().ok()?) as usize;
    let body = head.get(8..size.clamp(12, head.len().max(12)))?;
    let (brands, _) = body.as_chunks::<4>();
    let has = |list: &[&[u8]]| {
        brands
            .iter()
            .enumerate()
            .any(|(i, b)| i != 1 && list.contains(&&b[..]))
    };
    if has(AVIF_BRANDS) {
        Some("image/avif")
    } else if has(HEIC_BRANDS) {
        Some("image/heic")
    } else {
        None
    }
}

fn zip_kind(path: &Path, head: &[u8]) -> ViewKind {
    let Some(names) = zip_names(path) else {
        return ViewKind::Other;
    };
    let has = |part: &str| names.iter().any(|n| n == part);
    if has("word/document.xml") {
        ViewKind::Docx
    } else if has("ppt/presentation.xml") {
        ViewKind::Pptx
    } else if has("xl/workbook.xml") || has("xl/workbook.bin") || first_is_ods(head) {
        ViewKind::Table
    } else {
        ViewKind::Other
    }
}

fn zip_names(path: &Path) -> Option<Vec<String>> {
    let mut file = open_regular(path).ok()?;
    if declared_entries(&mut file)? > MAX_ZIP_ENTRIES {
        return None;
    }
    let archive = zip::ZipArchive::new(std::io::BufReader::new(file)).ok()?;
    if archive.len() > MAX_ZIP_ENTRIES {
        return None;
    }
    Some(
        archive
            .file_names()
            .filter_map(Result::ok)
            .map(String::from)
            .collect(),
    )
}

/// Opens a file for reading only when the opened handle is a regular file. On Unix the open does
/// not wait, so a file swapped for a FIFO after its check never holds a thread.
pub(super) fn open_regular(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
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
        Err(std::io::ErrorKind::InvalidInput.into())
    }
}

// The entry count the end-of-directory record declares, read before the directory itself so a
// forged count never allocates. A ZIP64 count (0xFFFF) is past the limit anyway.
fn declared_entries(file: &mut std::fs::File) -> Option<usize> {
    use std::io::{Read, Seek, SeekFrom};
    const RECORD: u64 = 22;
    let len = file.metadata().ok()?.len();
    let tail = len.min(RECORD + u64::from(u16::MAX));
    file.seek(SeekFrom::Start(len - tail)).ok()?;
    let mut buf = Vec::with_capacity(tail as usize);
    file.by_ref().take(tail).read_to_end(&mut buf).ok()?;
    file.seek(SeekFrom::Start(0)).ok()?;
    let at = buf.windows(4).rposition(|w| w == b"PK\x05\x06")?;
    let count = u16::from_le_bytes(buf.get(at + 10..at + 12)?.try_into().ok()?);
    Some(if count == u16::MAX {
        usize::MAX
    } else {
        usize::from(count)
    })
}

// An OpenDocument spreadsheet stores its type, uncompressed, as the first entry.
fn first_is_ods(head: &[u8]) -> bool {
    let u16_at = |at: usize| {
        head.get(at..at + 2)
            .map(|b| usize::from(u16::from_le_bytes([b[0], b[1]])))
    };
    let (Some(method), Some(name_len), Some(extra_len)) = (u16_at(8), u16_at(26), u16_at(28))
    else {
        return false;
    };
    let Some(size) = head
        .get(18..22)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    else {
        return false;
    };
    let data = 30 + name_len + extra_len;
    method == 0
        && head.get(30..30 + name_len) == Some(b"mimetype")
        && head.get(data..data + size) == Some(ODS_MIME)
}

// The head as text when it is UTF-8, or UTF-16 with a BOM, and holds no NUL. A character cut
// at the end of the head still counts.
fn head_text(head: &[u8]) -> Option<String> {
    let utf16 = |bytes: &[u8], read: fn([u8; 2]) -> u16| {
        let units = utf16_units(bytes, read);
        (!units.contains(&0)).then(|| String::from_utf16_lossy(&units))
    };
    if let Some(rest) = head.strip_prefix(&[0xFF, 0xFE]) {
        return utf16(rest, u16::from_le_bytes);
    }
    if let Some(rest) = head.strip_prefix(&[0xFE, 0xFF]) {
        return utf16(rest, u16::from_be_bytes);
    }
    let bytes = head.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(head);
    if bytes.contains(&0) {
        return None;
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => Some(text.to_string()),
        Err(e) if e.error_len().is_none() => {
            Some(String::from_utf8_lossy(&bytes[..e.valid_up_to()]).into_owned())
        }
        Err(_) => None,
    }
}

pub(super) fn utf16_units(bytes: &[u8], read: fn([u8; 2]) -> u16) -> Vec<u16> {
    bytes.as_chunks::<2>().0.iter().map(|p| read(*p)).collect()
}

fn text_kind(path: &Path, text: &str) -> ViewKind {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    match ext.as_str() {
        "ipynb" if text.trim_start().starts_with('{') => ViewKind::Notebook,
        "svg" if svg_root(text) => ViewKind::Image,
        "csv" | "tsv" | "tab" => ViewKind::Table,
        "md" | "markdown" | "mdown" => ViewKind::Markdown,
        "html" | "htm" | "xhtml" => ViewKind::Html,
        _ => ViewKind::Code,
    }
}

// Whether the first element after the XML prolog (declarations, comments, a doctype) is `svg`.
fn svg_root(text: &str) -> bool {
    let mut rest = text.trim_start();
    loop {
        let skipped = if rest.starts_with("<?") {
            rest.find("?>").map(|i| i + 2)
        } else if rest.starts_with("<!--") {
            rest.find("-->").map(|i| i + 3)
        } else if rest
            .as_bytes()
            .get(..9)
            .is_some_and(|b| b.eq_ignore_ascii_case(b"<!doctype"))
        {
            doctype_end(rest)
        } else {
            break;
        };
        let Some(end) = skipped else {
            return false;
        };
        rest = rest[end..].trim_start();
    }
    let Some(tag) = rest.strip_prefix('<') else {
        return false;
    };
    let name = tag
        .split(|c: char| c.is_whitespace() || c == '/' || c == '>')
        .next()
        .unwrap_or_default();
    name == "svg" || name.ends_with(":svg")
}

fn doctype_end(text: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (i, c) in text.char_indices() {
        match c {
            '[' => depth += 1,
            ']' => depth = depth.saturating_sub(1),
            '>' if depth == 0 => return Some(i + 1),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_with_multibyte_text_after_a_bang_is_code() {
        let text = "<!\u{414}\u{414}\u{414}\u{414}\u{414}";
        assert_eq!(
            detect(Path::new("odd.svg"), text.as_bytes()),
            ViewKind::Code
        );
    }

    #[test]
    fn svg_after_a_doctype_is_an_image() {
        let text = "<!DOCTYPE svg [ <!ENTITY a \"\u{414}\"> ]><svg/>";
        assert_eq!(
            detect(Path::new("ok.svg"), text.as_bytes()),
            ViewKind::Image
        );
    }
}
