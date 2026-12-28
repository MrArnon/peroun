use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use peroun_docs::DeckError;
use peroun_docs::layout::{read_layout, read_media};
use peroun_lib::viewer::access::ViewerState;
use peroun_lib::viewer::docs::{slides_layout_with, slides_media_with};
use serde_json::{Number, Value};
use zip::write::{SimpleFileOptions, ZipWriter};
use zip::{CompressionMethod, ZipArchive};

const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/viewers-4b/slides")
        .join(name)
}

fn base() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let real = fs::canonicalize(tmp.path()).unwrap();
    (tmp, real)
}

fn granted(state: &ViewerState, path: &Path) -> String {
    match state.admit_picked(path) {
        Ok((id, _granted)) => id,
        Err(e) => panic!("{path:?}: {e}"),
    }
}

// Numbers compared by value, so 44 and 44.0 are the same answer.
fn normal(value: &Value) -> Value {
    match value {
        Value::Number(n) => Value::Number(Number::from_f64(n.as_f64().unwrap()).unwrap()),
        Value::Array(items) => Value::Array(items.iter().map(normal).collect()),
        Value::Object(map) => {
            Value::Object(map.iter().map(|(k, v)| (k.clone(), normal(v))).collect())
        }
        other => other.clone(),
    }
}

fn expected(deck: &str) -> Value {
    let text = fs::read_to_string(fixture(&format!("{deck}.layout.json"))).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn entries(path: &Path) -> Vec<(String, Vec<u8>)> {
    let mut archive = ZipArchive::new(File::open(path).unwrap()).unwrap();
    (0..archive.len())
        .map(|i| {
            let mut entry = archive.by_index(i).unwrap();
            let name = entry.name().unwrap().to_string();
            let mut body = Vec::new();
            entry.read_to_end(&mut body).unwrap();
            (name, body)
        })
        .collect()
}

fn write_entries(path: &Path, parts: &[(String, Vec<u8>)]) {
    let mut zip = ZipWriter::new(File::create(path).unwrap());
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, body) in parts {
        zip.start_file(name.as_str(), options).unwrap();
        zip.write_all(body).unwrap();
    }
    zip.finish().unwrap();
}

fn part<'a>(parts: &'a [(String, Vec<u8>)], name: &str) -> &'a [u8] {
    &parts
        .iter()
        .find(|(n, _)| n == name)
        .unwrap_or_else(|| panic!("{name}"))
        .1
}

#[test]
fn layout_answers_for_a_granted_deck() {
    let (_tmp, base) = base();
    let state = ViewerState::default();
    let path = base.join("sigma-shapes.pptx");
    fs::copy(fixture("sigma-shapes.pptx"), &path).unwrap();
    let id = granted(&state, &path);
    match slides_layout_with(&state, &id) {
        Ok(deck) => assert_eq!(
            normal(&serde_json::to_value(&deck).unwrap()),
            normal(&expected("sigma-shapes"))
        ),
        Err(e) => panic!("the granted deck: {e}"),
    }

    assert!(
        slides_layout_with(&state, "0123456789abcdef0123456789abcdef").is_err(),
        "an id never granted"
    );

    let text = base.join("fake-notes.txt");
    fs::write(&text, "fake notes, not a deck").unwrap();
    let text_id = granted(&state, &text);
    assert!(
        slides_layout_with(&state, &text_id).is_err(),
        "a file of another kind"
    );

    fs::write(&path, b"%PDF-1.7\n% fake pdf, not a deck\n").unwrap();
    assert!(
        slides_layout_with(&state, &id).is_err(),
        "the file's kind changed"
    );
}

#[test]
fn media_only_for_named_parts() {
    let (_tmp, base) = base();
    let state = ViewerState::default();
    let mut parts = entries(&fixture("sigma-shapes.pptx"));
    let mut stray = PNG_MAGIC.to_vec();
    stray.extend_from_slice(b"fake stray picture");
    parts.push(("ppt/media/image9.png".to_string(), stray));
    let path = base.join("fake-sigma.pptx");
    write_entries(&path, &parts);

    let id = granted(&state, &path);
    let deck = slides_layout_with(&state, &id).unwrap_or_else(|e| panic!("layout: {e}"));
    let model = serde_json::to_value(&deck).unwrap();
    assert!(
        !model.to_string().contains("image9"),
        "the model does not name the stray part"
    );

    for named in ["ppt/media/image1.png", "ppt/media/image2.png"] {
        match slides_media_with(&state, &id, named) {
            Ok(bytes) => assert_eq!(bytes, part(&parts, named), "{named}"),
            Err(e) => panic!("{named}: {e}"),
        }
    }
    for unnamed in [
        "ppt/media/image9.png",
        "ppt/slides/slide1.xml",
        "[Content_Types].xml",
        "ppt/media/../media/image9.png",
        "",
    ] {
        assert!(
            slides_media_with(&state, &id, unnamed).is_err(),
            "{unnamed:?} was served"
        );
    }
    assert!(
        slides_media_with(
            &state,
            "0123456789abcdef0123456789abcdef",
            "ppt/media/image1.png"
        )
        .is_err(),
        "an id never granted"
    );

    let core =
        read_layout(File::open(&path).unwrap()).unwrap_or_else(|e| panic!("{}", e.message()));
    match read_media(File::open(&path).unwrap(), "ppt/media/image9.png", &core) {
        Ok(_) => panic!("the core served a part its model does not name"),
        Err(e) => assert!(matches!(e, DeckError::Unreadable), "{}", e.message()),
    }
    match read_media(File::open(&path).unwrap(), "ppt/media/image1.png", &core) {
        Ok(bytes) => assert_eq!(bytes, part(&parts, "ppt/media/image1.png")),
        Err(e) => panic!("{}", e.message()),
    }
}
