//! Readers for tabular files: CSV and TSV, spreadsheets and Parquet.

use std::path::Path;

use parquet as _;
use serde_json as _;

#[cfg(test)]
use rust_xlsxwriter as _;
#[cfg(test)]
use tempfile as _;

mod csv_table;
mod model;
mod ods_scan;
mod sheet;
mod zip_guard;

pub use csv_table::sniff_delimiter;
pub use model::{Column, ColumnType, Format, Info, Row, TableError, column_name};

use csv_table::CsvTable;
use sheet::SheetTable;

pub const PAGE_MAX: usize = 500;
pub const INDEX_EVERY: u64 = 256;
pub const SNIFF_BYTES: usize = 64 * 1024;
pub const TYPE_SAMPLE: usize = 200;
pub const SHEET_MAX_CELLS: u64 = 10_000_000;
pub const SHEET_MAX_TEXT_BYTES: u64 = 512 * 1024 * 1024;
pub const WHOLE_SHEET_MAX_CELLS: u64 = 5_000_000;
pub const ZIP_MAX_ENTRIES: usize = 10_000;
pub const ZIP_MAX_UNPACKED: u64 = 256 * 1024 * 1024;
pub const ZIP_MAX_RATIO: u64 = 100;
pub const ZIP_RATIO_FLOOR: u64 = 16 * 1024 * 1024;
pub const SORT_MAX_ROWS: u64 = 5_000_000;

fn csv_note(stopped: bool, widened: bool) -> Option<String> {
    let notes = [
        (stopped, "Counting stopped at a row that could not be read"),
        (widened, "Some rows have more fields than the first rows"),
    ];
    let text: Vec<&str> = notes
        .iter()
        .filter_map(|&(on, text)| on.then_some(text))
        .collect();
    (!text.is_empty()).then(|| text.join(". "))
}

enum Reader {
    Csv(CsvTable),
    Sheet(SheetTable),
}

/// An open table: a CSV indexed in the background, or one sheet of a workbook.
pub struct Table {
    reader: Reader,
}

// Tables are read on worker threads.
const _: fn() = || {
    fn send<T: Send>() {}
    send::<Table>();
};

impl Table {
    pub fn open(path: &Path) -> Result<Table, TableError> {
        Self::open_with_limits(path, SHEET_MAX_CELLS)
    }

    /// `open` with `SHEET_MAX_CELLS` replaced, for tests.
    pub fn open_with_limits(path: &Path, sheet_max_cells: u64) -> Result<Table, TableError> {
        let extension = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();
        let sheet = |format| SheetTable::open(path, format, sheet_max_cells).map(Reader::Sheet);
        let reader = match extension.as_str() {
            "csv" => Reader::Csv(CsvTable::open(path, false)?),
            "tsv" | "tab" => Reader::Csv(CsvTable::open(path, true)?),
            "xlsx" => sheet(Format::Xlsx)?,
            "xlsm" => sheet(Format::Xlsm)?,
            "xlsb" => sheet(Format::Xlsb)?,
            "ods" => sheet(Format::Ods)?,
            _ => return Err(TableError::Unsupported),
        };
        Ok(Table { reader })
    }

    pub fn info(&self) -> Info {
        match &self.reader {
            Reader::Csv(csv) => {
                let (rows, counting) = csv.count();
                let delimiter = csv.delimiter();
                Info {
                    format: if delimiter == '\t' {
                        Format::Tsv
                    } else {
                        Format::Csv
                    },
                    sheets: Vec::new(),
                    sheet: 0,
                    columns: csv.columns(),
                    rows,
                    counting,
                    header: csv.header(),
                    delimiter: Some(delimiter),
                    encoding: Some(csv.encoding()),
                    sort: None,
                    note: csv_note(csv.stopped(), csv.widened()),
                }
            }
            Reader::Sheet(sheet) => Info {
                format: sheet.format(),
                sheets: sheet.sheets().to_vec(),
                sheet: sheet.sheet(),
                columns: sheet.columns(),
                rows: sheet.row_count(),
                counting: false,
                header: sheet.header(),
                delimiter: None,
                encoding: None,
                sort: None,
                note: None,
            },
        }
    }

    pub fn select_sheet(&mut self, sheet: usize) -> Result<(), TableError> {
        match &mut self.reader {
            Reader::Csv(_) if sheet == 0 => Ok(()),
            Reader::Csv(_) => Err(TableError::Unsupported),
            Reader::Sheet(table) => table.select(sheet),
        }
    }

    pub fn set_header(&mut self, header: bool) -> Result<(), TableError> {
        match &mut self.reader {
            Reader::Csv(csv) => csv.set_header(header),
            Reader::Sheet(sheet) => sheet.set_header(header),
        }
        Ok(())
    }

    pub fn rows(&mut self, offset: u64, limit: usize) -> Result<Vec<Row>, TableError> {
        let limit = limit.min(PAGE_MAX);
        match &mut self.reader {
            Reader::Csv(csv) => csv.rows(offset, limit),
            Reader::Sheet(sheet) => Ok(sheet.rows(offset, limit)),
        }
    }

    /// Blocks until the background count ends; for tests and for sorting.
    pub fn wait_counted(&self) {
        if let Reader::Csv(csv) = &self.reader {
            csv.wait_counted();
        }
    }
}
