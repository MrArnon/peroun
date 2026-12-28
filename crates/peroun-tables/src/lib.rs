//! Readers for tabular files: CSV and TSV, spreadsheets and, with the `parquet` feature, Parquet.

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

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
use filter::{Matcher, Pass, SortBy, sort_rows};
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

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Reader {
    /// Data rows readable now, and whether a count is still running.
    fn count(&self) -> (u64, bool) {
        match self {
            Self::Csv(csv) => csv.count(),
            Self::Sheet(sheet) => (sheet.row_count(), false),
            #[cfg(feature = "parquet")]
            Self::Parquet(parquet) => (parquet.row_count(), false),
            Self::Memory(memory) => (memory.row_count(), false),
        }
    }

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

/// The shown order of a sorted table, as file row numbers.
struct Order {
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
    reader: Arc<Mutex<Reader>>,
    sort: Option<(usize, bool)>,
    /// The whole file's shown order while sorted and not filtered; a filter holds its own.
    order: Option<Order>,
    pass: Option<Pass>,
    /// The offset and row numbers of the filtered page `rows` served last, so
    /// `row_numbers` pairs with it while the pass reorders its list.
    served: Option<(u64, Vec<u64>)>,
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
        Ok(Self::from_reader(open::reader(grant, sheet_max_cells)?))
    }

    pub(crate) fn from_reader(reader: Reader) -> Table {
        Table {
            reader: Arc::new(Mutex::new(reader)),
            sort: None,
            order: None,
            pass: None,
            served: None,
            isolated: false,
        }
    }

    /// A table of rows already in memory, such as a query's result.
    pub fn from_rows(columns: Vec<Column>, rows: Vec<Row>, note: Option<String>) -> Table {
        Self::from_reader(Reader::Memory(MemoryTable::new(columns, rows, note)))
    }

    pub fn info(&self) -> Info {
        let mut info = self.reader_info();
        if let Some(pass) = &self.pass {
            let found = pass.found();
            if found.failed.is_none() {
                info.filtered = Some(found.rows.len() as u64);
                info.filtering = !found.done;
            }
        }
        info
    }

    fn reader_info(&self) -> Info {
        let sort = self.sort;
        let isolated = self.isolated;
        match &*lock(&self.reader) {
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
        let held = self.pass.as_ref().map(|p| (p.filter.clone(), p.max_rows));
        self.stop_pass();
        let selected = self.select(sheet);
        match (&selected, held) {
            (Ok(()), _) => self.reset(),
            (Err(_), Some((filter, max_rows))) => {
                if self.start_pass(filter, max_rows).is_err() {
                    self.restore_order();
                }
            }
            (Err(_), None) => self.restore_order(),
        }
        selected
    }

    fn select(&mut self, sheet: usize) -> Result<(), TableError> {
        match &mut *lock(&self.reader) {
            Reader::Csv(_) if sheet == 0 => {}
            #[cfg(feature = "parquet")]
            Reader::Parquet(_) if sheet == 0 => {}
            Reader::Memory(_) if sheet == 0 => {}
            Reader::Csv(_) | Reader::Memory(_) => return Err(TableError::Unsupported),
            #[cfg(feature = "parquet")]
            Reader::Parquet(_) => return Err(TableError::Unsupported),
            Reader::Sheet(table) => table.select(sheet)?,
        }
        Ok(())
    }

    pub fn set_header(&mut self, header: bool) -> Result<(), TableError> {
        self.reset();
        match &mut *lock(&self.reader) {
            Reader::Csv(csv) => csv.set_header(header),
            Reader::Sheet(sheet) => sheet.set_header(header),
            #[cfg(feature = "parquet")]
            Reader::Parquet(_) => {}
            Reader::Memory(_) => {}
        }
        Ok(())
    }

    /// Drops the sort and the filter, stopping its pass first.
    fn reset(&mut self) {
        self.stop_pass();
        self.sort = None;
        self.order = None;
    }

    fn stop_pass(&mut self) {
        self.served = None;
        if let Some(mut pass) = self.pass.take() {
            pass.stop();
        }
    }

    /// Answers a pass's failure once, dropping its filter.
    fn take_failure(&mut self) -> Result<(), TableError> {
        let failed = self.pass.as_ref().and_then(|p| p.found().failed.clone());
        match failed {
            None => Ok(()),
            Some(error) => {
                self.stop_pass();
                self.restore_order();
                Err(error)
            }
        }
    }

    pub fn rows(&mut self, offset: u64, limit: usize) -> Result<Vec<Row>, TableError> {
        self.take_failure()?;
        let limit = limit.min(PAGE_MAX);
        if let Some(pass) = &self.pass {
            let mut indices = pass.slice(offset, limit);
            let rows = lock(&self.reader).rows_at(&indices)?;
            indices.truncate(rows.len());
            self.served = Some((offset, indices));
            return Ok(rows);
        }
        let reader = &mut *lock(&self.reader);
        match &self.order {
            None => reader.rows(offset, limit),
            Some(order) => sorted_rows(reader, &order.rows, offset, limit),
        }
    }

    /// The file's row number of each shown row from `offset`, as `rows` answers them.
    /// While filtered, a call right after `rows` at the same offset answers that page's numbers.
    pub fn row_numbers(&mut self, offset: u64, limit: usize) -> Result<Vec<u64>, TableError> {
        self.take_failure()?;
        let limit = limit.min(PAGE_MAX);
        if let Some(pass) = &self.pass {
            return Ok(match self.served.take() {
                Some((at, mut numbers)) if at == offset && limit <= numbers.len() => {
                    numbers.truncate(limit);
                    numbers
                }
                _ => pass.slice(offset, limit),
            });
        }
        Ok(match &self.order {
            None => {
                let (rows, counting) = lock(&self.reader).count();
                let end = offset.saturating_add(limit as u64);
                (offset..if counting { end } else { end.min(rows) }).collect()
            }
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
        let Some(filter) = filter else {
            self.clear_filter();
            return Ok(());
        };
        self.start_pass(filter, max_rows)
    }

    /// Checks `filter` and starts its pass, after the running one has ended.
    fn start_pass(&mut self, filter: TableFilter, max_rows: u64) -> Result<(), TableError> {
        let info = self.reader_info();
        let Some(matcher) = Matcher::new(&filter, &info.columns)? else {
            self.clear_filter();
            return Ok(());
        };
        if info.rows > max_rows {
            return Err(TableError::TooLarge(FILTER_TOO_MANY));
        }
        let by: Option<SortBy> = self.sort.and_then(|(column, descending)| {
            Some((column, info.columns.get(column)?.kind, descending))
        });
        self.stop_pass();
        self.order = None;
        self.pass = Some(Pass::start(
            &self.reader,
            filter,
            matcher,
            by,
            max_rows,
            self.isolated,
        ));
        Ok(())
    }

    fn clear_filter(&mut self) {
        if self.pass.is_some() {
            self.stop_pass();
            self.restore_order();
        }
    }

    /// Sorts the whole file again for a sort a filter held.
    fn restore_order(&mut self) {
        if let (Some((column, descending)), None) = (self.sort, &self.order)
            && self.whole_sort(column, descending, SORT_MAX_ROWS).is_err()
        {
            self.sort = None;
        }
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
        self.served = None;
        if self
            .pass
            .as_ref()
            .is_some_and(|p| p.found().failed.is_some())
        {
            self.stop_pass();
        }
        if self.pass.is_some() {
            return self.sort_filtered(column, descending, limit);
        }
        match column {
            None => {
                self.sort = None;
                self.order = None;
                Ok(())
            }
            Some(column) => self.whole_sort(column, descending, limit),
        }
    }

    fn whole_sort(
        &mut self,
        column: usize,
        descending: bool,
        limit: u64,
    ) -> Result<(), TableError> {
        self.wait_counted();
        let info = self.reader_info();
        let Some(kind) = info.columns.get(column).map(|c| c.kind) else {
            return Err(TableError::Unsupported);
        };
        self.sort = None;
        self.order = None;
        if info.rows > limit || info.rows > u64::from(u32::MAX) {
            return Err(TableError::TooManyToSort);
        }
        let mut keys = Keys::new(kind, info.rows);
        let mut failed = Ok(());
        lock(&self.reader).column_values(column, info.rows, &mut |value| {
            if failed.is_ok() {
                failed = keys.push(value);
            }
        })?;
        failed?;
        while (keys.len() as u64) < info.rows {
            keys.push(None)?;
        }
        self.sort = Some((column, descending));
        self.order = Some(Order {
            rows: keys.order(descending),
            shown: None,
        });
        Ok(())
    }

    /// Orders the filtered rows: at once when the pass has ended, else by its pass again.
    fn sort_filtered(
        &mut self,
        column: Option<usize>,
        descending: bool,
        limit: u64,
    ) -> Result<(), TableError> {
        let by: Option<SortBy> = match column {
            None => None,
            Some(column) => {
                let info = self.reader_info();
                let kind = info
                    .columns
                    .get(column)
                    .ok_or(TableError::Unsupported)?
                    .kind;
                Some((column, kind, descending))
            }
        };
        let Some(pass) = &self.pass else {
            return Ok(());
        };
        if !pass.found().done {
            let (filter, max_rows) = (pass.filter.clone(), pass.max_rows);
            let held = std::mem::replace(&mut self.sort, column.map(|c| (c, descending)));
            let started = self.start_pass(filter, max_rows);
            if started.is_err() {
                self.sort = held;
            }
            return started;
        }
        let mut rows = std::mem::take(&mut pass.found().rows);
        let sorted = match by {
            None => {
                rows.sort_unstable();
                Ok(false)
            }
            Some(_) if rows.len() as u64 > limit => {
                rows.sort_unstable();
                Err(TableError::TooManyToSort)
            }
            Some(by) => sort_rows(&self.reader, &mut rows, by, &AtomicBool::new(false)),
        };
        let mut found = pass.found();
        found.rows = rows;
        found.shown = None;
        found.sorted = matches!(sorted, Ok(true));
        drop(found);
        self.sort = match sorted {
            Ok(_) => column.map(|c| (c, descending)),
            Err(_) => None,
        };
        sorted.map(|_| ())
    }

    /// The next cell holding `query` in the shown order, from the cell after `from` (before it
    /// when `backwards`), or from the first (last) cell; `None` at the end, without wrapping.
    pub fn find(
        &mut self,
        query: &str,
        from: Option<(u64, usize)>,
        backwards: bool,
    ) -> Result<Option<(u64, usize)>, TableError> {
        self.take_failure()?;
        if query.is_empty() {
            return Ok(None);
        }
        if self.pass.is_some() {
            return self.find_filtered(query, from, backwards);
        }
        if backwards {
            self.wait_counted();
        }
        let total = self.reader_info().rows;
        let Self { reader, order, .. } = self;
        let mut guard = lock(reader);
        let reader = &mut *guard;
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

    /// `find` among the filtered rows, in their shown order.
    fn find_filtered(
        &self,
        query: &str,
        from: Option<(u64, usize)>,
        backwards: bool,
    ) -> Result<Option<(u64, usize)>, TableError> {
        let Some(pass) = &self.pass else {
            return Ok(None);
        };
        let reader = &self.reader;
        let (total, sorted, span) = {
            let found = pass.found();
            let span = found
                .rows
                .iter()
                .max()
                .map_or(0, |&row| row.saturating_add(1));
            (found.rows.len() as u64, found.sorted, span)
        };
        let mut read = |o, l| lock(reader).rows_at(&pass.slice(o, l));
        // As in `find`: rows of a sorted CSV or Parquet file are read once in file order, up to
        // the last row kept, unless reading each kept row by itself parses less.
        let random = INDEX_EVERY / 2;
        let (near_first, whole_file) = match &*lock(reader) {
            _ if !sorted => (false, false),
            #[cfg(feature = "parquet")]
            Reader::Parquet(_) => (false, true),
            Reader::Csv(_) if total.saturating_mul(random) <= span => (false, false),
            Reader::Csv(_) => (NEAR_ROWS * random < span, true),
            Reader::Sheet(_) | Reader::Memory(_) => (false, false),
        };
        if !whole_file {
            return if backwards {
                find::backwards(&mut read, query, from, total)
            } else {
                find::forwards(&mut read, query, from)
            };
        }
        if near_first {
            let near = find::near(from, backwards, total, NEAR_ROWS);
            let covered = if backwards {
                near.start == 0
            } else {
                near.end == total
            };
            let hit = find::scan(&mut read, query, from, backwards, &Some, near)?;
            if hit.is_some() || covered {
                return Ok(hit);
            }
        }
        let shown = pass.found().shown();
        let file_rows = shown.len() as u64;
        let shown = |row: u64| {
            let at = *shown.get(usize::try_from(row).ok()?)?;
            (at != u32::MAX).then_some(u64::from(at))
        };
        let mut read = |o, l| lock(reader).rows(o, l);
        find::scan(&mut read, query, from, backwards, &shown, 0..file_rows)
    }

    /// Blocks until the background count ends; for tests and for sorting.
    pub fn wait_counted(&self) {
        if let Reader::Csv(csv) = &*lock(&self.reader) {
            csv.wait_counted();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_numbers_pair_with_the_page_served_while_the_list_reorders() {
        let columns = vec![Column {
            name: "n".to_string(),
            kind: ColumnType::Number,
        }];
        let rows = (0..10_u64).map(|i| vec![Some(i.to_string())]).collect();
        let mut table = Table::from_rows(columns, rows, None);
        let filter = TableFilter {
            any: None,
            columns: vec![ColumnCondition {
                column: 0,
                op: FilterOp::NotEmpty,
                value: None,
                value2: None,
            }],
        };
        table.filter(Some(filter)).unwrap();
        settle(&table);
        let page = table.rows(0, 100).unwrap();
        assert_eq!(page.len(), 10);
        table.pass.as_ref().unwrap().found().rows.reverse();
        let shown: Vec<u64> = page
            .iter()
            .map(|r| r[0].as_deref().unwrap().parse().unwrap())
            .collect();
        assert_eq!(table.row_numbers(0, page.len()).unwrap(), shown);
        assert_eq!(table.row_numbers(0, 3).unwrap(), vec![9, 8, 7]);
    }

    fn under_ten_of_twenty() -> Table {
        let columns = vec![Column {
            name: "n".to_string(),
            kind: ColumnType::Number,
        }];
        let rows = (0..20_u64).map(|i| vec![Some(i.to_string())]).collect();
        let mut table = Table::from_rows(columns, rows, None);
        let filter = TableFilter {
            any: None,
            columns: vec![ColumnCondition {
                column: 0,
                op: FilterOp::Lt,
                value: Some("10".to_string()),
                value2: None,
            }],
        };
        table.filter(Some(filter)).unwrap();
        settle(&table);
        table
    }

    fn settle(table: &Table) {
        let started = std::time::Instant::now();
        while table.info().filtering {
            assert!(
                started.elapsed() < std::time::Duration::from_secs(60),
                "the filter did not end"
            );
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    #[test]
    fn clearing_a_sort_ignores_the_sort_limit() {
        let mut table = under_ten_of_twenty();
        table.sort_with_limit(Some(0), true, 100).unwrap();
        table.sort_with_limit(None, false, 0).unwrap();
        assert_eq!(table.info().sort, None);
        assert_eq!(table.row_numbers(0, 3).unwrap(), vec![0, 1, 2]);
    }

    #[test]
    fn a_refused_sheet_keeps_the_filter() {
        let mut table = under_ten_of_twenty();
        assert!(table.select_sheet(1).is_err());
        settle(&table);
        assert_eq!(table.info().filtered, Some(10));
        assert_eq!(table.rows(0, 50).unwrap().len(), 10);
    }
}
