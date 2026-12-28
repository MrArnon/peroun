//! The one file this reader serves, checked against its granted folder.

use std::fs::File;
use std::path::Path;

use peroun_tables::{IsolatedFormat, Table};

use crate::NOT_AVAILABLE;

pub fn check(_path: &Path, _root: &Path) -> Result<File, String> {
    Err(NOT_AVAILABLE.to_string())
}

pub fn open(_path: &Path, _root: &Path, _format: IsolatedFormat) -> Result<Table, String> {
    Err(NOT_AVAILABLE.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stubs_open_nothing() {
        let (path, root) = (Path::new("/fake/a.xls"), Path::new("/fake"));
        assert_eq!(check(path, root).err().as_deref(), Some(NOT_AVAILABLE));
        assert_eq!(
            open(path, root, IsolatedFormat::Xls).err().as_deref(),
            Some(NOT_AVAILABLE)
        );
    }
}
