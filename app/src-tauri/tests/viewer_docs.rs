use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use peroun_lib::viewer::docs::slides_read_with;
use serde_json::{Value, json};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/viewers")
        .join(name)
}

fn keys(value: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    keys
}

#[test]
fn slides_dto_shapes() {
    let deck = slides_read_with(&fixture("theta.pptx")).expect("the deck");
    let deck = serde_json::to_value(&deck).unwrap();
    assert_eq!(keys(&deck), ["slides", "thumbnail", "truncated"]);
    assert_eq!(deck["truncated"], json!(false));

    let slides = deck["slides"].as_array().expect("slides");
    assert_eq!(slides.len(), 3);
    for slide in slides {
        assert_eq!(
            keys(slide),
            ["blocks", "hidden", "notes", "number", "title"]
        );
    }

    let text = &slides[0];
    assert_eq!(text["number"], json!(1));
    assert_eq!(text["hidden"], json!(false));
    assert_eq!(text["title"], json!("First slide"));
    assert_eq!(text["notes"], Value::Null);
    assert_eq!(
        text["blocks"],
        json!([{ "kind": "text", "paragraphs": [
            { "level": 0, "bullet": true, "text": "Top point" },
            { "level": 1, "bullet": true, "text": "Second level" },
            { "level": 2, "bullet": true, "text": "Third level" },
            { "level": 0, "bullet": true, "text": "Back to top" },
        ] }])
    );

    let table = &slides[1];
    assert_eq!(table["number"], json!(2));
    assert_eq!(table["hidden"], json!(true));
    assert_eq!(table["title"], json!("Hidden slide"));
    assert_eq!(
        table["blocks"],
        json!([{ "kind": "table", "rows": [["metric", "value"], ["alpha", "12"]] }])
    );

    let picture = &slides[2];
    assert_eq!(picture["number"], json!(3));
    assert_eq!(picture["title"], json!("Third slide"));
    assert_eq!(
        picture["blocks"],
        json!([{ "kind": "picture", "name": "test card" }])
    );
    assert_eq!(picture["notes"], json!("Synthetic speaker notes."));

    let thumbnail = &deck["thumbnail"];
    assert_eq!(keys(thumbnail), ["dataBase64", "mediaType"]);
    assert_eq!(thumbnail["mediaType"], json!("image/jpeg"));
    let bytes = STANDARD
        .decode(thumbnail["dataBase64"].as_str().expect("base64 text"))
        .expect("valid base64");
    let mut archive = zip::ZipArchive::new(File::open(fixture("theta.pptx")).unwrap()).unwrap();
    let mut stored = Vec::new();
    archive
        .by_name("docProps/thumbnail.jpeg")
        .unwrap()
        .read_to_end(&mut stored)
        .unwrap();
    assert_eq!(bytes, stored);
}
