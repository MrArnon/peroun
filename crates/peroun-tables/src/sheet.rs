use std::fs::File;
use std::io::{BufReader, Seek, SeekFrom};

#[cfg(feature = "reader")]
use calamine::{Data, Ods, OdsError, Range, Xls, XlsError, XlsOptions, Xlsb, XlsbError};
use calamine::{Reader, SheetType, SheetVisible, Xlsx};
use zip::ZipArchive;

use crate::csv_table::{CELL_BYTES, PAGE_MAX_BYTES, SAMPLE_MAX_BYTES};
use crate::model::{Column, Format, Row, SHEET_TOO_LARGE, TableError, columns, looks_like_header};
use crate::{TYPE_SAMPLE, shared_strings};

mod store;
mod value;

use store::{CellStore, StoreBuilder};

type Input = BufReader<File>;

/// A workbook reader of any format the library reads.
enum Book {
    Xlsx(Box<Xlsx<Input>>),
    #[cfg(feature = "reader")]
    Xlsb(Box<Xlsb<Input>>),
    #[cfg(feature = "reader")]
    Xls(Box<Xls<Input>>),
    #[cfg(feature = "reader")]
    Ods(Box<Ods<Input>>),
}

pub(crate) struct SheetTable {
    format: Format,
    book: Book,
    names: Vec<String>,
    sheet: usize,
    store: CellStore,
    header: bool,
    with_header: Vec<Column>,
    without_header: Vec<Column>,
    max_cells: u64,
}

fn unreadable<E>(_: E) -> TableError {
    TableError::Unreadable
}

const TOO_LARGE: TableError = TableError::TooLarge(SHEET_TOO_LARGE);

#[cfg(feature = "reader")]
fn xls_error(e: XlsError) -> TableError {
    match e {
        XlsError::CellLimitExceeded { .. } => TOO_LARGE,
        _ => TableError::Unreadable,
    }
}

#[cfg(feature = "reader")]
fn xlsb_error(e: XlsbError) -> TableError {
    match e {
        XlsbError::CellLimitExceeded { .. } => TOO_LARGE,
        _ => TableError::Unreadable,
    }
}

#[cfg(feature = "reader")]
fn ods_error(e: OdsError) -> TableError {
    match e {
        OdsError::CellLimitExceeded { .. } => TOO_LARGE,
        _ => TableError::Unreadable,
    }
}

/// The cells of a cells reader into `builder`, refused first by the box the sheet declares.
macro_rules! fill_cells {
    ($reader:expr, $builder:expr, $max:expr, $error:expr) => {{
        let mut reader = $reader.map_err($error)?;
        if reader.dimensions().len() > $max {
            return Err(TOO_LARGE);
        }
        while let Some(cell) = reader.next_cell().map_err($error)? {
            $builder.count()?;
            let (row, col) = cell.get_position();
            if let Some(text) = value::text_of_ref(cell.get_value()) {
                $builder.push(row, col, &text)?;
            }
        }
    }};
}

#[cfg(feature = "reader")]
fn fill_range(range: &Range<Data>, builder: &mut StoreBuilder) -> Result<(), TableError> {
    let Some((top, left)) = range.start() else {
        return Ok(());
    };
    for (row, col, value) in range.used_cells() {
        builder.count()?;
        if let Some(text) = value::text_of(value) {
            let row = top.saturating_add(u32::try_from(row).map_err(unreadable)?);
            let col = left.saturating_add(u32::try_from(col).map_err(unreadable)?);
            builder.push(row, col, &text)?;
        }
    }
    Ok(())
}

impl Book {
    /// The worksheets, each with whether it is shown.
    fn worksheets(&self) -> Vec<(String, bool)> {
        let sheets = match self {
            Book::Xlsx(b) => b.sheets_metadata(),
            #[cfg(feature = "reader")]
            Book::Xlsb(b) => b.sheets_metadata(),
            #[cfg(feature = "reader")]
            Book::Xls(b) => b.sheets_metadata(),
            #[cfg(feature = "reader")]
            Book::Ods(b) => b.sheets_metadata(),
        };
        sheets
            .iter()
            .filter(|s| s.typ == SheetType::WorkSheet)
            .map(|s| (s.name.clone(), s.visible == SheetVisible::Visible))
            .collect()
    }

    fn fill(&mut self, name: &str, b: &mut StoreBuilder, max: u64) -> Result<(), TableError> {
        match self {
            Book::Xlsx(book) => fill_cells!(book.worksheet_cells_reader(name), b, max, unreadable),
            #[cfg(feature = "reader")]
            Book::Xlsb(book) => fill_cells!(book.worksheet_cells_reader(name), b, max, xlsb_error),
            #[cfg(feature = "reader")]
            Book::Xls(book) => fill_range(&book.worksheet_range(name).map_err(xls_error)?, b)?,
            #[cfg(feature = "reader")]
            Book::Ods(book) => fill_range(&book.worksheet_range(name).map_err(ods_error)?, b)?,
        }
        Ok(())
    }
}

impl SheetTable {
    /// Opens a workbook from an archive `zip_guard` has checked.
    pub(crate) fn open(
        mut archive: ZipArchive<Input>,
        format: Format,
        max_cells: u64,
    ) -> Result<Self, TableError> {
        shared_strings::check(&mut archive)?;
        let mut input = archive.into_inner();
        input.seek(SeekFrom::Start(0)).map_err(unreadable)?;
        let book = Book::Xlsx(Box::new(Xlsx::new(input).map_err(unreadable)?));
        Self::from_book(book, format, max_cells)
    }

    /// Opens a legacy, binary or OpenDocument workbook the pre-scan has passed.
    #[cfg(feature = "reader")]
    pub(crate) fn open_isolated(
        file: File,
        format: Format,
        max_cells: u64,
    ) -> Result<Self, TableError> {
        let input = BufReader::new(file);
        let book = match format {
            Format::Xls => {
                let mut options = XlsOptions::default();
                options.max_cells = usize::try_from(max_cells).unwrap_or(usize::MAX);
                Book::Xls(Box::new(
                    Xls::new_with_options(input, options).map_err(xls_error)?,
                ))
            }
            Format::Xlsb => Book::Xlsb(Box::new(Xlsb::new(input).map_err(xlsb_error)?)),
            Format::Ods => Book::Ods(Box::new(Ods::new(input).map_err(ods_error)?)),
            _ => return Err(TableError::Unsupported),
        };
        Self::from_book(book, format, max_cells)
    }

    fn from_book(book: Book, format: Format, max_cells: u64) -> Result<Self, TableError> {
        let sheets = book.worksheets();
        let first = sheets.iter().position(|(_, shown)| *shown).unwrap_or(0);
        let names = sheets.into_iter().map(|(name, _)| name).collect();
        let mut table = Self {
            format,
            book,
            names,
            sheet: 0,
            store: CellStore::default(),
            header: false,
            with_header: Vec::new(),
            without_header: Vec::new(),
            max_cells,
        };
        table.select(first)?;
        Ok(table)
    }

    pub(crate) fn select(&mut self, sheet: usize) -> Result<(), TableError> {
        let Some(name) = self.names.get(sheet).cloned() else {
            if self.names.is_empty() && sheet == 0 {
                return Ok(());
            }
            return Err(TableError::Unreadable);
        };
        let mut builder = StoreBuilder::new(self.max_cells);
        self.book.fill(&name, &mut builder, self.max_cells)?;
        let store = builder.finish()?;
        self.store = store;
        self.sheet = sheet;
        let first = (self.store.height() > 0).then(|| self.store.row(0));
        self.header = first.as_deref().is_some_and(looks_like_header);
        let width = self.store.width();
        let sample = |from: u64| -> Vec<Row> {
            let end = self.store.height().min(from + TYPE_SAMPLE as u64);
            self.page(from..end, SAMPLE_MAX_BYTES)
        };
        let with_header = columns(width, first.as_ref(), &sample(1));
        let without_header = columns(width, None, &sample(0));
        (self.with_header, self.without_header) = (with_header, without_header);
        Ok(())
    }

    pub(crate) fn format(&self) -> Format {
        self.format
    }

    pub(crate) fn sheets(&self) -> &[String] {
        &self.names
    }

    pub(crate) fn sheet(&self) -> usize {
        self.sheet
    }

    pub(crate) fn header(&self) -> bool {
        self.header
    }

    pub(crate) fn set_header(&mut self, header: bool) {
        self.header = header;
    }

    pub(crate) fn columns(&self) -> Vec<Column> {
        if self.header {
            self.with_header.clone()
        } else {
            self.without_header.clone()
        }
    }

    pub(crate) fn row_count(&self) -> u64 {
        self.store.height().saturating_sub(u64::from(self.header))
    }

    pub(crate) fn rows(&self, offset: u64, limit: usize) -> Vec<Row> {
        let skip = u64::from(self.header);
        let end = self.row_count().min(offset.saturating_add(limit as u64));
        self.page(offset.saturating_add(skip)..end + skip, PAGE_MAX_BYTES)
    }

    /// The rows at `indices` in the order given, as one page.
    pub(crate) fn rows_at(&self, indices: &[u64]) -> Vec<Row> {
        let skip = u64::from(self.header);
        let count = self.row_count();
        let rows = indices.iter().take_while(|&&index| index < count);
        self.page(rows.map(|&index| index + skip), PAGE_MAX_BYTES)
    }

    /// The rows of `rows`, stopping before the held text and padded cells pass `budget`.
    fn page(&self, rows: impl IntoIterator<Item = u64>, budget: usize) -> Vec<Row> {
        let slots = self.store.width().saturating_mul(CELL_BYTES);
        let mut cost = 0_usize;
        let mut out = Vec::new();
        for index in rows {
            let row = self.store.row(index);
            let text: usize = row.iter().flatten().map(String::len).sum();
            cost = cost.saturating_add(slots).saturating_add(text);
            if !out.is_empty() && cost > budget {
                break;
            }
            out.push(row);
        }
        out
    }
}
