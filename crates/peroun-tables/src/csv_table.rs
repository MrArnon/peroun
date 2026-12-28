use std::io::{self, Cursor, Read, Seek, SeekFrom};
use std::sync::Arc;

use csv::ByteRecord;

use crate::SNIFF_BYTES;
use crate::grant::Grant;
use crate::model::{FILE_TOO_LARGE, Row, TableError};

mod index;

pub(crate) use index::CsvTable;

const CANDIDATES: [u8; 4] = *b",\t;|";
const UTF16_MAX_BYTES: u64 = 256 * 1024 * 1024;
const RECORD_MAX_BYTES: u64 = 16 * 1024 * 1024;
pub(crate) const PAGE_MAX_BYTES: usize = 64 * 1024 * 1024;
const BUFFER_BYTES: usize = 64 * 1024;
pub(crate) const SAMPLE_MAX_BYTES: usize = 16 * 1024 * 1024;
const COLUMN_MAX: usize = 16_384;
pub(crate) const CELL_BYTES: usize = size_of::<Option<String>>();

/// The delimiter whose count per line is most consistent, outside quotes, in `sample`.
pub fn sniff_delimiter(sample: &[u8], tsv_name: bool) -> char {
    let preferred = if tsv_name { b'\t' } else { b',' };
    let mut lines: Vec<[usize; 4]> = Vec::new();
    let mut counts = [0usize; 4];
    let mut quoted = false;
    let mut blank = true;
    for &byte in sample {
        match byte {
            b'"' => {
                quoted = !quoted;
                blank = false;
            }
            b'\n' | b'\r' if !quoted => {
                if !blank {
                    lines.push(counts);
                }
                counts = [0; 4];
                blank = true;
            }
            _ if quoted => {}
            _ => {
                if let Some(at) = CANDIDATES.iter().position(|&c| c == byte) {
                    counts[at] += 1;
                }
                if !byte.is_ascii_whitespace() {
                    blank = false;
                }
            }
        }
    }
    if !blank && (sample.len() < SNIFF_BYTES || lines.is_empty()) {
        lines.push(counts);
    }

    let mut best: Option<(usize, usize, u8)> = None;
    for (at, &candidate) in CANDIDATES.iter().enumerate() {
        let mut tally: Vec<(usize, usize)> = Vec::new();
        for line in &lines {
            match tally.iter_mut().find(|(count, _)| *count == line[at]) {
                Some((_, seen)) => *seen += 1,
                None => tally.push((line[at], 1)),
            }
        }
        let Some(&(mode, score)) = tally
            .iter()
            .filter(|(count, _)| *count > 0)
            .max_by_key(|&&(count, seen)| (seen, count))
        else {
            continue;
        };
        let better = match best {
            None => true,
            Some((best_score, best_mode, best_char)) => {
                score > best_score
                    || (score == best_score && candidate == preferred)
                    || (score == best_score && best_char != preferred && mode > best_mode)
            }
        };
        if better {
            best = Some((score, mode, candidate));
        }
    }
    char::from(best.map_or(preferred, |(_, _, c)| c))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Encoding {
    Utf8,
    Utf16,
    Windows1252,
}

pub(crate) const ENCODING_NAMES: [&str; 3] = ["UTF-8", "UTF-16", "Windows-1252"];

impl Encoding {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Utf16 => "UTF-16",
            Self::Windows1252 => "Windows-1252",
        }
    }

    fn decode(self, bytes: &[u8]) -> String {
        match self {
            Self::Windows1252 => encoding_rs::WINDOWS_1252
                .decode_without_bom_handling(bytes)
                .0
                .into_owned(),
            Self::Utf8 | Self::Utf16 => String::from_utf8_lossy(bytes).into_owned(),
        }
    }
}

#[derive(Clone)]
pub(crate) struct Shared(Arc<Vec<u8>>);

impl AsRef<[u8]> for Shared {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

/// Where records are read from: the file itself, or its text transcoded into memory.
#[derive(Clone)]
pub(crate) enum Source {
    File(Grant),
    Memory(Shared),
}

impl Source {
    fn reader_at(&self, position: u64) -> io::Result<Box<dyn Read + Send>> {
        match self {
            Self::File(grant) => {
                let mut file = grant
                    .open()
                    .map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
                file.seek(SeekFrom::Start(position))?;
                Ok(Box::new(file))
            }
            Self::Memory(bytes) => {
                let mut cursor = Cursor::new(bytes.clone());
                cursor.set_position(position);
                Ok(Box::new(cursor))
            }
        }
    }
}

pub(crate) struct Opened {
    pub(crate) source: Source,
    pub(crate) start: u64,
    pub(crate) encoding: Encoding,
    pub(crate) head: Vec<u8>,
}

/// Detects the encoding; UTF-16 is transcoded into memory as UTF-8.
pub(crate) fn open_source(grant: &Grant) -> Result<Opened, TableError> {
    let mut file = grant.open()?;
    let mut head = Vec::with_capacity(SNIFF_BYTES);
    (&mut file)
        .take(SNIFF_BYTES as u64)
        .read_to_end(&mut head)
        .map_err(|_| TableError::Unreadable)?;
    if head.starts_with(&[0xEF, 0xBB, 0xBF]) {
        head.drain(..3);
        return Ok(Opened {
            source: Source::File(grant.clone()),
            start: 3,
            encoding: Encoding::Utf8,
            head,
        });
    }
    let utf16 = if head.starts_with(&[0xFF, 0xFE]) {
        Some(encoding_rs::UTF_16LE)
    } else if head.starts_with(&[0xFE, 0xFF]) {
        Some(encoding_rs::UTF_16BE)
    } else {
        None
    };
    if let Some(codec) = utf16 {
        let len = file.metadata().map_err(|_| TableError::Unreadable)?.len();
        if len > UTF16_MAX_BYTES {
            return Err(TableError::TooLarge(FILE_TOO_LARGE));
        }
        let mut raw = Vec::with_capacity(usize::try_from(len).unwrap_or(0));
        file.seek(SeekFrom::Start(0))
            .map_err(|_| TableError::Unreadable)?;
        file.take(UTF16_MAX_BYTES + 1)
            .read_to_end(&mut raw)
            .map_err(|_| TableError::Unreadable)?;
        if raw.len() as u64 > UTF16_MAX_BYTES {
            return Err(TableError::TooLarge(FILE_TOO_LARGE));
        }
        let text = codec
            .decode_with_bom_removal(&raw)
            .0
            .into_owned()
            .into_bytes();
        drop(raw);
        let head = text[..text.len().min(SNIFF_BYTES)].to_vec();
        let source = Source::Memory(Shared(Arc::new(text)));
        return Ok(Opened {
            source,
            start: 0,
            encoding: Encoding::Utf16,
            head,
        });
    }
    let encoding = match std::str::from_utf8(&head) {
        Ok(_) => Encoding::Utf8,
        Err(error) if error.error_len().is_none() => Encoding::Utf8,
        Err(_) => Encoding::Windows1252,
    };
    Ok(Opened {
        source: Source::File(grant.clone()),
        start: 0,
        encoding,
        head,
    })
}

#[derive(Debug)]
struct RecordTooLong;

impl std::fmt::Display for RecordTooLong {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("record too long")
    }
}

impl std::error::Error for RecordTooLong {}

/// Stops the parser once a record grows past its byte bound, before it allocates more.
struct Capped {
    inner: Box<dyn Read + Send>,
    delivered: u64,
    limit: u64,
}

impl Read for Capped {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.delivered >= self.limit {
            return Err(io::Error::other(RecordTooLong));
        }
        let room = usize::try_from(self.limit - self.delivered).unwrap_or(usize::MAX);
        let take = buf.len().min(room);
        let n = self.inner.read(&mut buf[..take])?;
        self.delivered += n as u64;
        Ok(n)
    }
}

fn map_csv_error(error: csv::Error) -> TableError {
    match error.into_kind() {
        csv::ErrorKind::Io(io)
            if io
                .get_ref()
                .is_some_and(|inner| inner.is::<RecordTooLong>()) =>
        {
            TableError::TooLarge(FILE_TOO_LARGE)
        }
        _ => TableError::Unreadable,
    }
}

/// Reads records forward from a byte position.
pub(crate) struct Records {
    reader: csv::Reader<Capped>,
    record: ByteRecord,
    base: u64,
    encoding: Encoding,
}

impl Records {
    pub(crate) fn open(
        source: &Source,
        position: u64,
        delimiter: u8,
        encoding: Encoding,
    ) -> Result<Self, TableError> {
        let inner = source
            .reader_at(position)
            .map_err(|_| TableError::Unreadable)?;
        let capped = Capped {
            inner,
            delivered: 0,
            limit: 0,
        };
        let reader = csv::ReaderBuilder::new()
            .delimiter(delimiter)
            .has_headers(false)
            .flexible(true)
            .buffer_capacity(BUFFER_BYTES)
            .from_reader(capped);
        Ok(Self {
            reader,
            record: ByteRecord::new(),
            base: position,
            encoding,
        })
    }

    /// Reads the next record and answers its absolute byte position.
    pub(crate) fn next(&mut self) -> Result<Option<u64>, TableError> {
        let start = self.reader.position().byte();
        self.reader.get_mut().limit = start + RECORD_MAX_BYTES + 2 * BUFFER_BYTES as u64;
        match self.reader.read_byte_record(&mut self.record) {
            Ok(true) if self.record.len() > COLUMN_MAX => Err(TableError::TooLarge(FILE_TOO_LARGE)),
            Ok(true) => {
                let at = self.record.position().map_or(start, csv::Position::byte);
                Ok(Some(self.base + at))
            }
            Ok(false) => Ok(None),
            Err(error) => Err(map_csv_error(error)),
        }
    }

    pub(crate) fn width(&self) -> usize {
        self.record.len()
    }

    pub(crate) fn field(&self, column: usize) -> Option<String> {
        self.record
            .get(column)
            .filter(|field| !field.is_empty())
            .map(|field| self.encoding.decode(field))
    }

    pub(crate) fn row(&self) -> Row {
        self.record
            .iter()
            .map(|field| (!field.is_empty()).then(|| self.encoding.decode(field)))
            .collect()
    }
}

pub(crate) fn pad(rows: &mut [Row], width: usize) {
    for row in rows {
        row.resize(width, None);
    }
}

/// Bounds the rows held at once, weighing each as its text plus a cell slot per padded column.
pub(crate) struct Budget {
    limit: usize,
    text: usize,
    width: usize,
    rows: usize,
}

impl Budget {
    pub(crate) fn page(width: usize) -> Self {
        Self::new(PAGE_MAX_BYTES, width)
    }

    pub(crate) fn sample() -> Self {
        Self::new(SAMPLE_MAX_BYTES, 0)
    }

    fn new(limit: usize, width: usize) -> Self {
        Self {
            limit,
            text: 0,
            width,
            rows: 0,
        }
    }

    /// Takes the record just read, unless it would carry the held rows past the limit.
    pub(crate) fn admits(&mut self, records: &Records) -> bool {
        let width = self.width.max(records.width());
        let text = self.text.saturating_add(records.record.as_slice().len());
        let rows = self.rows + 1;
        let cost = text.saturating_add(rows.saturating_mul(width).saturating_mul(CELL_BYTES));
        if self.rows > 0 && cost > self.limit {
            return false;
        }
        (self.text, self.width, self.rows) = (text, width, rows);
        true
    }
}
