use peroun_docs::{
    Cell, Image, MAX_CELLS, MAX_OUTPUT_TEXT, Notebook, Output, read_notebook, strip_ansi,
};

const MIB: usize = 1024 * 1024;
const HOSTILE: usize = 60 * MIB;

fn read(bytes: &[u8]) -> Notebook {
    read_notebook(bytes).unwrap()
}

/// `prefix`, then `item,` repeated to about 60 MB, then `suffix`.
fn hostile(prefix: &str, item: &str, suffix: &str) -> Vec<u8> {
    let count = HOSTILE / (item.len() + 1);
    let mut text = String::with_capacity(prefix.len() + count * (item.len() + 1) + suffix.len());
    text.push_str(prefix);
    for index in 0..count {
        if index > 0 {
            text.push(',');
        }
        text.push_str(item);
    }
    text.push_str(suffix);
    text.into_bytes()
}

fn only_outputs(notebook: &Notebook) -> &[Output] {
    match &notebook.cells[..] {
        [Cell::Code { outputs, .. }] => outputs,
        other => panic!("expected one code cell, got {} cells", other.len()),
    }
}

#[test]
fn ignored_keys_are_not_stored() {
    let bytes = hostile(
        r#"{"nbformat":4,"metadata":{"x":["#,
        "0",
        r#"]},"cells":[]}"#,
    );
    let notebook = read(&bytes);
    assert!(notebook.cells.is_empty());
    assert!(!notebook.truncated);
}

#[test]
fn cells_past_the_bound_are_not_stored() {
    let bytes = hostile(r#"{"nbformat":4,"cells":["#, "{}", "]}");
    let notebook = read(&bytes);
    assert_eq!(notebook.cells.len(), MAX_CELLS);
    assert!(notebook.truncated);
}

#[test]
fn many_small_outputs_stay_bounded() {
    let bytes = hostile(
        r#"{"nbformat":4,"cells":[{"cell_type":"code","outputs":["#,
        "{}",
        "]}]}",
    );
    let notebook = read(&bytes);
    let outputs = only_outputs(&notebook);
    assert!(outputs.len() < 1_000_000, "{} outputs", outputs.len());
    assert_eq!(
        outputs[0],
        Output::Omitted {
            media_types: vec![]
        }
    );
    assert!(notebook.truncated);
}

#[test]
fn many_traceback_lines_stay_bounded() {
    let bytes = hostile(
        r#"{"nbformat":4,"cells":[{"cell_type":"code","outputs":[{"output_type":"error","traceback":["#,
        r#""""#,
        "]}]}]}",
    );
    let notebook = read(&bytes);
    let [Output::Error { traceback, .. }] = only_outputs(&notebook) else {
        panic!("expected one error output");
    };
    assert!(traceback.len() < 1_000_000, "{} lines", traceback.len());
    assert!(notebook.truncated);
}

#[test]
fn many_media_types_stay_bounded() {
    let mut bytes = br#"{"nbformat":4,"cells":[{"cell_type":"code","outputs":[{"data":{"#.to_vec();
    let count = HOSTILE / 12;
    for index in 0..count {
        if index > 0 {
            bytes.push(b',');
        }
        bytes.extend_from_slice(format!(r#""t{index:07}":0"#).as_bytes());
    }
    bytes.extend_from_slice(b"}}]}]}");
    let notebook = read(&bytes);
    let [Output::Omitted { media_types }] = only_outputs(&notebook) else {
        panic!("expected one omitted output");
    };
    assert!(media_types.len() < count, "{} types", media_types.len());
    assert!(media_types.is_sorted());
    assert!(notebook.truncated);
}

#[test]
fn many_attachments_stay_bounded() {
    let mut bytes =
        br#"{"nbformat":4,"cells":[{"cell_type":"markdown","source":"","attachments":{"#.to_vec();
    let count = HOSTILE / 30;
    for index in 0..count {
        if index > 0 {
            bytes.push(b',');
        }
        bytes.extend_from_slice(format!(r#""a{index:07}":{{"image/png":""}}"#).as_bytes());
    }
    bytes.extend_from_slice(b"}}]}");
    let notebook = read(&bytes);
    let [Cell::Markdown { attachments, .. }] = &notebook.cells[..] else {
        panic!("expected one markdown cell");
    };
    assert!(
        attachments.len() < count,
        "{} attachments",
        attachments.len()
    );
    assert!(notebook.truncated);
}

#[test]
fn a_cut_output_gives_back_its_memory() {
    let text = "x".repeat(3 * MAX_OUTPUT_TEXT);
    let bytes = format!(
        r#"{{"nbformat":4,"cells":[{{"cell_type":"code","outputs":[{{"output_type":"stream","name":"stdout","text":"{text}"}}]}}]}}"#
    );
    let notebook = read(bytes.as_bytes());
    let [Output::Text { text, .. }] = only_outputs(&notebook) else {
        panic!("expected one text output");
    };
    assert_eq!(text.len(), MAX_OUTPUT_TEXT);
    assert!(text.capacity() < 2 * MAX_OUTPUT_TEXT, "{}", text.capacity());
}

#[test]
fn key_order_does_not_matter() {
    let bytes = br#"{"cells":[
        {"outputs":[{"text":"fake out","name":"stdout","output_type":"stream"}],"cell_type":"code"},
        {"outputs":[{"data":{"text/plain":"never shown"}}],"source":"m","cell_type":"markdown"}
    ],"metadata":{"language_info":{"name":"R"}},"nbformat":4}"#;
    let notebook = read(bytes);
    assert_eq!(notebook.language.as_deref(), Some("r"));
    let [Cell::Code { outputs, .. }, Cell::Markdown { source, .. }] = &notebook.cells[..] else {
        panic!("expected a code and a markdown cell");
    };
    assert_eq!(source, "m");
    let [Output::Text { text, .. }] = &outputs[..] else {
        panic!("expected one text output");
    };
    assert_eq!(text, "fake out");
}

#[test]
fn unpadded_base64_is_an_image() {
    let bytes = br#"{"nbformat":4,"cells":[{"cell_type":"code","outputs":[{"data":{"image/png":"iVBORw0KGgo"}}]}]}"#;
    let notebook = read(bytes);
    assert_eq!(
        only_outputs(&notebook),
        [Output::Image(Image {
            media_type: "image/png",
            data_base64: "iVBORw0KGgo=".to_string(),
        })]
    );
    for broken in ["iVBORw0KG", "iVBOR=w0", "iVBORw0K==="] {
        let bytes = format!(
            r#"{{"nbformat":4,"cells":[{{"cell_type":"code","outputs":[{{"data":{{"image/png":"{broken}"}}}}]}}]}}"#
        );
        let notebook = read(bytes.as_bytes());
        assert_eq!(
            only_outputs(&notebook),
            [Output::Omitted {
                media_types: vec!["image/png".to_string()]
            }],
            "{broken}"
        );
    }
}

#[test]
fn malformed_escapes_keep_visible_text() {
    assert_eq!(strip_ansi("a\u{1b}[\nbc"), "a\nbc");
    assert_eq!(strip_ansi("a\u{1b}[12\u{7}b"), "ab");
    assert_eq!(strip_ansi("a\u{1b}\nb"), "a\nb");
    assert_eq!(strip_ansi("a\u{1b}\u{e9}b"), "a\u{e9}b");
    assert_eq!(strip_ansi("a\u{1b}(Bb"), "ab");
    assert_eq!(strip_ansi("a\u{1b}\u{1b}[1mb"), "ab");
    assert_eq!(strip_ansi("a\u{1b}=b"), "ab");
}
