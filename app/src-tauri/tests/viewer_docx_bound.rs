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
