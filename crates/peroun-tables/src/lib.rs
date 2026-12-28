//! Readers for tabular files: CSV and TSV, spreadsheets and, with the `parquet` feature, Parquet.

use std::path::Path;

#[cfg(feature = "parquet")]
use bytes as _;
#[cfg(test)]
use cap as _;
#[cfg(test)]
use rust_xlsxwriter as _;
#[cfg(test)]
use tempfile as _;

mod api;
mod csv_table;
mod filter;
mod find;
mod grant;
#[cfg(feature = "reader")]
mod isolated;
mod memory_table;
mod model;
mod open;
#[cfg(feature = "parquet")]
mod parquet_table;
#[cfg(feature = "reader")]
pub mod prescan;
mod shared_strings;
mod sheet;
mod sort;
mod zip_guard;

pub use api::*;
pub use csv_table::sniff_delimiter;
pub use model::{Column, ColumnType, Format, Info, Row, TableError, column_name};

use csv_table::CsvTable;
use grant::Grant;
use memory_table::MemoryTable;
#[cfg(feature = "parquet")]
use parquet_table::ParquetTable;
use sheet::SheetTable;
use sort::Keys;

pub const PAGE_MAX: usize = 500;
pub const INDEX_EVERY: u64 = 256;
/// Shown rows a find on a sorted table reads around its start before one pass over the file.
const NEAR_ROWS: u64 = 4 * PAGE_MAX as u64;
pub const SNIFF_BYTES: usize = 64 * 1024;
pub const TYPE_SAMPLE: usize = 200;
pub const SHEET_MAX_CELLS: u64 = 10_000_000;
pub const SHEET_MAX_TEXT_BYTES: u64 = 512 * 1024 * 1024;
pub const SHARED_STRINGS_MAX: u64 = 2_000_000;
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

pub(crate) enum Reader {
    Csv(CsvTable),
    Sheet(SheetTable),
    #[cfg(feature = "parquet")]
    Parquet(ParquetTable),
    Memory(MemoryTable),
}

impl Reader {
    fn rows(&mut self, offset: u64, limit: usize) -> Result<Vec<Row>, TableError> {
        match self {
            Self::Csv(csv) => csv.rows(offset, limit),
            Self::Sheet(sheet) => Ok(sheet.rows(offset, limit)),
            #[cfg(feature = "parquet")]
            Self::Parquet(parquet) => parquet.rows(offset, limit),
            Self::Memory(memory) => Ok(memory.rows(offset, limit)),
        }
    }

    fn rows_at(&mut self, indices: &[u64]) -> Result<Vec<Row>, TableError> {
        match self {
            Self::Csv(csv) => csv.rows_at(indices),
            Self::Sheet(sheet) => Ok(sheet.rows_at(indices)),
            #[cfg(feature = "parquet")]
            Self::Parquet(parquet) => parquet.rows_at(indices),
            Self::Memory(memory) => Ok(memory.rows_at(indices)),
        }
    }

    fn column_values(
        &mut self,
        column: usize,
        limit: u64,
        each: &mut dyn FnMut(Option<&str>),
    ) -> Result<(), TableError> {
        match self {
            Self::Csv(csv) => csv.column_values(column, limit, each),
            #[cfg(feature = "parquet")]
            Self::Parquet(parquet) => parquet.column_values(column, limit, each),
            Self::Memory(memory) => {
                memory.column_values(column, limit, each);
                Ok(())
            }
            Self::Sheet(sheet) => {
                let mut offset = 0;
                while offset < limit {
                    let want =
                        usize::try_from(limit - offset).map_or(PAGE_MAX, |n| n.min(PAGE_MAX));
                    let page = sheet.rows(offset, want);
                    if page.is_empty() {
                        break;
                    }
                    for row in &page {
                        each(row.get(column).and_then(Option::as_deref));
                    }
                    offset += page.len() as u64;
                }
                Ok(())
            }
        }
    }
}

/// The shown order of a sorted table: file row numbers, and the column and direction.
struct Order {
    column: usize,
    descending: bool,
    rows: Vec<u32>,
    /// The shown row of each file row, made on the first find.
    shown: Option<Vec<u32>>,
}

impl Order {
    fn shown(&mut self) -> &[u32] {
        self.shown.get_or_insert_with(|| {
            let mut shown = vec![0_u32; self.rows.len()];
            for (at, &row) in self.rows.iter().enumerate() {
                if let (Some(slot), Ok(at)) = (shown.get_mut(row as usize), u32::try_from(at)) {
                    *slot = at;
                }
            }
            shown
        })
    }
}

/// The shown rows from `offset` of a table in the order `rows`.
fn sorted_rows(
    reader: &mut Reader,
    rows: &[u32],
    offset: u64,
    limit: usize,
) -> Result<Vec<Row>, TableError> {
    let len = rows.len();
    let start = usize::try_from(offset).unwrap_or(len).min(len);
    let end = start.saturating_add(limit).min(len);
    let indices: Vec<u64> = rows[start..end].iter().map(|&r| u64::from(r)).collect();
    reader.rows_at(&indices)
}

/// An open table: a CSV indexed in the background, one sheet of a workbook, or a Parquet file.
pub struct Table {
    reader: Reader,
    order: Option<Order>,
    isolated: bool,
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

    /// `open` for a canonical `path` granted under the canonical folder `root`: every later
    /// read by path is refused once the path resolves elsewhere or outside `root`.
    pub fn open_in(path: &Path, root: &Path) -> Result<Table, TableError> {
        Self::open_grant(&Grant::new(path, Some(root)), SHEET_MAX_CELLS)
    }

    /// `open` with `SHEET_MAX_CELLS` replaced, for tests.
    pub fn open_with_limits(path: &Path, sheet_max_cells: u64) -> Result<Table, TableError> {
        Self::open_grant(&Grant::new(path, None), sheet_max_cells)
    }

    fn open_grant(grant: &Grant, sheet_max_cells: u64) -> Result<Table, TableError> {
        Ok(Table {
            reader: open::reader(grant, sheet_max_cells)?,
            order: None,
            isolated: false,
        })
    }

    /// A table of rows already in memory, such as a query's result.
    pub fn from_rows(columns: Vec<Column>, rows: Vec<Row>, note: Option<String>) -> Table {
        Table {
            reader: Reader::Memory(MemoryTable::new(columns, rows, note)),
            order: None,
            isolated: false,
        }
    }

    pub fn info(&self) -> Info {
        let sort = self.order.as_ref().map(|o| (o.column, o.descending));
        let isolated = self.isolated;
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
                    sort,
                    note: csv_note(csv.stopped(), csv.widened()),
                    isolated,
                    filtered: None,
                    filtering: false,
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
                sort,
                note: None,
                isolated,
                filtered: None,
                filtering: false,
            },
            #[cfg(feature = "parquet")]
            Reader::Parquet(parquet) => Info {
                format: Format::Parquet,
                sheets: Vec::new(),
                sheet: 0,
                columns: parquet.columns(),
                rows: parquet.row_count(),
                counting: false,
                header: true,
                delimiter: None,
                encoding: None,
                sort,
                note: None,
                isolated,
                filtered: None,
                filtering: false,
            },
            Reader::Memory(memory) => Info {
                format: Format::Csv,
                sheets: Vec::new(),
                sheet: 0,
                columns: memory.columns().to_vec(),
                rows: memory.row_count(),
                counting: false,
                header: true,
                delimiter: None,
                encoding: None,
                sort,
                note: memory.note().map(str::to_string),
                isolated,
                filtered: None,
                filtering: false,
            },
        }
    }

    pub fn select_sheet(&mut self, sheet: usize) -> Result<(), TableError> {
        match &mut self.reader {
            Reader::Csv(_) if sheet == 0 => {}
            #[cfg(feature = "parquet")]
            Reader::Parquet(_) if sheet == 0 => {}
            Reader::Memory(_) if sheet == 0 => {}
            Reader::Csv(_) | Reader::Memory(_) => return Err(TableError::Unsupported),
            #[cfg(feature = "parquet")]
            Reader::Parquet(_) => return Err(TableError::Unsupported),
            Reader::Sheet(table) => table.select(sheet)?,
        }
        self.order = None;
        Ok(())
    }

    pub fn set_header(&mut self, header: bool) -> Result<(), TableError> {
        self.order = None;
        match &mut self.reader {
            Reader::Csv(csv) => csv.set_header(header),
            Reader::Sheet(sheet) => sheet.set_header(header),
            #[cfg(feature = "parquet")]
            Reader::Parquet(_) => {}
            Reader::Memory(_) => {}
        }
        Ok(())
    }

    pub fn rows(&mut self, offset: u64, limit: usize) -> Result<Vec<Row>, TableError> {
        let limit = limit.min(PAGE_MAX);
        let Self { reader, order, .. } = self;
        match order {
            None => reader.rows(offset, limit),
            Some(order) => sorted_rows(reader, &order.rows, offset, limit),
        }
    }

    /// The file's row number of each shown row from `offset`, as `rows` answers them.
    pub fn row_numbers(&mut self, offset: u64, limit: usize) -> Result<Vec<u64>, TableError> {
        let limit = limit.min(PAGE_MAX);
        Ok(match &self.order {
            None => (offset..offset.saturating_add(limit as u64)).collect(),
            Some(order) => {
                let len = order.rows.len();
                let start = usize::try_from(offset).unwrap_or(len).min(len);
                let end = start.saturating_add(limit).min(len);
                order.rows[start..end]
                    .iter()
                    .map(|&r| u64::from(r))
                    .collect()
            }
        })
    }

    pub fn filter(&mut self, filter: Option<TableFilter>) -> Result<(), TableError> {
        self.filter_with_limit(filter, FILTER_MAX_ROWS)
    }

    /// `filter` with `FILTER_MAX_ROWS` replaced by `max_rows`.
    #[doc(hidden)]
    pub fn filter_with_limit(
        &mut self,
        filter: Option<TableFilter>,
        max_rows: u64,
    ) -> Result<(), TableError> {
        filter::apply(self, filter.as_ref(), max_rows)
    }

    pub fn sort(&mut self, column: Option<usize>, descending: bool) -> Result<(), TableError> {
        self.sort_with_limit(column, descending, SORT_MAX_ROWS)
    }

    /// `sort` with `SORT_MAX_ROWS` replaced by `limit`.
    pub fn sort_with_limit(
        &mut self,
        column: Option<usize>,
        descending: bool,
        limit: u64,
    ) -> Result<(), TableError> {
        let Some(column) = column else {
            self.order = None;
            return Ok(());
        };
        self.wait_counted();
        let info = self.info();
        let Some(kind) = info.columns.get(column).map(|c| c.kind) else {
            return Err(TableError::Unsupported);
        };
        self.order = None;
        if info.rows > limit || info.rows > u64::from(u32::MAX) {
            return Err(TableError::TooManyToSort);
        }
        let mut keys = Keys::new(kind, info.rows);
        let mut failed = Ok(());
        self.reader.column_values(column, info.rows, &mut |value| {
            if failed.is_ok() {
                failed = keys.push(value);
            }
        })?;
        failed?;
        while (keys.len() as u64) < info.rows {
            keys.push(None)?;
        }
        self.order = Some(Order {
            column,
            descending,
            rows: keys.order(descending),
            shown: None,
        });
        Ok(())
    }

    /// The next cell holding `query` in the shown order, from the cell after `from` (before it
    /// when `backwards`), or from the first (last) cell; `None` at the end, without wrapping.
    pub fn find(
        &mut self,
        query: &str,
        from: Option<(u64, usize)>,
        backwards: bool,
    ) -> Result<Option<(u64, usize)>, TableError> {
        if query.is_empty() {
            return Ok(None);
        }
        if backwards {
            self.wait_counted();
        }
        let total = self.info().rows;
        let Self { reader, order, .. } = self;
        if let Some(order) = order {
            // Rows near `from` are read through the order first, so a near hit does not read
            // the whole file. A random CSV read parses about half an index step, so on a smaller
            // CSV the one pass below costs less.
            let total = order.rows.len() as u64;
            let near_first = match reader {
                #[cfg(feature = "parquet")]
                Reader::Parquet(_) => false,
                Reader::Csv(_) => total >= NEAR_ROWS * INDEX_EVERY / 2,
                Reader::Sheet(_) | Reader::Memory(_) => true,
            };
            if near_first {
                let near = find::near(from, backwards, total, NEAR_ROWS);
                let covered = if backwards {
                    near.start == 0
                } else {
                    near.end == total
                };
                let rows = &order.rows;
                let mut read = |o, l| sorted_rows(reader, rows, o, l);
                let hit = find::scan(&mut read, query, from, backwards, &Some, near)?;
                if hit.is_some() || covered {
                    return Ok(hit);
                }
            }
            let shown = order.shown();
            let total = shown.len() as u64;
            let shown = |row: u64| shown.get(usize::try_from(row).ok()?).map(|&r| u64::from(r));
            let mut read = |o, l| reader.rows(o, l);
            return find::scan(&mut read, query, from, backwards, &shown, 0..total);
        }
        match reader {
            _ if !backwards => find::forwards(&mut |o, l| reader.rows(o, l), query, from),
            #[cfg(feature = "parquet")]
            Reader::Parquet(parquet) => {
                let end = from.map_or(total, |(row, _)| row.saturating_add(1).min(total));
                let groups = parquet.groups();
                let mut read = |o, l| parquet.rows(o, l);
                for group in groups.into_iter().rev().filter(|g| g.start < end) {
                    let range = group.start..group.end.min(end);
                    let hit = find::scan(&mut read, query, from, true, &Some, range)?;
                    if hit.is_some() {
                        return Ok(hit);
                    }
                }
                Ok(None)
            }
            _ => find::backwards(&mut |o, l| reader.rows(o, l), query, from, total),
        }
    }

    /// Blocks until the background count ends; for tests and for sorting.
    pub fn wait_counted(&self) {
        if let Reader::Csv(csv) = &self.reader {
            csv.wait_counted();
        }
    }
}
