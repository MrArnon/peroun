use crate::{Column, PAGE_MAX, Row};

/// Rows held in memory, each as wide as the columns.
pub(crate) struct MemoryTable {
    columns: Vec<Column>,
    rows: Vec<Row>,
    note: Option<String>,
}

impl MemoryTable {
    pub(crate) fn new(columns: Vec<Column>, mut rows: Vec<Row>, note: Option<String>) -> Self {
        for row in &mut rows {
            row.resize(columns.len(), None);
        }
        MemoryTable {
            columns,
            rows,
            note,
        }
    }

    pub(crate) fn columns(&self) -> &[Column] {
        &self.columns
    }

    pub(crate) fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    pub(crate) fn row_count(&self) -> u64 {
        self.rows.len() as u64
    }

    pub(crate) fn rows(&self, offset: u64, limit: usize) -> Vec<Row> {
        let len = self.rows.len();
        let start = usize::try_from(offset).unwrap_or(len).min(len);
        let end = start.saturating_add(limit.min(PAGE_MAX)).min(len);
        self.rows[start..end].to_vec()
    }

    pub(crate) fn rows_at(&self, indices: &[u64]) -> Vec<Row> {
        indices
            .iter()
            .take(PAGE_MAX)
            .map_while(|&i| self.rows.get(usize::try_from(i).ok()?).cloned())
            .collect()
    }

    pub(crate) fn column_values(
        &self,
        column: usize,
        limit: u64,
        each: &mut dyn FnMut(Option<&str>),
    ) {
        let limit = usize::try_from(limit).unwrap_or(usize::MAX);
        for row in self.rows.iter().take(limit) {
            each(row.get(column).and_then(Option::as_deref));
        }
    }
}
