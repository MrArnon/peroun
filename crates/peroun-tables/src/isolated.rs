use std::path::Path;

use crate::{IsolatedFormat, Table, TableError};

pub(crate) fn open(
    _path: &Path,
    _root: &Path,
    _format: IsolatedFormat,
) -> Result<Table, TableError> {
    Err(TableError::Unsupported)
}
