use std::fs::File;
use std::io::{BufReader, Seek, SeekFrom};

use calamine::{Reader, SheetType, SheetVisible, Xlsx};
use zip::ZipArchive;

use crate::csv_table::{CELL_BYTES, PAGE_MAX_BYTES, SAMPLE_MAX_BYTES};
use crate::model::{Column, Format, Row, SHEET_TOO_LARGE, TableError, columns, looks_like_header};
use crate::{TYPE_SAMPLE, shared_strings};

mod store;
mod value;

use store::{CellStore, StoreBuilder};

type Input = BufReader<File>;

pub(crate) struct SheetTable {
    format: Format,
    book: Box<Xlsx<Input>>,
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
        let book = Box::new(Xlsx::new(input).map_err(unreadable)?);
        let sheets: Vec<_> = book
            .sheets_metadata()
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
        let mut reader = self
            .book
            .worksheet_cells_reader(&name)
            .map_err(unreadable)?;
        if reader.dimensions().len() > self.max_cells {
            return Err(TableError::TooLarge(SHEET_TOO_LARGE));
        }
        let mut builder = StoreBuilder::new(self.max_cells);
        while let Some(cell) = reader.next_cell().map_err(unreadable)? {
            builder.count()?;
            let (row, col) = cell.get_position();
            if let Some(text) = value::text_of_ref(cell.get_value()) {
                builder.push(row, col, &text)?;
            }
        }
        drop(reader);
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
