//! Measures what the spreadsheet reader would build from `content.xml`, keeping nothing.

use std::io::{BufRead, BufReader, Read, Seek};

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use zip::ZipArchive;

use crate::model::{SHEET_TOO_LARGE, TableError};
use crate::{SHEET_MAX_TEXT_BYTES, WHOLE_SHEET_MAX_CELLS};

// The reader's own caps on rows, columns and repeated spaces.
const MAX_ROWS: u64 = 1_048_576;
const MAX_COLUMNS: u64 = 16_384;
const MAX_CELL_SPACES: u64 = 32_767;

const TOO_LARGE: TableError = TableError::TooLarge(SHEET_TOO_LARGE);

#[derive(Default)]
struct RowScan {
    cells: u64,
    pending: u64,
    first: Option<u64>,
    last: u64,
    text: u64,
}

impl RowScan {
    fn add_cell(&mut self, repeats: u64, filled: bool, text: u64) {
        self.cells += self.pending.min(MAX_COLUMNS - self.cells);
        self.pending = 0;
        let repeats = repeats.min(MAX_COLUMNS - self.cells);
        if !filled {
            self.pending = repeats;
        } else if repeats > 0 {
            self.first.get_or_insert(self.cells);
            self.cells += repeats;
            self.last = self.cells - 1;
            self.text = self.text.saturating_add(repeats.saturating_mul(text));
        }
    }
}

#[derive(Default)]
struct SheetScan {
    rows: u64,
    raw_cells: u64,
    raw_text: u64,
    span: u64,
    empty_run: u64,
    col_min: u64,
    col_max: u64,
    box_text: u64,
}

impl SheetScan {
    fn add_row(&mut self, row: &RowScan, repeats: u64) {
        let repeats = repeats.min(MAX_ROWS - self.rows);
        self.rows += repeats;
        self.raw_cells = self.raw_cells.saturating_add(row.cells);
        self.raw_text = self.raw_text.saturating_add(row.text);
        let Some(first) = row.first else {
            if self.span > 0 {
                self.empty_run = self.empty_run.saturating_add(repeats);
            }
            return;
        };
        if self.span == 0 {
            self.col_min = first;
            self.col_max = row.last;
        } else {
            self.col_min = self.col_min.min(first);
            self.col_max = self.col_max.max(row.last);
        }
        self.span = self
            .span
            .saturating_add(self.empty_run)
            .saturating_add(repeats.max(1));
        self.empty_run = 0;
        self.box_text = self
            .box_text
            .saturating_add(row.text.saturating_mul(repeats));
    }

    fn box_cells(&self) -> u64 {
        if self.span == 0 {
            return 0;
        }
        self.span.saturating_mul(self.col_max - self.col_min + 1)
    }
}

#[derive(Default)]
struct Totals {
    cells: u64,
    text: u64,
}

impl Totals {
    fn check(&self, sheet: &SheetScan) -> Result<(), TableError> {
        let cells = self.cells.saturating_add(sheet.box_cells());
        let text = self.text.saturating_add(sheet.box_text);
        if cells > WHOLE_SHEET_MAX_CELLS
            || sheet.raw_cells > WHOLE_SHEET_MAX_CELLS
            || text > SHEET_MAX_TEXT_BYTES
            || sheet.raw_text > SHEET_MAX_TEXT_BYTES
        {
            return Err(TOO_LARGE);
        }
        Ok(())
    }
}

fn number(e: &BytesStart<'_>, key: &str) -> Result<u64, TableError> {
    for attr in e.attributes().with_checks(false) {
        let attr = attr.map_err(|_| TableError::Unreadable)?;
        if attr.key.as_ref() == key {
            return attr
                .value
                .trim()
                .parse()
                .map_err(|_| TableError::Unreadable);
        }
    }
    Ok(1)
}

struct CellStart {
    repeats: u64,
    filled: bool,
    from_content: bool,
    text: u64,
}

fn cell_start(e: &BytesStart<'_>) -> Result<CellStart, TableError> {
    let mut cell = CellStart {
        repeats: 1,
        filled: false,
        from_content: false,
        text: 0,
    };
    let mut value_set = false;
    for attr in e.attributes().with_checks(false) {
        let attr = attr.map_err(|_| TableError::Unreadable)?;
        let len = attr.value.len() as u64;
        match attr.key.as_ref() {
            "table:number-columns-repeated" => cell.repeats = number(e, attr.key.as_ref())?,
            "office:value" | "office:boolean-value" => value_set = true,
            "office:string-value" | "office:date-value" | "office:time-value" => {
                value_set = true;
                cell.text += len;
            }
            "office:value-type" if attr.value == "string" => cell.from_content = true,
            "table:formula" if len > 0 => {
                cell.filled = true;
                cell.text += len;
            }
            _ => {}
        }
    }
    cell.from_content &= !value_set;
    cell.filled |= value_set || cell.from_content;
    Ok(cell)
}

fn scan<R: BufRead>(mut xml: Reader<R>) -> Result<(), TableError> {
    xml.config_mut().expand_empty_elements = true;
    xml.config_mut().check_end_names = false;
    let mut buf = Vec::with_capacity(1024);
    let mut totals = Totals::default();
    let mut sheet: Option<SheetScan> = None;
    let mut row: Option<(RowScan, u64)> = None;
    let mut cell: Option<(CellStart, usize)> = None;
    let mut spaces = 0u64;
    loop {
        buf.clear();
        let event = xml
            .read_event_into(&mut buf)
            .map_err(|_| TableError::Unreadable)?;
        if let Some((open, depth)) = cell.as_mut() {
            match event {
                Event::Start(e) => {
                    *depth += 1;
                    if open.from_content {
                        match e.name().as_ref() {
                            "text:s" => {
                                let count = number(&e, "text:c")?.min(MAX_CELL_SPACES - spaces);
                                spaces += count;
                                open.text += count;
                            }
                            "text:p" | "text:tab" | "text:line-break" => open.text += 1,
                            _ => {}
                        }
                    }
                }
                Event::Text(t) if open.from_content => open.text += t.len() as u64,
                Event::GeneralRef(_) if open.from_content => open.text += 4,
                Event::End(_) => {
                    *depth -= 1;
                    if *depth == 0
                        && let Some((open, _)) = cell.take()
                        && let Some((scan, _)) = row.as_mut()
                    {
                        scan.add_cell(open.repeats, open.filled, open.text);
                    }
                }
                Event::Eof => return Err(TableError::Unreadable),
                _ => {}
            }
            continue;
        }
        match event {
            Event::Start(e) => match e.name().as_ref() {
                "table:table" if row.is_none() => {
                    let named = e
                        .attributes()
                        .with_checks(false)
                        .flatten()
                        .any(|a| a.key.as_ref() == "table:name");
                    sheet = named.then(SheetScan::default);
                }
                "table:table-row" if sheet.is_some() => {
                    let repeats = number(&e, "table:number-rows-repeated")?;
                    row = Some((RowScan::default(), repeats));
                }
                "table:table-cell" | "table:covered-table-cell" if row.is_some() => {
                    spaces = 0;
                    cell = Some((cell_start(&e)?, 1));
                }
                _ => {}
            },
            Event::End(e) => match e.name().as_ref() {
                "table:table-row" => {
                    if let (Some((scan, repeats)), Some(sheet)) = (row.take(), sheet.as_mut()) {
                        sheet.add_row(&scan, repeats);
                        totals.check(sheet)?;
                    }
                }
                "table:table" => {
                    if let Some(done) = sheet.take() {
                        totals.check(&done)?;
                        totals.cells = totals.cells.saturating_add(done.box_cells());
                        totals.text = totals.text.saturating_add(done.box_text);
                    }
                }
                _ => {}
            },
            Event::Eof => return Ok(()),
            _ => {}
        }
    }
}

/// Refuses an `.ods` whose sheets, as the reader would build them, pass the cell or text bounds.
pub(crate) fn check<R: Read + Seek>(archive: &mut ZipArchive<R>) -> Result<(), TableError> {
    let content = archive
        .by_name("content.xml")
        .map_err(|_| TableError::Unreadable)?;
    scan(Reader::from_reader(BufReader::with_capacity(
        64 * 1024,
        content,
    )))
}
