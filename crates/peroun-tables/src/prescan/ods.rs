use std::fs::File;

use crate::{PrescanLimits, TableError};

pub(super) fn check(_file: &mut File, _limits: &PrescanLimits) -> Result<(), TableError> {
    Ok(())
}
