use std::path::PathBuf;

use peroun_tables::{Table, TableError};

fn file(dir: &tempfile::TempDir, name: &str, footer: &[u8], declared: u32) -> PathBuf {
    let mut bytes = b"PAR1".to_vec();
    bytes.extend_from_slice(footer);
    bytes.extend_from_slice(&declared.to_le_bytes());
    bytes.extend_from_slice(b"PAR1");
    let path = dir.path().join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn a_footer_declaring_a_huge_schema_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let footer = [0x15, 0x02, 0x19, 0xFC, 0xFF, 0xFF, 0xFF, 0xFF, 0x07];
    let path = file(&dir, "schema.parquet", &footer, footer.len() as u32);
    assert_eq!(Table::open(&path).err(), Some(TableError::Unreadable));
}

#[test]
fn a_binary_longer_than_the_footer_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let footer = [0x15, 0x02, 0x58, 0xFF, 0xFF, 0xFF, 0xFF, 0x0F, 0x00];
    let path = file(&dir, "binary.parquet", &footer, footer.len() as u32);
    assert_eq!(Table::open(&path).err(), Some(TableError::Unreadable));
}

#[test]
fn a_footer_longer_than_the_file_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = file(&dir, "long.parquet", &[0x00], 1 << 30);
    assert_eq!(Table::open(&path).err(), Some(TableError::Unreadable));
}
