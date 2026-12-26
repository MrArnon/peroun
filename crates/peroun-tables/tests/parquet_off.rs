#![cfg(not(feature = "parquet"))]

use std::path::Path;

use peroun_tables::{Table, TableError};

fn fixture(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/viewers")
        .join(name)
}

#[test]
fn a_parquet_file_is_left_to_the_default_app() {
    for name in ["epsilon-gzip.parquet", "epsilon-zstd.parquet"] {
        let opened = Table::open(&fixture(name)).map(drop);
        assert_eq!(opened, Err(TableError::Unsupported), "{name}");
    }
}

#[test]
fn parquet_is_refused_by_its_magic_or_its_name() {
    let dir = tempfile::tempdir().unwrap();
    let mut magic = b"PAR1".to_vec();
    magic.extend_from_slice(&[0xFF; 32]);
    magic.extend_from_slice(&u32::MAX.to_le_bytes());
    magic.extend_from_slice(b"PAR1");
    for (name, bytes) in [
        ("hostile.parquet", magic.as_slice()),
        ("hostile.csv", magic.as_slice()),
        ("plain.parquet", b"a,b\n1,2\n".as_slice()),
    ] {
        let path = dir.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        assert_eq!(
            Table::open(&path).map(drop),
            Err(TableError::Unsupported),
            "{name}"
        );
    }
}
