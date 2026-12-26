use std::fs::File;
use std::io::{BufReader, Cursor, Read, Seek, SeekFrom};

use zip::{ZipArchive, ZipReadOptions};

use crate::slides::{DeckError, MAX_DECK_BYTES, MAX_PART_BYTES, MAX_ZIP_ENTRIES};

const EOCD: [u8; 4] = *b"PK\x05\x06";
const EOCD_LEN: usize = 22;
/// Covers every place a reader looks for the record: the record, a full comment and some slack.
const TAIL: u64 = 1 << 17;

/// An archive whose parts are looked up by name and read within the part and deck bounds.
pub(crate) struct Package {
    archive: ZipArchive<BufReader<File>>,
    remaining: u64,
}

impl Package {
    pub(crate) fn from_file(mut file: File) -> Result<Self, DeckError> {
        if declared_entries(&mut file)? > MAX_ZIP_ENTRIES as u64 {
            return Err(DeckError::TooLarge);
        }
        file.seek(SeekFrom::Start(0))
            .map_err(|_| DeckError::Unreadable)?;
        let archive = ZipArchive::new(BufReader::new(file)).map_err(|_| DeckError::Unreadable)?;
        if archive.len() > MAX_ZIP_ENTRIES {
            return Err(DeckError::TooLarge);
        }
        Ok(Self {
            archive,
            remaining: MAX_DECK_BYTES,
        })
    }

    pub(crate) fn has(&self, name: &str) -> bool {
        self.archive.index_for_name(name).is_some()
    }

    /// A part that must be there, at most `MAX_PART_BYTES` unpacked.
    pub(crate) fn read(&mut self, name: &str) -> Result<Vec<u8>, DeckError> {
        self.read_within(name, MAX_PART_BYTES)?
            .ok_or(DeckError::Unreadable)
    }

    /// `None` when the part is missing or unreadable; over `limit` it is too large.
    fn read_within(&mut self, name: &str, limit: u64) -> Result<Option<Vec<u8>>, DeckError> {
        let Ok(mut part) = self.archive.by_name(name) else {
            return Ok(None);
        };
        let cap = limit.min(self.remaining);
        let mut bytes = Vec::new();
        let read = (&mut part).take(cap + 1).read_to_end(&mut bytes);
        let len = bytes.len() as u64;
        if len > cap {
            return Err(DeckError::TooLarge);
        }
        self.remaining -= len;
        Ok(read.ok().map(|_| bytes))
    }

    /// An optional part at most `limit` unpacked; a larger one is left out.
    pub(crate) fn read_optional(
        &mut self,
        name: &str,
        limit: u64,
    ) -> Result<Option<Vec<u8>>, DeckError> {
        let declared = self
            .archive
            .by_name(name)
            .map(|part| part.size())
            .unwrap_or(0);
        if declared > limit {
            return Ok(None);
        }
        if limit < self.remaining {
            return match self.read_within(name, limit) {
                Err(DeckError::TooLarge) => Ok(None),
                other => other,
            };
        }
        self.read_within(name, limit)
    }
}

pub const MAX_PACKAGE_UNPACKED: u64 = 256 * 1024 * 1024;
pub const MAX_PACKAGE_RATIO: u64 = 100;
/// Parts at most this size may pack more densely than [`MAX_PACKAGE_RATIO`].
pub const PACKAGE_RATIO_FLOOR: u64 = 16 * 1024 * 1024;

/// Unpacked bounds on a document's XML, which the webview holds whole as text and as a tree.
pub const MAX_DOCX_XML_PART: u64 = 32 * 1024 * 1024;
pub const MAX_DOCX_XML_TOTAL: u64 = 64 * 1024 * 1024;

/// Checks an archive held in memory before another reader unpacks it: the entry count, each
/// part's declared size and ratio, and every part streamed against its declared size and the
/// running total.
pub fn check_package(bytes: &[u8]) -> Result<(), DeckError> {
    check_with(bytes, None)
}

/// [`check_package`], with the XML parts also held to [`MAX_DOCX_XML_PART`] each and
/// [`MAX_DOCX_XML_TOTAL`] in all. A part is XML by its name or, whatever it is called, when its
/// text starts with `<`.
pub fn check_docx_package(bytes: &[u8]) -> Result<(), DeckError> {
    check_with(bytes, Some((MAX_DOCX_XML_PART, MAX_DOCX_XML_TOTAL)))
}

fn xml_name(name: &[u8]) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(b".xml") || lower.ends_with(b".rels")
}

#[derive(Clone, Copy, PartialEq)]
enum Text {
    Unknown,
    Xml,
    Other,
}

// A BOM or leading white space leaves the part undecided, and an undecided part counts as XML.
fn sniff(seen: Text, chunk: &[u8]) -> Text {
    if seen != Text::Unknown {
        return seen;
    }
    match chunk
        .iter()
        .find(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n' | 0xEF | 0xBB | 0xBF))
    {
        Some(b'<') => Text::Xml,
        Some(_) => Text::Other,
        None => Text::Unknown,
    }
}

fn check_with(bytes: &[u8], xml: Option<(u64, u64)>) -> Result<(), DeckError> {
    let window = bytes.len().min(TAIL as usize);
    if entries_in_tail(&bytes[bytes.len() - window..])? > MAX_ZIP_ENTRIES as u64 {
        return Err(DeckError::TooLarge);
    }
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|_| DeckError::Unreadable)?;
    if archive.len() > MAX_ZIP_ENTRIES {
        return Err(DeckError::TooLarge);
    }
    one_directory(bytes, &archive)?;
    let (part_cap, xml_cap) = xml.unwrap_or((u64::MAX, u64::MAX));
    let mut sizes = Vec::with_capacity(archive.len());
    let (mut total, mut xml_declared) = (0u64, 0u64);
    for index in 0..archive.len() {
        let entry = archive
            .by_index_data(index)
            .map_err(|_| DeckError::Unreadable)?;
        let (size, packed) = (entry.size(), entry.compressed_size());
        let named_xml = xml.is_some() && xml_name(entry.name_raw());
        total = total.saturating_add(size);
        if named_xml {
            xml_declared = xml_declared.saturating_add(size);
        }
        let dense =
            size > PACKAGE_RATIO_FLOOR && size > packed.max(1).saturating_mul(MAX_PACKAGE_RATIO);
        let xml_over = named_xml && (size > part_cap || xml_declared > xml_cap);
        if total > MAX_PACKAGE_UNPACKED || dense || xml_over {
            return Err(DeckError::TooLarge);
        }
        let text = if named_xml { Text::Xml } else { Text::Unknown };
        sizes.push((entry.is_dir(), size, text));
    }
    let mut buffer = vec![0u8; 64 * 1024];
    let (mut read_total, mut xml_total) = (0u64, 0u64);
    for (index, (is_dir, size, mut text)) in sizes.into_iter().enumerate() {
        if is_dir {
            continue;
        }
        let options = ZipReadOptions::new().ignore_crc32(true);
        let mut part = archive
            .by_index_with_options(index, options)
            .map_err(|_| DeckError::Unreadable)?;
        let mut read: u64 = 0;
        loop {
            // Asking for no more than the declared size makes only an overrun fail past it.
            let room = usize::try_from(size - read.min(size))
                .unwrap_or(usize::MAX)
                .clamp(1, buffer.len());
            let n = match part.read(&mut buffer[..room]) {
                Ok(n) => n,
                Err(_) if read >= size => return Err(DeckError::TooLarge),
                Err(_) => return Err(DeckError::Unreadable),
            };
            if n == 0 {
                break;
            }
            read += n as u64;
            read_total += n as u64;
            if xml.is_some() {
                text = sniff(text, &buffer[..n]);
            }
            let xml_over = xml.is_some()
                && text != Text::Other
                && (read > part_cap || xml_total.saturating_add(read) > xml_cap);
            if read > size || read_total > MAX_PACKAGE_UNPACKED || xml_over {
                return Err(DeckError::TooLarge);
            }
        }
        if text != Text::Other {
            xml_total = xml_total.saturating_add(read);
        }
    }
    Ok(())
}

const CENTRAL: [u8; 4] = *b"PK\x01\x02";
const CENTRAL_LEN: usize = 46;

// The webview's reader takes the last end record anywhere in the file and reads central headers
// for as long as their signature repeats, so the package must leave it no other reading.
fn one_directory(bytes: &[u8], archive: &ZipArchive<Cursor<&[u8]>>) -> Result<(), DeckError> {
    if archive.has_duplicate_names() || archive.offset() != 0 {
        return Err(DeckError::Unreadable);
    }
    let end = bytes
        .windows(EOCD.len())
        .rposition(|w| w == EOCD)
        .ok_or(DeckError::Unreadable)?;
    let record = bytes
        .get(end..end + EOCD_LEN)
        .ok_or(DeckError::Unreadable)?;
    let field16 = |i: usize| usize::from(u16::from_le_bytes([record[i], record[i + 1]]));
    let field32 = |i: usize| {
        u32::from_le_bytes([record[i], record[i + 1], record[i + 2], record[i + 3]]) as usize
    };
    let (start, size) = (field32(16), field32(12));
    let consistent = field16(4) == 0
        && field16(6) == 0
        && field16(8) == archive.len()
        && field16(10) == archive.len()
        && end + EOCD_LEN + field16(20) == bytes.len()
        && start.checked_add(size) == Some(end)
        && start as u64 == archive.central_directory_start();
    if !consistent {
        return Err(DeckError::Unreadable);
    }
    let (mut at, mut headers) = (start, 0usize);
    while bytes.get(at..at + CENTRAL.len()) == Some(&CENTRAL[..]) {
        let header = bytes
            .get(at..at + CENTRAL_LEN)
            .ok_or(DeckError::Unreadable)?;
        let len = |i: usize| usize::from(u16::from_le_bytes([header[i], header[i + 1]]));
        at += CENTRAL_LEN + len(28) + len(30) + len(32);
        headers += 1;
        if headers > archive.len() {
            return Err(DeckError::Unreadable);
        }
    }
    if headers == archive.len() {
        Ok(())
    } else {
        Err(DeckError::Unreadable)
    }
}

/// The largest entry count any end-of-central-directory record in the tail declares, read before
/// the archive's directory is parsed. A record that may lead to ZIP64 data is refused: a deck
/// within the entry and file bounds never needs it, and its count is not known here.
fn declared_entries(file: &mut File) -> Result<u64, DeckError> {
    let len = file
        .seek(SeekFrom::End(0))
        .map_err(|_| DeckError::Unreadable)?;
    let window = len.min(TAIL);
    let tail = read_at(file, len - window, window as usize)?;
    entries_in_tail(&tail)
}

fn entries_in_tail(tail: &[u8]) -> Result<u64, DeckError> {
    let mut found: Option<u64> = None;
    for at in (0..=tail.len().saturating_sub(EOCD_LEN)).rev() {
        if tail.len() < at + EOCD_LEN || tail[at..at + 4] != EOCD {
            continue;
        }
        let record = &tail[at..at + EOCD_LEN];
        let field16 = |i: usize| u16::from_le_bytes([record[i], record[i + 1]]);
        let field32 =
            |i: usize| u32::from_le_bytes([record[i], record[i + 1], record[i + 2], record[i + 3]]);
        if at + EOCD_LEN + usize::from(field16(20)) > tail.len() {
            continue;
        }
        let count = field16(10);
        if count == u16::MAX || field32(12) == u32::MAX || field32(16) == u32::MAX {
            return Err(DeckError::TooLarge);
        }
        found = Some(found.map_or(u64::from(count), |seen| seen.max(u64::from(count))));
    }
    found.ok_or(DeckError::Unreadable)
}

fn read_at(file: &mut File, start: u64, len: usize) -> Result<Vec<u8>, DeckError> {
    file.seek(SeekFrom::Start(start))
        .map_err(|_| DeckError::Unreadable)?;
    let mut bytes = vec![0; len];
    file.read_exact(&mut bytes)
        .map_err(|_| DeckError::Unreadable)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use super::*;

    fn eocd(count: u16, size: u32, offset: u32, comment: u16) -> Vec<u8> {
        let mut record = EOCD.to_vec();
        record.extend([0; 4]);
        record.extend(count.to_le_bytes());
        record.extend(count.to_le_bytes());
        record.extend(size.to_le_bytes());
        record.extend(offset.to_le_bytes());
        record.extend(comment.to_le_bytes());
        record
    }

    fn zip64_tail(declared: u64) -> Vec<u8> {
        let mut bytes = b"PK\x06\x06".to_vec();
        bytes.extend(44u64.to_le_bytes());
        bytes.extend([0; 20]);
        bytes.extend(declared.to_le_bytes());
        bytes.extend([0; 16]);
        bytes.extend(b"PK\x06\x07");
        bytes.extend([0; 4]);
        bytes.extend(0u64.to_le_bytes());
        bytes.extend(1u32.to_le_bytes());
        bytes
    }

    #[test]
    fn zip64_hints_are_refused_before_the_directory_is_parsed() {
        for (size, offset) in [(u32::MAX, 0), (0, u32::MAX)] {
            let mut tail = zip64_tail(10_001);
            tail.extend(eocd(5, size, offset, 0));
            assert_eq!(entries_in_tail(&tail), Err(DeckError::TooLarge));
        }
        let mut tail = zip64_tail(3);
        tail.extend(eocd(u16::MAX, 0, 0, 0));
        assert_eq!(entries_in_tail(&tail), Err(DeckError::TooLarge));

        let mut file = tempfile::NamedTempFile::new().unwrap();
        let mut tail = zip64_tail(10_001);
        tail.extend(eocd(5, u32::MAX, 0, 0));
        file.write_all(&tail).unwrap();
        assert!(matches!(
            Package::from_file(File::open(file.path()).unwrap()),
            Err(DeckError::TooLarge)
        ));
    }

    fn package(parts: &[(&str, u64, zip::CompressionMethod)]) -> Vec<u8> {
        use zip::write::{SimpleFileOptions, ZipWriter};
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        let chunk = vec![0u8; 1 << 20];
        for (name, len, method) in parts {
            let options = SimpleFileOptions::default()
                .compression_method(*method)
                .large_file(false);
            writer.start_file(*name, options).unwrap();
            let mut left = *len;
            while left > 0 {
                let n = left.min(chunk.len() as u64) as usize;
                writer.write_all(&chunk[..n]).unwrap();
                left -= n as u64;
            }
        }
        writer.finish().unwrap().into_inner()
    }

    // Rewrites the unpacked size a part's local and central headers declare.
    fn declare_size(bytes: &mut [u8], size: u32) {
        for (sig, at) in [(b"PK\x03\x04", 22), (b"PK\x01\x02", 24)] {
            let start = bytes.windows(4).position(|w| w == sig).unwrap();
            bytes[start + at..start + at + 4].copy_from_slice(&size.to_le_bytes());
        }
    }

    const STORED: zip::CompressionMethod = zip::CompressionMethod::Stored;
    const DEFLATED: zip::CompressionMethod = zip::CompressionMethod::Deflated;

    #[test]
    fn a_plain_package_passes() {
        let bytes = package(&[("word/document.xml", 4096, DEFLATED), ("a.xml", 10, STORED)]);
        assert_eq!(check_package(&bytes), Ok(()));
        assert_eq!(check_package(b"not an archive"), Err(DeckError::Unreadable));
    }

    #[test]
    fn a_dense_part_is_refused() {
        let big = PACKAGE_RATIO_FLOOR + (1 << 20);
        let bytes = package(&[("word/document.xml", big, DEFLATED)]);
        assert!(bytes.len() < 1 << 20);
        assert_eq!(check_package(&bytes), Err(DeckError::TooLarge));
    }

    #[test]
    fn a_declared_total_past_the_bound_is_refused() {
        let mut bytes = package(&[("word/document.xml", 16, STORED)]);
        declare_size(&mut bytes, u32::try_from(MAX_PACKAGE_UNPACKED + 1).unwrap());
        assert_eq!(check_package(&bytes), Err(DeckError::TooLarge));
    }

    #[test]
    fn a_part_that_inflates_past_its_declared_size_is_refused() {
        let mut bytes = package(&[("word/document.xml", 1 << 20, DEFLATED)]);
        declare_size(&mut bytes, 1000);
        assert_eq!(check_package(&bytes), Err(DeckError::TooLarge));
    }

    #[test]
    fn too_many_entries_are_refused() {
        let names: Vec<String> = (0..=MAX_ZIP_ENTRIES).map(|i| format!("p{i}")).collect();
        let parts: Vec<_> = names.iter().map(|n| (n.as_str(), 0, STORED)).collect();
        assert_eq!(check_package(&package(&parts)), Err(DeckError::TooLarge));
    }

    // One varying byte in 64 keeps a part near 18:1, under the dense-part ratio, in little memory.
    fn noisy(parts: &[(&str, &[u8], u64)]) -> Vec<u8> {
        use zip::write::{SimpleFileOptions, ZipWriter};
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        let mut seed: u32 = 1;
        let mut chunk = vec![b'a'; 1 << 16];
        for (name, head, len) in parts {
            let options = SimpleFileOptions::default().compression_method(DEFLATED);
            writer.start_file(*name, options).unwrap();
            writer.write_all(head).unwrap();
            let mut left = *len - head.len() as u64;
            while left > 0 {
                for at in (0..chunk.len()).step_by(64) {
                    seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                    chunk[at] = b'a' + (seed >> 24) as u8 % 26;
                }
                let n = left.min(chunk.len() as u64) as usize;
                writer.write_all(&chunk[..n]).unwrap();
                left -= n as u64;
            }
        }
        writer.finish().unwrap().into_inner()
    }

    const MIB: u64 = 1 << 20;

    #[test]
    fn a_document_xml_part_past_its_bound_is_refused() {
        let bytes = noisy(&[(
            "word/document.xml",
            b"<w:document>",
            MAX_DOCX_XML_PART + MIB,
        )]);
        assert!((bytes.len() as u64) < 4 * MIB);
        assert_eq!(check_package(&bytes), Ok(()));
        assert_eq!(check_docx_package(&bytes), Err(DeckError::TooLarge));
    }

    #[test]
    fn a_document_xml_total_past_its_bound_is_refused() {
        let part = MAX_DOCX_XML_TOTAL / 3 + MIB;
        let parts = [
            ("word/document.xml", &b"<a>"[..], part),
            ("word/styles.xml", &b"<b>"[..], part),
            ("word/_rels/document.xml.rels", &b"<c>"[..], part),
        ];
        let bytes = noisy(&parts);
        assert_eq!(check_package(&bytes), Ok(()));
        assert_eq!(check_docx_package(&bytes), Err(DeckError::TooLarge));
    }

    #[test]
    fn xml_under_another_name_is_counted_and_media_is_not() {
        let disguised = noisy(&[("word/body.bin", b" \n<w:document>", MAX_DOCX_XML_PART + MIB)]);
        assert_eq!(check_package(&disguised), Ok(()));
        assert_eq!(check_docx_package(&disguised), Err(DeckError::TooLarge));

        let media = noisy(&[("word/media/fake.png", b"\x89PNG", MAX_DOCX_XML_PART + MIB)]);
        assert_eq!(check_docx_package(&media), Ok(()));
    }

    fn end_record(bytes: &[u8]) -> usize {
        bytes.windows(4).rposition(|w| w == EOCD).unwrap()
    }

    fn set16(bytes: &mut [u8], at: usize, value: u16) {
        bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }

    #[test]
    fn an_end_record_that_under_counts_its_headers_is_refused() {
        let parts = [
            ("word/a.txt", 5, STORED),
            ("word/document.xml", 1 << 16, DEFLATED),
        ];
        let mut bytes = package(&parts);
        assert_eq!(check_docx_package(&bytes), Ok(()));
        let end = end_record(&bytes);
        set16(&mut bytes, end + 8, 1);
        set16(&mut bytes, end + 10, 1);
        assert_eq!(check_package(&bytes), Err(DeckError::Unreadable));
        assert_eq!(check_docx_package(&bytes), Err(DeckError::Unreadable));
    }

    #[test]
    fn duplicate_part_names_are_refused() {
        let parts = [("word/a.xml", 8, STORED), ("word/b.xml", 8, STORED)];
        let mut bytes = package(&parts);
        let renamed: Vec<usize> = bytes
            .windows(10)
            .enumerate()
            .filter(|(_, w)| *w == b"word/b.xml")
            .map(|(at, _)| at + 5)
            .collect();
        assert_eq!(renamed.len(), 2);
        for at in renamed {
            bytes[at] = b'a';
        }
        assert_eq!(check_docx_package(&bytes), Err(DeckError::Unreadable));
    }

    #[test]
    fn an_end_record_after_the_one_read_is_refused() {
        let bytes = package(&[("word/document.xml", 64, STORED)]);
        let end = end_record(&bytes);
        let mut later = bytes.clone();
        set16(&mut later, end + 20, EOCD_LEN as u16);
        let mut copy = bytes[end..].to_vec();
        set16(&mut copy, 10, 0);
        later.extend(copy);
        assert_eq!(check_docx_package(&later), Err(DeckError::Unreadable));

        let mut trailing = bytes.clone();
        trailing.extend(&bytes[end..]);
        assert_eq!(check_docx_package(&trailing), Err(DeckError::Unreadable));

        let mut prepended = b"junk".to_vec();
        prepended.extend(&bytes);
        assert_eq!(check_docx_package(&prepended), Err(DeckError::Unreadable));
    }

    #[test]
    fn a_match_whose_comment_runs_past_the_end_is_not_a_record() {
        let mut tail = eocd(60_000, 0, 0, 1_000);
        tail.extend([0; 40]);
        tail.extend(eocd(3, 0, 0, 0));
        assert_eq!(entries_in_tail(&tail), Ok(3));

        let mut tail = eocd(9, 0, 0, 4);
        tail.extend(b"note");
        assert_eq!(entries_in_tail(&tail), Ok(9));
        assert_eq!(entries_in_tail(b"no record"), Err(DeckError::Unreadable));
    }
}
