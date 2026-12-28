use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use peroun_lib::viewer::docs::{notebook_read_with, slides_read_with};
use serde_json::{Value, json};

const PNG_B64: &str = "iVBORw0KGgo=";

fn image() -> Value {
    json!({ "mediaType": "image/png", "dataBase64": PNG_B64 })
}

#[test]
fn notebook_dto_shapes() {
    let notebook = json!({
        "nbformat": 4,
        "nbformat_minor": 5,
        "metadata": { "kernelspec": { "name": "fake", "language": "python", "display_name": "Fake" } },
        "cells": [
            {
                "cell_type": "markdown",
                "metadata": {},
                "source": "![fake](attachment:alpha.png)",
                "attachments": { "alpha.png": { "image/png": PNG_B64 } },
            },
            {
                "cell_type": "code",
                "execution_count": 7,
                "metadata": {},
                "source": "fake_call()",
                "outputs": [
                    { "output_type": "stream", "name": "stdout", "text": "fake out\n" },
                    { "output_type": "stream", "name": "stderr", "text": "fake err\n" },
                    { "output_type": "execute_result", "execution_count": 7, "metadata": {},
                      "data": { "text/plain": "fake plain" } },
                    { "output_type": "display_data", "metadata": {},
                      "data": { "image/png": PNG_B64 } },
                    { "output_type": "display_data", "metadata": {},
                      "data": { "text/html": "<b>fake</b>" } },
                    { "output_type": "display_data", "metadata": {},
                      "data": { "text/markdown": "*fake*" } },
                    { "output_type": "error", "ename": "FakeError", "evalue": "fake value",
                      "traceback": ["fake line"] },
                    { "output_type": "display_data", "metadata": {},
                      "data": { "application/vnd.fake+json": { "fake": true } } },
                ],
            },
            {
                "cell_type": "code",
                "execution_count": null,
                "metadata": {},
                "source": "",
                "outputs": [],
            },
            { "cell_type": "raw", "metadata": {}, "source": "fake raw" },
        ],
    });
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fake.ipynb");
    std::fs::write(&path, serde_json::to_vec(&notebook).unwrap()).unwrap();

    let dto = serde_json::to_value(notebook_read_with(&path).unwrap()).unwrap();
    let expected = json!({
        "language": "python",
        "truncated": false,
        "cells": [
            { "kind": "markdown", "source": "![fake](attachment:alpha.png)",
              "attachments": { "alpha.png": image() } },
            { "kind": "code", "source": "fake_call()", "executionCount": 7, "outputs": [
                { "kind": "text", "stream": "stdout", "text": "fake out\n", "spans": null },
                { "kind": "text", "stream": "stderr", "text": "fake err\n", "spans": null },
                { "kind": "text", "stream": null, "text": "fake plain", "spans": null },
                { "kind": "image", "mediaType": "image/png", "dataBase64": PNG_B64 },
                { "kind": "html", "html": "<b>fake</b>" },
                { "kind": "markdown", "text": "*fake*" },
                { "kind": "error", "name": "FakeError", "value": "fake value",
                  "traceback": ["fake line"], "tracebackSpans": null },
                { "kind": "omitted", "mediaTypes": ["application/vnd.fake+json"] },
            ] },
            { "kind": "code", "source": "", "executionCount": null, "outputs": [] },
            { "kind": "raw", "source": "fake raw" },
        ],
    });
    assert_eq!(dto, expected);
}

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
