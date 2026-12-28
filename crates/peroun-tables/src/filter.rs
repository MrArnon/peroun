use crate::{Table, TableError, TableFilter};

pub(crate) fn apply(
    _table: &mut Table,
    _filter: Option<&TableFilter>,
    _max_rows: u64,
) -> Result<(), TableError> {
    Err(TableError::Unsupported)
}
