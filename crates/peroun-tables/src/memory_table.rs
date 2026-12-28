use crate::{Column, Row};

/// Rows held in memory; serves none yet.
pub(crate) struct MemoryTable {
    columns: Vec<Column>,
    note: Option<String>,
}

impl MemoryTable {
    pub(crate) fn new(columns: Vec<Column>, _rows: Vec<Row>, note: Option<String>) -> MemoryTable {
        MemoryTable { columns, note }
    }

    pub(crate) fn columns(&self) -> &[Column] {
        &self.columns
    }

    pub(crate) fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    pub(crate) fn row_count(&self) -> u64 {
        0
    }

    pub(crate) fn rows(&self, _offset: u64, _limit: usize) -> Vec<Row> {
        Vec::new()
    }

    pub(crate) fn rows_at(&self, _indices: &[u64]) -> Vec<Row> {
        Vec::new()
    }

    pub(crate) fn column_values(
        &self,
        _column: usize,
        _limit: u64,
        _each: &mut dyn FnMut(Option<&str>),
    ) {
    }
}
