use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};

pub(crate) const FILE_TOO_LARGE: &str = "This file is too large to show here";
pub(crate) const SHEET_TOO_LARGE: &str = "This sheet is too large to show here";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Format {
    Csv,
    Tsv,
    Xlsx,
    Xlsm,
    Parquet,
    Xls,
    Xlsb,
    Ods,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ColumnType {
    Text,
    Number,
    Date,
    Bool,
    Mixed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Column {
    pub name: String,
    pub kind: ColumnType,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    pub format: Format,
    pub sheets: Vec<String>,
    pub sheet: usize,
    pub columns: Vec<Column>,
    pub rows: u64,
    pub counting: bool,
    pub header: bool,
    pub delimiter: Option<char>,
    pub encoding: Option<&'static str>,
    pub sort: Option<(usize, bool)>,
    pub note: Option<String>,
    pub isolated: bool,
    pub filtered: Option<u64>,
    pub filtering: bool,
}

/// `Info` as read back, with the encoding as one of the names this crate writes.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct InfoWire {
    format: Format,
    sheets: Vec<String>,
    sheet: usize,
    columns: Vec<Column>,
    rows: u64,
    counting: bool,
    header: bool,
    delimiter: Option<char>,
    encoding: Option<String>,
    sort: Option<(usize, bool)>,
    note: Option<String>,
    isolated: bool,
    filtered: Option<u64>,
    filtering: bool,
}

impl<'de> Deserialize<'de> for Info {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Info, D::Error> {
        InfoWire::deserialize(d).map(Info::from)
    }
}

impl From<InfoWire> for Info {
    fn from(w: InfoWire) -> Info {
        let names = crate::csv_table::ENCODING_NAMES;
        Info {
            format: w.format,
            sheets: w.sheets,
            sheet: w.sheet,
            columns: w.columns,
            rows: w.rows,
            counting: w.counting,
            header: w.header,
            delimiter: w.delimiter,
            encoding: w.encoding.and_then(|e| names.into_iter().find(|n| *n == e)),
            sort: w.sort,
            note: w.note,
            isolated: w.isolated,
            filtered: w.filtered,
            filtering: w.filtering,
        }
    }
}

pub type Row = Vec<Option<String>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableError {
    Unreadable,
    TooLarge(&'static str),
    Unsupported,
    UnsupportedCodec,
    TooManyToSort,
}

impl TableError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::Unreadable => "The file could not be read",
            Self::TooLarge(message) => message,
            Self::Unsupported => "This table format is not supported here",
            Self::UnsupportedCodec => "This compression is not supported here",
            Self::TooManyToSort => "Too many rows to sort",
        }
    }
}

impl fmt::Display for TableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for TableError {}

/// Shortest text that reads back as `value`, with an exponent far from 1.
pub(crate) fn float_text(value: f64) -> String {
    let magnitude = value.abs();
    if magnitude != 0.0 && !(1e-5..1e16).contains(&magnitude) {
        format!("{value:e}")
    } else {
        format!("{value}")
    }
}

/// Spreadsheet-style column letters: 0 is `A`, 25 is `Z`, 26 is `AA`.
pub fn column_name(index: usize) -> String {
    let mut n = index + 1;
    let mut letters = Vec::new();
    while n > 0 {
        let rem = (n - 1) % 26;
        letters.push(b'A' + rem as u8);
        n = (n - 1) / 26;
    }
    letters.reverse();
    String::from_utf8(letters).unwrap_or_default()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CellKind {
    Number,
    Date,
    Bool,
    Text,
}

fn is_number(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0;
    if matches!(b.first(), Some(b'+' | b'-')) {
        i = 1;
    }
    let int_start = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    let mut digits = i - int_start;
    if i < b.len() && b[i] == b'.' {
        i += 1;
        let frac_start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        digits += i - frac_start;
    }
    if digits == 0 {
        return false;
    }
    if i < b.len() && matches!(b[i], b'e' | b'E') {
        i += 1;
        if i < b.len() && matches!(b[i], b'+' | b'-') {
            i += 1;
        }
        let exp_start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == exp_start {
            return false;
        }
    }
    i == b.len()
}

fn digits(b: &[u8]) -> bool {
    !b.is_empty() && b.iter().all(u8::is_ascii_digit)
}

fn is_time(b: &[u8]) -> bool {
    let b = b.strip_suffix(b"Z").unwrap_or(b);
    let b = match b.iter().rposition(|&c| c == b'+' || c == b'-') {
        Some(at) if at >= 5 => &b[..at],
        _ => b,
    };
    let (hms, frac) = match b.iter().position(|&c| c == b'.') {
        Some(at) => (&b[..at], Some(&b[at + 1..])),
        None => (b, None),
    };
    let ok_parts = match hms.len() {
        5 => digits(&hms[0..2]) && hms[2] == b':' && digits(&hms[3..5]),
        8 => {
            digits(&hms[0..2])
                && hms[2] == b':'
                && digits(&hms[3..5])
                && hms[5] == b':'
                && digits(&hms[6..8])
        }
        _ => false,
    };
    ok_parts && frac.is_none_or(digits)
}

fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() < 10 {
        return false;
    }
    let date =
        digits(&b[0..4]) && b[4] == b'-' && digits(&b[5..7]) && b[7] == b'-' && digits(&b[8..10]);
    if !date {
        return false;
    }
    match b.get(10) {
        None => true,
        Some(b' ' | b'T') => is_time(&b[11..]),
        Some(_) => false,
    }
}

fn is_bool(s: &str) -> bool {
    s.eq_ignore_ascii_case("true") || s.eq_ignore_ascii_case("false")
}

fn kind_of(s: &str) -> CellKind {
    if is_number(s) {
        CellKind::Number
    } else if is_date(s) {
        CellKind::Date
    } else if is_bool(s) {
        CellKind::Bool
    } else {
        CellKind::Text
    }
}

/// The first row is a header when every cell is non-empty text and no two are equal.
pub(crate) fn looks_like_header(first: &[Option<String>]) -> bool {
    if first.is_empty() {
        return false;
    }
    let mut seen = std::collections::HashSet::new();
    first.iter().all(|cell| match cell {
        Some(text) => kind_of(text) == CellKind::Text && seen.insert(text.as_str()),
        None => false,
    })
}

pub(crate) fn infer_kinds<'a, I>(width: usize, rows: I) -> Vec<ColumnType>
where
    I: IntoIterator<Item = &'a Row>,
{
    let mut seen: Vec<Option<CellKind>> = vec![None; width];
    let mut mixed = vec![false; width];
    let mut text = vec![false; width];
    for row in rows.into_iter().take(crate::TYPE_SAMPLE) {
        for (col, cell) in row.iter().enumerate().take(width) {
            let Some(value) = cell else { continue };
            let kind = kind_of(value);
            if kind == CellKind::Text {
                text[col] = true;
            }
            match seen[col] {
                None => seen[col] = Some(kind),
                Some(previous) if previous != kind => mixed[col] = true,
                Some(_) => {}
            }
        }
    }
    (0..width)
        .map(|col| match seen[col] {
            _ if text[col] => ColumnType::Text,
            _ if mixed[col] => ColumnType::Mixed,
            Some(CellKind::Number) => ColumnType::Number,
            Some(CellKind::Date) => ColumnType::Date,
            Some(CellKind::Bool) => ColumnType::Bool,
            Some(CellKind::Text) | None => ColumnType::Text,
        })
        .collect()
}

/// Column names from the header row (letters where a cell is empty) or letters alone.
pub(crate) fn column_names(width: usize, header: Option<&Row>) -> Vec<String> {
    (0..width)
        .map(|col| {
            header
                .and_then(|row| row.get(col).cloned().flatten())
                .unwrap_or_else(|| column_name(col))
        })
        .collect()
}

pub(crate) fn columns(width: usize, header: Option<&Row>, sample: &[Row]) -> Vec<Column> {
    column_names(width, header)
        .into_iter()
        .zip(infer_kinds(width, sample))
        .map(|(name, kind)| Column { name, kind })
        .collect()
}
