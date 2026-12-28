use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use peroun_docs::{
    Cell, Image, MAX_CELLS, MAX_IMAGE_BYTES, MAX_OUTPUT_TEXT, NotebookError, Output, Stream,
    read_notebook, strip_ansi,
};
use serde_json::{Value, json};

const PNG_B64: &str = "iVBORw0KGgo=";

fn bytes_of(notebook: &Value) -> Vec<u8> {
    serde_json::to_vec(notebook).unwrap()
}

fn with_cells(cells: Value) -> Vec<u8> {
    bytes_of(&json!({
        "nbformat": 4,
        "nbformat_minor": 5,
        "metadata": {},
        "cells": cells,
    }))
}

fn code_with(outputs: Value) -> Value {
    json!({
        "cell_type": "code",
        "execution_count": 1,
        "metadata": {},
        "source": "fake_call()",
        "outputs": outputs,
    })
}

fn outputs_of(outputs: Value) -> (Vec<Output>, bool) {
    let notebook = read_notebook(&with_cells(json!([code_with(outputs)]))).unwrap();
    match notebook.cells.into_iter().next() {
        Some(Cell::Code { outputs, .. }) => (outputs, notebook.truncated),
        other => panic!("expected a code cell, got {other:?}"),
    }
}

fn single_output(output: Value) -> Output {
    let (mut outputs, _) = outputs_of(json!([output]));
    assert_eq!(outputs.len(), 1);
    outputs.remove(0)
}

fn bundle(data: Value) -> Value {
    json!({ "output_type": "display_data", "data": data, "metadata": {} })
}

fn png(data_base64: &str) -> Output {
    Output::Image(Image {
        media_type: "image/png",
        data_base64: data_base64.to_string(),
    })
}

fn source_of(cell: &Cell) -> &str {
    match cell {
        Cell::Markdown { source, .. } | Cell::Code { source, .. } | Cell::Raw { source } => source,
    }
}

#[test]
fn cells_in_order() {
    let notebook = read_notebook(&with_cells(json!([
        { "cell_type": "markdown", "metadata": {}, "source": "# Fake title" },
        {
            "cell_type": "code",
            "execution_count": 3,
            "metadata": {},
            "source": "fake_value = 1",
            "outputs": [],
        },
        { "cell_type": "raw", "metadata": {}, "source": "fake raw text" },
        { "cell_type": "fake-kind", "metadata": {}, "source": "fake other kind" },
    ])))
    .unwrap();
    assert!(!notebook.truncated);
    assert_eq!(notebook.cells.len(), 4);
    assert_eq!(
        notebook.cells[0],
        Cell::Markdown {
            source: "# Fake title".to_string(),
            attachments: Default::default(),
        }
    );
    assert_eq!(
        notebook.cells[1],
        Cell::Code {
            source: "fake_value = 1".to_string(),
            execution_count: Some(3),
            outputs: vec![],
        }
    );
    assert_eq!(
        notebook.cells[2],
        Cell::Raw {
            source: "fake raw text".to_string()
        }
    );
    assert_eq!(
        notebook.cells[3],
        Cell::Raw {
            source: "fake other kind".to_string()
        }
    );
}

#[test]
fn source_as_string_or_list() {
    let notebook = read_notebook(&with_cells(json!([
        { "cell_type": "markdown", "metadata": {}, "source": "a\nb" },
        { "cell_type": "markdown", "metadata": {}, "source": ["a\n", "b"] },
        {
            "cell_type": "code",
            "execution_count": null,
            "metadata": {},
            "source": "a\nb",
            "outputs": [],
        },
        {
            "cell_type": "code",
            "execution_count": null,
            "metadata": {},
            "source": ["a\n", "b"],
            "outputs": [],
        },
    ])))
    .unwrap();
    let sources: Vec<&str> = notebook.cells.iter().map(source_of).collect();
    assert_eq!(sources, ["a\nb"; 4]);
    for cell in &notebook.cells[2..] {
        match cell {
            Cell::Code {
                execution_count, ..
            } => assert_eq!(*execution_count, None),
            other => panic!("expected a code cell, got {other:?}"),
        }
    }
}

#[test]
fn language_from_metadata() {
    let language = |metadata: Value| {
        read_notebook(&bytes_of(&json!({
            "nbformat": 4,
            "nbformat_minor": 2,
            "metadata": metadata,
            "cells": [],
        })))
        .unwrap()
        .language
    };
    assert_eq!(
        language(json!({
            "kernelspec": { "name": "fake-kernel", "language": "Python", "display_name": "Fake" },
            "language_info": { "name": "fake-other" },
        })),
        Some("python".to_string())
    );
    assert_eq!(
        language(json!({ "language_info": { "name": "r" } })),
        Some("r".to_string())
    );
    assert_eq!(language(json!({})), None);
}

#[test]
fn output_preference() {
    assert_eq!(
        single_output(bundle(json!({
            "text/plain": "fake plain",
            "text/html": "<b>fake html</b>",
            "image/png": "iVBORw0K\nGgo=\n",
        }))),
        png(PNG_B64)
    );
    assert_eq!(
        single_output(json!({
            "output_type": "execute_result",
            "execution_count": 1,
            "data": { "text/plain": "fake plain", "text/html": ["<b>fake ", "html</b>"] },
            "metadata": {},
        })),
        Output::Html("<b>fake html</b>".to_string())
    );
    assert_eq!(
        single_output(bundle(json!({ "text/plain": ["fake\n", "plain"] }))),
        Output::Text {
            stream: None,
            text: "fake\nplain".to_string(),
            spans: None,
        }
    );
    assert_eq!(
        single_output(bundle(json!({
            "text/plain": "fake plain",
            "text/markdown": "**fake markdown**",
        }))),
        Output::Markdown("**fake markdown**".to_string())
    );
    assert_eq!(
        single_output(bundle(json!({
            "application/vnd.custom+json": { "fake": true },
        }))),
        Output::Omitted {
            media_types: vec!["application/vnd.custom+json".to_string()]
        }
    );
    assert_eq!(
        single_output(bundle(json!({
            "application/vnd.zzz-fake+json": { "fake": 1 },
            "application/javascript": "fake_script()",
        }))),
        Output::Omitted {
            media_types: vec![
                "application/javascript".to_string(),
                "application/vnd.zzz-fake+json".to_string(),
            ]
        }
    );
}

#[test]
fn stream_and_error_outputs() {
    let (outputs, _) = outputs_of(json!([
        { "output_type": "stream", "name": "stdout", "text": ["fake out\n", "more out\n"] },
        { "output_type": "stream", "name": "stderr", "text": "fake warning\n" },
        { "output_type": "stream", "name": "fake-channel", "text": "fake elsewhere\n" },
        {
            "output_type": "error",
            "ename": "FakeError",
            "evalue": "fake value",
            "traceback": ["fake line one", "fake line two"],
        },
    ]));
    assert_eq!(
        outputs,
        vec![
            Output::Text {
                stream: Some(Stream::Stdout),
                text: "fake out\nmore out\n".to_string(),
                spans: None,
            },
            Output::Text {
                stream: Some(Stream::Stderr),
                text: "fake warning\n".to_string(),
                spans: None,
            },
            Output::Text {
                stream: None,
                text: "fake elsewhere\n".to_string(),
                spans: None,
            },
            Output::Error {
                name: "FakeError".to_string(),
                value: "fake value".to_string(),
                traceback: vec!["fake line one".to_string(), "fake line two".to_string()],
                traceback_spans: None,
            },
        ]
    );
}

#[test]
fn ansi_is_removed() {
    assert_eq!(strip_ansi("\u{1b}[0;31mValueError\u{1b}[0m"), "ValueError");
    assert_eq!(
        strip_ansi("\u{1b}]8;;https://example.invalid/fake\u{7}fake link\u{1b}]8;;\u{1b}\\"),
        "fake link"
    );
    assert_eq!(strip_ansi("fake\u{7}bell"), "fakebell");
    assert_eq!(strip_ansi("a\tb\nc"), "a\tb\nc");

    let error = single_output(json!({
        "output_type": "error",
        "ename": "\u{1b}[0;31mFakeError\u{1b}[0m",
        "evalue": "\u{1b}[1mfake value\u{1b}[0m",
        "traceback": ["\u{1b}[0;32mfake line one\u{1b}[0m", "fake\u{7} line two"],
    }));
    assert_eq!(
        error,
        Output::Error {
            name: "FakeError".to_string(),
            value: "fake value".to_string(),
            traceback: vec!["fake line one".to_string(), "fake line two".to_string()],
            traceback_spans: Some(vec![
                vec![peroun_docs::ansi::AnsiSpan {
                    text: "fake line one".to_string(),
                    fg: Some(2),
                    bg: None,
                    bold: false,
                    italic: false,
                    underline: false,
                }],
                vec![peroun_docs::ansi::AnsiSpan {
                    text: "fake line two".to_string(),
                    fg: None,
                    bg: None,
                    bold: false,
                    italic: false,
                    underline: false,
                }],
            ]),
        }
    );
}

#[test]
fn attachments_in_markdown_cells() {
    let notebook = read_notebook(&with_cells(json!([{
        "cell_type": "markdown",
        "metadata": {},
        "source": "![fake](attachment:alpha.png)",
        "attachments": { "alpha.png": { "image/png": PNG_B64 } },
    }])))
    .unwrap();
    match &notebook.cells[0] {
        Cell::Markdown { attachments, .. } => {
            assert_eq!(attachments.len(), 1);
            assert_eq!(
                attachments.get("alpha.png"),
                Some(&Image {
                    media_type: "image/png",
                    data_base64: PNG_B64.to_string(),
                })
            );
        }
        other => panic!("expected a markdown cell, got {other:?}"),
    }
}

#[test]
fn svg_outputs_are_images() {
    let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"2\" height=\"2\"></svg>\n";
    match single_output(bundle(json!({
        "image/svg+xml": ["<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"2\" height=\"2\">", "</svg>\n"],
        "text/plain": "<Fake figure>",
    }))) {
        Output::Image(image) => {
            assert_eq!(image.media_type, "image/svg+xml");
            assert_eq!(STANDARD.decode(&image.data_base64).unwrap(), svg.as_bytes());
        }
        other => panic!("expected an image, got {other:?}"),
    }
}

fn png_of_size(bytes: usize) -> Value {
    bundle(json!({ "image/png": STANDARD.encode(vec![0u8; bytes]) }))
}

fn omitted_png() -> Output {
    Output::Omitted {
        media_types: vec!["image/png".to_string()],
    }
}

#[test]
fn bounds_cut_and_say_so() {
    let cells: Vec<Value> = (0..MAX_CELLS + 1)
        .map(|i| json!({ "cell_type": "raw", "metadata": {}, "source": format!("fake {i}") }))
        .collect();
    let notebook = read_notebook(&with_cells(Value::Array(cells))).unwrap();
    assert!(notebook.truncated);
    assert_eq!(notebook.cells.len(), MAX_CELLS);
    assert_eq!(source_of(&notebook.cells[MAX_CELLS - 1]), "fake 1999");

    let long = "€".repeat(500_000);
    let (outputs, truncated) = outputs_of(json!([
        { "output_type": "stream", "name": "stdout", "text": long.clone() },
    ]));
    assert!(truncated);
    match &outputs[0] {
        Output::Text { stream, text, .. } => {
            assert_eq!(*stream, Some(Stream::Stdout));
            assert!(text.len() <= MAX_OUTPUT_TEXT);
            assert!(text.len() > MAX_OUTPUT_TEXT - "€".len());
            assert!(long.starts_with(text.as_str()));
        }
        other => panic!("expected text, got {other:?}"),
    }

    let (outputs, truncated) = outputs_of(json!([png_of_size(6 * 1024 * 1024)]));
    assert!(truncated);
    assert_eq!(outputs, vec![omitted_png()]);

    let images: Vec<Value> = (0..5)
        .map(|_| png_of_size(MAX_IMAGE_BYTES / 10 * 9))
        .collect();
    let (outputs, truncated) = outputs_of(Value::Array(images));
    assert!(truncated);
    assert_eq!(outputs.len(), 5);
    for output in &outputs[..4] {
        assert!(
            matches!(output, Output::Image(image) if image.media_type == "image/png"),
            "expected the first four images kept"
        );
    }
    assert_eq!(outputs[4], omitted_png());

    let (outputs, _) = outputs_of(json!([bundle(json!({ "image/png": "iVBO<Rw0KGgo=" }))]));
    assert_eq!(outputs, vec![omitted_png()]);
}

#[test]
fn old_or_broken_notebooks_fail_cleanly() {
    let old = bytes_of(&json!({
        "nbformat": 3,
        "nbformat_minor": 0,
        "metadata": {},
        "worksheets": [{ "cells": [] }],
    }));
    let error = read_notebook(&old).unwrap_err();
    assert_eq!(error, NotebookError::TooOld);
    assert_eq!(
        error.message(),
        "This notebook format is too old to show here"
    );

    for broken in [&b"{}"[..], b"[]", b"{ not json"] {
        let error = read_notebook(broken).unwrap_err();
        assert_eq!(error, NotebookError::Unreadable);
        assert_eq!(error.message(), "This notebook could not be read");
    }
}
