use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use peroun_lib::viewer::access::{Granted, ViewerState};
use peroun_lib::viewer::read::read_bytes;
use zip::CompressionMethod;
use zip::write::{SimpleFileOptions, ZipWriter};

const TOO_LARGE: &str = "Too large to show here";

fn picked(state: &ViewerState, path: &Path) -> Granted {
    match state.admit_picked(path) {
        Ok((_id, g)) => g,
        Err(e) => panic!("{path:?}: {e}"),
    }
}

// A document whose body inflates from a few kilobytes to past the dense-part floor.
fn dense_document() -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    writer.start_file("[Content_Types].xml", deflated).unwrap();
    writer.write_all(b"<Types/>").unwrap();
    writer.start_file("word/document.xml", deflated).unwrap();
    let chunk = vec![b' '; 1 << 20];
    for _ in 0..=peroun_docs::PACKAGE_RATIO_FLOOR >> 20 {
        writer.write_all(&chunk).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/viewers")
        .join(name)
}

#[test]
fn a_document_that_inflates_far_is_refused_before_the_webview_unpacks_it() {
    let dir = tempfile::tempdir().unwrap();
    let state = ViewerState::default();
    let bomb = dir.path().join("fake-bomb.docx");
    let bytes = dense_document();
    assert!(bytes.len() < 1 << 20);
    fs::write(&bomb, &bytes).unwrap();
    assert_eq!(read_bytes(&picked(&state, &bomb)), Err(TOO_LARGE.into()));

    let renamed = dir.path().join("fake-bomb.zip");
    fs::write(&renamed, &bytes).unwrap();
    assert_eq!(read_bytes(&picked(&state, &renamed)), Err(TOO_LARGE.into()));
}

#[test]
fn a_plain_document_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let state = ViewerState::default();
    let bytes = fs::read(fixture("eta.docx")).unwrap();
    let path = dir.path().join("eta.docx");
    fs::write(&path, &bytes).unwrap();
    assert_eq!(read_bytes(&picked(&state, &path)).unwrap(), bytes);
}

// One varying byte in 64 keeps the body near 18:1, under the dense-part ratio.
fn wordy_document(len: u64) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    writer.start_file("word/document.xml", deflated).unwrap();
    let mut chunk = vec![b'a'; 1 << 16];
    let mut seed: u32 = 7;
    let mut left = len;
    while left > 0 {
        for at in (0..chunk.len()).step_by(64) {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            chunk[at] = b'a' + (seed >> 24) as u8 % 26;
        }
        let n = left.min(chunk.len() as u64) as usize;
        writer.write_all(&chunk[..n]).unwrap();
        left -= n as u64;
    }
    writer.finish().unwrap().into_inner()
}

#[test]
fn a_document_whose_text_passes_the_xml_bound_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let state = ViewerState::default();
    let bytes = wordy_document(peroun_docs::MAX_DOCX_XML_PART + (1 << 20));
    assert_eq!(peroun_docs::check_package(&bytes), Ok(()));
    let path = dir.path().join("fake-long.docx");
    fs::write(&path, &bytes).unwrap();
    assert_eq!(read_bytes(&picked(&state, &path)), Err(TOO_LARGE.into()));
}

// The end record counts one header of two, so only the first is in the archive this side reads.
fn under_counted_document() -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    writer.start_file("word/document.xml", deflated).unwrap();
    writer.write_all(b"<w:document/>").unwrap();
    writer.start_file("word/fake-hidden.xml", deflated).unwrap();
    writer.write_all(&vec![b'<'; 1 << 16]).unwrap();
    let mut bytes = writer.finish().unwrap().into_inner();
    let end = bytes.windows(4).rposition(|w| w == b"PK\x05\x06").unwrap();
    for at in [end + 8, end + 10] {
        bytes[at..at + 2].copy_from_slice(&1u16.to_le_bytes());
    }
    bytes
}

#[test]
fn a_document_whose_end_record_under_counts_its_parts_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let state = ViewerState::default();
    let path = dir.path().join("fake-hidden.docx");
    fs::write(&path, under_counted_document()).unwrap();
    assert_eq!(
        read_bytes(&picked(&state, &path)),
        Err("The file could not be read".into())
    );
}
