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

fn write_numbers(path: &std::path::Path, numbers: &[i64]) {
    use std::sync::Arc;

    use parquet::data_type::Int64Type;
    use parquet::file::properties::WriterProperties;
    use parquet::file::writer::SerializedFileWriter;
    use parquet::schema::parser::parse_message_type;

    let schema = Arc::new(parse_message_type("message t { REQUIRED INT64 n; }").unwrap());
    let props = Arc::new(WriterProperties::builder().build());
    let file = std::fs::File::create(path).unwrap();
    let mut writer = SerializedFileWriter::new(file, schema, props).unwrap();
    let mut group = writer.next_row_group().unwrap();
    let mut column = group.next_column().unwrap().unwrap();
    column
        .typed::<Int64Type>()
        .write_batch(numbers, None, None)
        .unwrap();
    column.close().unwrap();
    group.close().unwrap();
    writer.close().unwrap();
}

#[test]
fn a_file_changed_after_open_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("changing.parquet");
    write_numbers(&path, &[1, 2, 3]);
    let mut table = Table::open(&path).unwrap();
    write_numbers(&path, &(0..50).collect::<Vec<_>>());
    assert_eq!(table.rows(0, 1).err(), Some(TableError::Unreadable));

    write_numbers(&path, &[1, 2, 3]);
    let mut table = Table::open(&path).unwrap();
    assert_eq!(table.rows(0, 3).unwrap().len(), 3);
}
