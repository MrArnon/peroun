//! Cells as display text in one arena: per cell its column and end offset, per row its first
//! cell, so a sheet costs about its text plus 8 bytes a cell.

use crate::SHEET_MAX_TEXT_BYTES;
use crate::model::{Row, SHEET_TOO_LARGE, TableError};

const TOO_LARGE: TableError = TableError::TooLarge(SHEET_TOO_LARGE);

#[derive(Default)]
pub(crate) struct CellStore {
    arena: String,
    cells: Vec<(u32, u32)>,
    rows: Vec<(u32, u32)>,
    top: u32,
    left: u32,
    height: u64,
    width: usize,
}

impl CellStore {
    pub(crate) fn height(&self) -> u64 {
        self.height
    }

    pub(crate) fn width(&self) -> usize {
        self.width
    }

    /// Row `index` of the box, counted from its top-left cell, padded to the box's width.
    pub(crate) fn row(&self, index: u64) -> Row {
        let mut out = vec![None; self.width];
        let Some(absolute) = u32::try_from(u64::from(self.top) + index).ok() else {
            return out;
        };
        let Ok(at) = self.rows.binary_search_by_key(&absolute, |&(row, _)| row) else {
            return out;
        };
        let first = self.rows[at].1 as usize;
        let end = self
            .rows
            .get(at + 1)
            .map_or(self.cells.len(), |&(_, f)| f as usize);
        let mut start = if first == 0 {
            0
        } else {
            self.cells[first - 1].1 as usize
        };
        for &(col, stop) in &self.cells[first..end] {
            let slot = (col - self.left) as usize;
            if let Some(cell) = out.get_mut(slot) {
                *cell = self.arena.get(start..stop as usize).map(str::to_string);
            }
            start = stop as usize;
        }
        out
    }
}

pub(crate) struct StoreBuilder {
    store: CellStore,
    last: Option<(u32, u32)>,
    sorted: bool,
    bottom: u32,
    right: u32,
    counted: u64,
    max_cells: u64,
}

impl StoreBuilder {
    pub(crate) fn new(max_cells: u64) -> Self {
        Self {
            store: CellStore {
                top: u32::MAX,
                left: u32::MAX,
                ..CellStore::default()
            },
            last: None,
            sorted: true,
            bottom: 0,
            right: 0,
            counted: 0,
            max_cells,
        }
    }

    /// Counts one cell the reader produced, empty or not.
    pub(crate) fn count(&mut self) -> Result<(), TableError> {
        self.counted += 1;
        if self.counted > self.max_cells {
            return Err(TOO_LARGE);
        }
        Ok(())
    }

    pub(crate) fn push(&mut self, row: u32, col: u32, text: &str) -> Result<(), TableError> {
        if text.is_empty() {
            return Ok(());
        }
        let store = &mut self.store;
        if (store.arena.len() + text.len()) as u64 > SHEET_MAX_TEXT_BYTES {
            return Err(TOO_LARGE);
        }
        if self.last.is_some_and(|last| (row, col) <= last) {
            self.sorted = false;
        }
        if self.last.is_none_or(|(last_row, _)| last_row != row) {
            store.rows.push((row, store.cells.len() as u32));
        }
        self.last = Some((row, col));
        store.arena.push_str(text);
        store.cells.push((col, store.arena.len() as u32));
        store.top = store.top.min(row);
        store.left = store.left.min(col);
        self.bottom = self.bottom.max(row);
        self.right = self.right.max(col);
        Ok(())
    }

    /// The store, unless the box around its non-empty cells holds more than the cell bound:
    /// every row is padded to the box's width when it is read.
    pub(crate) fn finish(self) -> Result<CellStore, TableError> {
        if self.store.cells.is_empty() {
            return Ok(CellStore::default());
        }
        let height = u64::from(self.bottom - self.store.top) + 1;
        let width = u64::from(self.right - self.store.left) + 1;
        if height.saturating_mul(width) > self.max_cells {
            return Err(TOO_LARGE);
        }
        let mut store = if self.sorted {
            self.store
        } else {
            resort(self.store)
        };
        store.height = height;
        store.width = width as usize;
        Ok(store)
    }
}

/// Puts cells that arrived out of order into row-major order; the first of duplicates wins.
fn resort(store: CellStore) -> CellStore {
    let mut entries = Vec::with_capacity(store.cells.len());
    let mut start = 0u32;
    for (at, &(row, first)) in store.rows.iter().enumerate() {
        let end = store
            .rows
            .get(at + 1)
            .map_or(store.cells.len(), |&(_, f)| f as usize);
        for &(col, stop) in &store.cells[first as usize..end] {
            entries.push((row, col, start, stop));
            start = stop;
        }
    }
    entries.sort_by_key(|&(row, col, _, _)| (row, col));
    entries.dedup_by_key(|entry| (entry.0, entry.1));
    let mut out = CellStore {
        top: store.top,
        left: store.left,
        ..CellStore::default()
    };
    out.arena.reserve(store.arena.len());
    for (row, col, start, stop) in entries {
        if out.rows.last().is_none_or(|&(last, _)| last != row) {
            out.rows.push((row, out.cells.len() as u32));
        }
        out.arena
            .push_str(&store.arena[start as usize..stop as usize]);
        out.cells.push((col, out.arena.len() as u32));
    }
    out
}
