#![cfg(feature = "parquet")]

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

#[test]
fn a_footer_declaring_a_list_as_an_integer_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let footer = [0x15, 0x02, 0x15, 0xFC, 0xFF, 0xFF, 0xFF, 0xFF, 0x07, 0x00];
    let path = file(&dir, "typed.parquet", &footer, footer.len() as u32);
    assert_eq!(Table::open(&path).err(), Some(TableError::Unreadable));
}

fn write_words(path: &std::path::Path, encoding: parquet::basic::Encoding) {
    use std::sync::Arc;

    use parquet::basic::Compression;
    use parquet::data_type::{ByteArray, ByteArrayType};
    use parquet::file::properties::WriterProperties;
    use parquet::file::writer::SerializedFileWriter;
    use parquet::schema::parser::parse_message_type;

    let schema = Arc::new(parse_message_type("message t { REQUIRED BINARY w (UTF8); }").unwrap());
    let props = WriterProperties::builder()
        .set_compression(Compression::UNCOMPRESSED)
        .set_dictionary_enabled(false)
        .set_encoding(encoding)
        .build();
    let file = std::fs::File::create(path).unwrap();
    let mut writer = SerializedFileWriter::new(file, schema, Arc::new(props)).unwrap();
    let mut group = writer.next_row_group().unwrap();
    let mut column = group.next_column().unwrap().unwrap();
    let words: Vec<ByteArray> = ["apple", "apricot", "banana"]
        .iter()
        .map(|w| ByteArray::from(*w))
        .collect();
    column
        .typed::<ByteArrayType>()
        .write_batch(&words, None, None)
        .unwrap();
    column.close().unwrap();
    group.close().unwrap();
    writer.close().unwrap();
}

/// Rewrites the `nth` delta run header (block 128, four mini blocks, three values) to declare
/// 100 values.
fn declare_more(path: &std::path::Path, nth: usize) {
    let mut bytes = std::fs::read(path).unwrap();
    let header = [0x80, 0x01, 0x04, 0x03];
    let at = (0..bytes.len() - 4)
        .filter(|&at| bytes[at..at + 4] == header)
        .nth(nth)
        .expect("delta run header");
    bytes[at + 3] = 100;
    std::fs::write(path, bytes).unwrap();
}

fn words(path: &std::path::Path) -> Result<Vec<String>, TableError> {
    let mut table = Table::open(path)?;
    let rows = table.rows(0, 10)?;
    Ok(rows
        .into_iter()
        .map(|row| row[0].clone().unwrap())
        .collect())
}

#[test]
fn delta_byte_arrays_read_and_their_counts_are_held_to_the_page() {
    use parquet::basic::Encoding;

    let dir = tempfile::tempdir().unwrap();
    for (encoding, runs) in [
        (Encoding::DELTA_LENGTH_BYTE_ARRAY, 1),
        (Encoding::DELTA_BYTE_ARRAY, 2),
    ] {
        let path = dir.path().join("words.parquet");
        write_words(&path, encoding);
        assert_eq!(words(&path).unwrap(), ["apple", "apricot", "banana"]);
        for nth in 0..runs {
            write_words(&path, encoding);
            declare_more(&path, nth);
            assert_eq!(
                words(&path).err(),
                Some(TableError::Unreadable),
                "{encoding} {nth}"
            );
        }
    }
}
