//! An OpenDocument spreadsheet's `content.xml`: the cells its repeats stand for.

use std::fs::File;
use std::io::{BufReader, Read};

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use crate::model::{SHEET_TOO_LARGE, TableError};
use crate::{PrescanLimits, ZIP_MAX_UNPACKED};

const TABLE: &str = "table:table";
const ROW: &str = "table:table-row";
const CELL: &str = "table:table-cell";
const COVERED: &str = "table:covered-table-cell";
const ROWS_REPEATED: &str = "table:number-rows-repeated";
const COLUMNS_REPEATED: &str = "table:number-columns-repeated";
const VALUE_TYPE: &str = "office:value-type";
const FORMULA: &str = "table:formula";
const PREDEFINED: [&str; 5] = ["amp", "lt", "gt", "quot", "apos"];

fn too_large() -> TableError {
    TableError::TooLarge(SHEET_TOO_LARGE)
}

/// A repeat count: absent is 1.
fn repeat(e: &BytesStart<'_>, key: &str) -> Result<u64, TableError> {
    match e.try_get_attribute(key) {
        Ok(None) => Ok(1),
        Ok(Some(attr)) => attr.value.trim().parse().ok().ok_or(TableError::Unreadable),
        Err(_) => Err(TableError::Unreadable),
    }
}

fn has(e: &BytesStart<'_>, key: &str) -> bool {
    matches!(e.try_get_attribute(key), Ok(Some(_)))
}

/// The cells of one table: rows passed, and the box around the cells that hold a value.
#[derive(Default)]
struct Sheet {
    row: u64,
    top: Option<u64>,
    bottom: u64,
    left: u64,
    right: u64,
}

#[derive(Default)]
struct Row {
    repeat: u64,
    column: u64,
    valued: u64,
    left: Option<u64>,
    right: u64,
}

/// A cell being read: its repeat and whether it holds a value yet.
struct Cell {
    repeat: u64,
    valued: bool,
    depth: u32,
}

struct Scan<'a> {
    limits: &'a PrescanLimits,
    total: u64,
    sheet: Sheet,
    row: Option<Row>,
    cell: Option<Cell>,
}

impl Scan<'_> {
    fn start_row(&mut self, e: &BytesStart<'_>) -> Result<(), TableError> {
        let repeat = repeat(e, ROWS_REPEATED)?;
        self.row = Some(Row {
            repeat,
            ..Row::default()
        });
        Ok(())
    }

    fn end_row(&mut self) -> Result<(), TableError> {
        let Some(row) = self.row.take() else {
            return Ok(());
        };
        let limits = self.limits;
        if let Some(left) = row.left {
            if row.repeat > limits.ods_row_repeat {
                return Err(too_large());
            }
            self.total = self
                .total
                .saturating_add(row.valued.saturating_mul(row.repeat));
            let sheet = &mut self.sheet;
            if sheet.top.is_none() {
                (sheet.left, sheet.right) = (left, row.right);
            }
            let top = *sheet.top.get_or_insert(sheet.row);
            sheet.left = sheet.left.min(left);
            sheet.right = sheet.right.max(row.right);
            sheet.bottom = sheet.row.saturating_add(row.repeat.max(1) - 1);
            let height = sheet.bottom - top + 1;
            let width = sheet.right - sheet.left + 1;
            if self.total > limits.sheet_cells || height.saturating_mul(width) > limits.sheet_cells
            {
                return Err(too_large());
            }
        }
        self.sheet.row = self.sheet.row.saturating_add(row.repeat);
        Ok(())
    }

    fn start_cell(&mut self, e: &BytesStart<'_>, empty: bool) -> Result<(), TableError> {
        let cell = Cell {
            repeat: repeat(e, COLUMNS_REPEATED)?,
            valued: has(e, VALUE_TYPE) || has(e, FORMULA),
            depth: 1,
        };
        if empty {
            return self.end_cell(cell);
        }
        self.cell = Some(cell);
        Ok(())
    }

    fn end_cell(&mut self, cell: Cell) -> Result<(), TableError> {
        let Some(row) = self.row.as_mut() else {
            return Ok(());
        };
        if cell.valued {
            if cell.repeat > self.limits.ods_col_repeat {
                return Err(too_large());
            }
            row.valued = row.valued.saturating_add(cell.repeat);
            row.left.get_or_insert(row.column);
            row.right = row.column.saturating_add(cell.repeat.max(1) - 1);
        }
        row.column = row.column.saturating_add(cell.repeat);
        Ok(())
    }
}

pub(super) fn check(file: &mut File, limits: &PrescanLimits) -> Result<(), TableError> {
    let mut archive = super::archive(file)?;
    let index = archive
        .index_for_name("content.xml")
        .ok_or(TableError::Unreadable)?;
    let part = archive
        .by_index(index)
        .map_err(|_| TableError::Unreadable)?;
    let mut xml = Reader::from_reader(BufReader::new(part.take(ZIP_MAX_UNPACKED + 1)));
    xml.config_mut().check_end_names = false;
    let mut scan = Scan {
        limits,
        total: 0,
        sheet: Sheet::default(),
        row: None,
        cell: None,
    };
    let mut buf = Vec::new();
    loop {
        buf.clear();
        let event = xml
            .read_event_into(&mut buf)
            .map_err(|_| TableError::Unreadable)?;
        match &event {
            Event::DocType(_) => return Err(TableError::Unreadable),
            Event::GeneralRef(r) if !r.is_char_ref() && !PREDEFINED.contains(&&**r) => {
                return Err(TableError::Unreadable);
            }
            Event::Eof if scan.cell.is_some() => return Err(TableError::Unreadable),
            Event::Eof => return Ok(()),
            _ => {}
        }
        if let Some(cell) = scan.cell.as_mut() {
            match event {
                Event::Start(_) => (cell.depth, cell.valued) = (cell.depth + 1, true),
                Event::Text(t) if t.trim_ascii().is_empty() => {}
                Event::Empty(_) | Event::Text(_) | Event::CData(_) | Event::GeneralRef(_) => {
                    cell.valued = true;
                }
                Event::End(_) => {
                    cell.depth -= 1;
                    if cell.depth == 0
                        && let Some(cell) = scan.cell.take()
                    {
                        scan.end_cell(cell)?;
                    }
                }
                _ => {}
            }
            continue;
        }
        match event {
            Event::Start(e) => match e.name().as_ref() {
                TABLE => scan.sheet = Sheet::default(),
                ROW => scan.start_row(&e)?,
                CELL | COVERED => scan.start_cell(&e, false)?,
                _ => {}
            },
            Event::Empty(e) => match e.name().as_ref() {
                ROW => {
                    scan.start_row(&e)?;
                    scan.end_row()?;
                }
                CELL | COVERED => scan.start_cell(&e, true)?,
                _ => {}
            },
            Event::End(e) if e.name().as_ref() == ROW => scan.end_row()?,
            _ => {}
        }
    }
}
