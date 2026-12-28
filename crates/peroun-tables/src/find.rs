use crate::PAGE_MAX;
use crate::model::{Row, TableError};

pub(crate) type Cell = (u64, usize);

/// Simple case folding, one character for one: the lowercase form where it is a single one.
pub(crate) fn fold(text: &str, out: &mut String) {
    out.clear();
    for c in text.chars() {
        let mut lower = c.to_lowercase();
        match (lower.next(), lower.next()) {
            (Some(single), None) => out.push(single),
            _ => out.push(c),
        }
    }
}

struct Matcher {
    needle: String,
    scratch: String,
}

impl Matcher {
    fn new(query: &str) -> Self {
        let mut needle = String::new();
        fold(query, &mut needle);
        Self {
            needle,
            scratch: String::new(),
        }
    }

    fn hits(&mut self, cell: Option<&String>) -> bool {
        let Some(text) = cell else { return false };
        fold(text, &mut self.scratch);
        self.scratch.contains(&self.needle)
    }
}

/// Reads `limit` shown rows from `offset`; may answer fewer, and none past the end.
pub(crate) type Read<'a> = dyn FnMut(u64, usize) -> Result<Vec<Row>, TableError> + 'a;

pub(crate) fn forwards(
    read: &mut Read<'_>,
    query: &str,
    from: Option<Cell>,
) -> Result<Option<Cell>, TableError> {
    let mut matcher = Matcher::new(query);
    let (mut row, mut column) = match from {
        Some((row, column)) => (row, column.saturating_add(1)),
        None => (0, 0),
    };
    loop {
        let page = read(row, PAGE_MAX)?;
        if page.is_empty() {
            return Ok(None);
        }
        for cells in &page {
            for (at, cell) in cells.iter().enumerate().skip(column) {
                if matcher.hits(cell.as_ref()) {
                    return Ok(Some((row, at)));
                }
            }
            row += 1;
            column = 0;
        }
    }
}

/// The shown rows ending at `end`, as many as one read admits.
fn tail(read: &mut Read<'_>, end: u64) -> Result<(u64, Vec<Row>), TableError> {
    let mut window = (end + 1).min(PAGE_MAX as u64);
    loop {
        let start = end + 1 - window;
        let page = read(start, window as usize)?;
        let got = page.len() as u64;
        if got == window || got == 0 {
            return Ok((start, page));
        }
        window = got;
    }
}

pub(crate) fn backwards(
    read: &mut Read<'_>,
    query: &str,
    from: Option<Cell>,
    total: u64,
) -> Result<Option<Cell>, TableError> {
    let mut matcher = Matcher::new(query);
    let Some(last) = total.checked_sub(1) else {
        return Ok(None);
    };
    let (mut end, mut limit) = match from {
        None => (last, usize::MAX),
        Some((row, _)) if row > last => (last, usize::MAX),
        Some((row, 0)) => match row.checked_sub(1) {
            Some(row) => (row, usize::MAX),
            None => return Ok(None),
        },
        Some((row, column)) => (row, column - 1),
    };
    loop {
        let (start, page) = tail(read, end)?;
        if page.is_empty() {
            return Ok(None);
        }
        for (offset, cells) in page.iter().enumerate().rev() {
            let row = start + offset as u64;
            let shown = cells.len().min(limit.saturating_add(1));
            for at in (0..shown).rev() {
                if matcher.hits(cells[at].as_ref()) {
                    return Ok(Some((row, at)));
                }
            }
            limit = usize::MAX;
        }
        match start.checked_sub(1) {
            Some(before) => end = before,
            None => return Ok(None),
        }
    }
}

/// The cell of `cells`, shown as row `row`, that comes first after `from` (last before it when
/// `backwards`), or the first (last) one with `None`.
fn in_row(
    matcher: &mut Matcher,
    cells: &Row,
    row: u64,
    from: Option<Cell>,
    backwards: bool,
) -> Option<usize> {
    let columns = match from {
        None => 0..cells.len(),
        Some((at, _)) if (row < at) == backwards && row != at => 0..cells.len(),
        Some((at, column)) if row == at && backwards => 0..column.min(cells.len()),
        Some((at, column)) if row == at => column.saturating_add(1).min(cells.len())..cells.len(),
        Some(_) => return None,
    };
    let hits = |at: &usize| matcher.hits(cells[*at].as_ref());
    let mut columns = columns;
    if backwards {
        columns.rev().find(hits)
    } else {
        columns.find(hits)
    }
}

/// The `count` shown rows a find from `from` meets first.
pub(crate) fn near(
    from: Option<Cell>,
    backwards: bool,
    total: u64,
    count: u64,
) -> std::ops::Range<u64> {
    if backwards {
        let end = from.map_or(total, |(row, _)| row.saturating_add(1).min(total));
        end.saturating_sub(count)..end
    } else {
        let start = from.map_or(0, |(row, _)| row.min(total));
        start..start.saturating_add(count).min(total)
    }
}

/// Finds among the file rows in `range`, read once in file order, each shown as row
/// `shown(file_row)`; a file row without a shown row is skipped.
pub(crate) fn scan(
    read: &mut Read<'_>,
    query: &str,
    from: Option<Cell>,
    backwards: bool,
    shown: &dyn Fn(u64) -> Option<u64>,
    range: std::ops::Range<u64>,
) -> Result<Option<Cell>, TableError> {
    let mut matcher = Matcher::new(query);
    let mut best: Option<Cell> = None;
    let mut file_row = range.start;
    while file_row < range.end {
        let want = usize::try_from(range.end - file_row).map_or(PAGE_MAX, |n| n.min(PAGE_MAX));
        let page = read(file_row, want)?;
        if page.is_empty() {
            break;
        }
        for cells in &page {
            let shown = shown(file_row);
            file_row += 1;
            let Some(row) = shown else {
                continue;
            };
            let beaten = best.is_some_and(|(at, _)| if backwards { row < at } else { row > at });
            if beaten {
                continue;
            }
            if let Some(column) = in_row(&mut matcher, cells, row, from, backwards) {
                best = Some((row, column));
            }
        }
    }
    Ok(best)
}
