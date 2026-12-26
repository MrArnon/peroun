use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use calamine::{Ods, Reader, SheetType, SheetVisible, Xlsb, Xlsx};

use crate::model::{Column, Format, Row, SHEET_TOO_LARGE, TableError, columns, looks_like_header};
use crate::{TYPE_SAMPLE, ods_scan, zip_guard};

mod store;
mod value;

use store::{CellStore, StoreBuilder};

type Input = BufReader<File>;

enum Book {
    Xlsx(Box<Xlsx<Input>>),
    Xlsb(Box<Xlsb<Input>>),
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

macro_rules! collect_cells {
    ($reader:expr, $max:expr) => {{
        let mut reader = $reader.map_err(unreadable)?;
        if reader.dimensions().len() > $max {
            return Err(TableError::TooLarge(SHEET_TOO_LARGE));
        }
        let mut builder = StoreBuilder::new($max);
        while let Some(cell) = reader.next_cell().map_err(unreadable)? {
            builder.count()?;
            let (row, col) = cell.get_position();
            if let Some(text) = value::text_of_ref(cell.get_value()) {
                builder.push(row, col, &text)?;
            }
        }
        builder.finish()
    }};
}

impl SheetTable {
    pub(crate) fn open(path: &Path, format: Format, max_cells: u64) -> Result<Self, TableError> {
        zip_guard::check(path)?;
        let input = || File::open(path).map(BufReader::new).map_err(unreadable);
        let book = match format {
            Format::Ods => {
                let mut archive = zip::ZipArchive::new(input()?).map_err(unreadable)?;
                ods_scan::check(&mut archive)?;
                drop(archive);
                Book::Ods(Box::new(Ods::new(input()?).map_err(unreadable)?))
            }
            Format::Xlsb => Book::Xlsb(Box::new(Xlsb::new(input()?).map_err(unreadable)?)),
            _ => Book::Xlsx(Box::new(Xlsx::new(input()?).map_err(unreadable)?)),
        };
        let metadata = match &book {
            Book::Xlsx(b) => b.sheets_metadata(),
            Book::Xlsb(b) => b.sheets_metadata(),
            Book::Ods(b) => b.sheets_metadata(),
        };
        let sheets: Vec<_> = metadata
            .iter()
            .filter(|s| s.typ == SheetType::WorkSheet)
            .collect();
        let first = sheets
            .iter()
            .position(|s| s.visible == SheetVisible::Visible)
            .unwrap_or(0);
        let names = sheets.into_iter().map(|s| s.name.clone()).collect();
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
        let max = self.max_cells;
        let store = match &mut self.book {
            Book::Xlsx(book) => collect_cells!(book.worksheet_cells_reader(&name), max),
            Book::Xlsb(book) => collect_cells!(book.worksheet_cells_reader(&name), max),
            Book::Ods(book) => {
                let range = book.worksheet_range(&name).map_err(unreadable)?;
                let (top, left) = range.start().unwrap_or_default();
                let mut builder = StoreBuilder::new(max);
                for (row, col, data) in range.used_cells() {
                    builder.count()?;
                    if let Some(text) = value::text_of(data) {
                        builder.push(top + row as u32, left + col as u32, &text)?;
                    }
                }
                builder.finish()
            }
        };
        self.store = store;
        self.sheet = sheet;
        let first = (self.store.height() > 0).then(|| self.store.row(0));
        self.header = first.as_deref().is_some_and(looks_like_header);
        let width = self.store.width();
        let sample = |from: u64| -> Vec<Row> {
            (from..self.store.height().min(from + TYPE_SAMPLE as u64))
                .map(|r| self.store.row(r))
                .collect()
        };
        self.with_header = columns(width, first.as_ref(), &sample(1));
        self.without_header = columns(width, None, &sample(0));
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
        (offset..end).map(|r| self.store.row(r + skip)).collect()
    }
}
