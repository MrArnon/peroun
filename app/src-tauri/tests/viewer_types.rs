use peroun_lib::viewer::docs::{
    NotebookCell, NotebookImage, NotebookOutput, SlideBlock, SlideParagraph,
};
use peroun_lib::viewer::tables::{
    CellRef, ColumnType, TableColumn, TableFormat, TableInfo, TableSort,
};
use peroun_lib::viewer::{RepoPath, TextEncoding, ViewKind, ViewerFile};
use serde_json::{Value, json, to_value};

fn image() -> NotebookImage {
    NotebookImage {
        media_type: "image/png".into(),
        data_base64: "ZmFrZQ==".into(),
    }
}

#[test]
fn viewer_types_serialise_in_camel_case() {
    let file = ViewerFile {
        id: "v-fake-1".into(),
        path: "/fake/repo/src/alpha.ts".into(),
        name: "alpha.ts".into(),
        kind: ViewKind::Code,
        bytes: 12,
        modified_ms: 1_700_000_000_000,
        media_type: Some("text/plain".into()),
        language: Some("ts".into()),
        too_large: false,
        repo: Some(RepoPath {
            cwd: "/fake/repo".into(),
            path: "src/alpha.ts".into(),
        }),
        relative: Some("src/alpha.ts".into()),
        quick_look: true,
    };
    assert_eq!(
        to_value(&file).unwrap(),
        json!({
            "id": "v-fake-1", "path": "/fake/repo/src/alpha.ts", "name": "alpha.ts",
            "kind": "code", "bytes": 12, "modifiedMs": 1_700_000_000_000_u64,
            "mediaType": "text/plain", "language": "ts", "tooLarge": false,
            "repo": { "cwd": "/fake/repo", "path": "src/alpha.ts" },
            "relative": "src/alpha.ts", "quickLook": true
        })
    );

    let table = TableInfo {
        table_id: "t-fake-1".into(),
        format: TableFormat::Csv,
        sheets: vec!["Sheet1".into()],
        sheet: 0,
        columns: vec![TableColumn {
            name: "amount".into(),
            kind: ColumnType::Number,
        }],
        rows: 1200,
        counting: false,
        header: true,
        delimiter: Some(",".into()),
        encoding: Some("utf-8".into()),
        sort: Some(TableSort {
            column: 0,
            descending: true,
        }),
        note: None,
        isolated: false,
        filtered: None,
        filtering: false,
    };
    assert_eq!(
        to_value(&table).unwrap(),
        json!({
            "tableId": "t-fake-1", "format": "csv", "sheets": ["Sheet1"], "sheet": 0,
            "columns": [{ "name": "amount", "type": "number" }], "rows": 1200,
            "counting": false, "header": true, "delimiter": ",", "encoding": "utf-8",
            "sort": { "column": 0, "descending": true }, "note": null,
            "isolated": false, "filtered": null, "filtering": false
        })
    );

    let columns = [
        (ColumnType::Text, "text"),
        (ColumnType::Number, "number"),
        (ColumnType::Date, "date"),
        (ColumnType::Bool, "bool"),
        (ColumnType::Mixed, "mixed"),
    ];
    for (kind, name) in columns {
        assert_eq!(to_value(&kind).unwrap(), json!(name));
    }
    let formats = [
        (TableFormat::Csv, "csv"),
        (TableFormat::Tsv, "tsv"),
        (TableFormat::Xlsx, "xlsx"),
        (TableFormat::Xlsm, "xlsm"),
        (TableFormat::Xlsb, "xlsb"),
        (TableFormat::Ods, "ods"),
        (TableFormat::Parquet, "parquet"),
    ];
    for (format, name) in formats {
        assert_eq!(to_value(&format).unwrap(), json!(name));
    }
    let cell: CellRef = serde_json::from_value(json!({ "row": 7, "column": 2 })).unwrap();
    assert_eq!(to_value(&cell).unwrap(), json!({ "row": 7, "column": 2 }));

    let outputs = [
        (
            NotebookOutput::Text {
                stream: None,
                text: "fake out".into(),
                spans: None,
            },
            json!({ "kind": "text", "stream": null, "text": "fake out", "spans": null }),
        ),
        (
            NotebookOutput::Image(image()),
            json!({ "kind": "image", "mediaType": "image/png", "dataBase64": "ZmFrZQ==" }),
        ),
        (
            NotebookOutput::Html {
                html: "<p>fake</p>".into(),
            },
            json!({ "kind": "html", "html": "<p>fake</p>" }),
        ),
        (
            NotebookOutput::Markdown {
                text: "*fake*".into(),
            },
            json!({ "kind": "markdown", "text": "*fake*" }),
        ),
        (
            NotebookOutput::Error {
                name: "FakeError".into(),
                value: "fake value".into(),
                traceback: vec!["fake line".into()],
                traceback_spans: None,
            },
            json!({
                "kind": "error", "name": "FakeError", "value": "fake value",
                "traceback": ["fake line"], "tracebackSpans": null
            }),
        ),
        (
            NotebookOutput::Omitted {
                media_types: vec!["application/vnd.fake+json".into()],
            },
            json!({ "kind": "omitted", "mediaTypes": ["application/vnd.fake+json"] }),
        ),
    ];
    for (output, want) in outputs {
        assert_eq!(to_value(&output).unwrap(), want);
    }

    let cells = [
        (
            NotebookCell::Markdown {
                source: "# Fake".into(),
                attachments: [("fake.png".to_string(), image())].into_iter().collect(),
            },
            json!({
                "kind": "markdown", "source": "# Fake",
                "attachments": { "fake.png": { "mediaType": "image/png", "dataBase64": "ZmFrZQ==" } }
            }),
        ),
        (
            NotebookCell::Code {
                source: "print(1)".into(),
                execution_count: Some(3),
                outputs: vec![],
            },
            json!({ "kind": "code", "source": "print(1)", "executionCount": 3, "outputs": [] }),
        ),
        (
            NotebookCell::Raw {
                source: "fake raw".into(),
            },
            json!({ "kind": "raw", "source": "fake raw" }),
        ),
    ];
    for (cell, want) in cells {
        assert_eq!(to_value(&cell).unwrap(), want);
    }

    let blocks = [
        (
            SlideBlock::Text {
                paragraphs: vec![SlideParagraph {
                    level: 1,
                    bullet: true,
                    text: "Fake point".into(),
                }],
            },
            json!({
                "kind": "text",
                "paragraphs": [{ "level": 1, "bullet": true, "text": "Fake point" }]
            }),
        ),
        (
            SlideBlock::Table {
                rows: vec![vec!["a".into(), "b".into()]],
            },
            json!({ "kind": "table", "rows": [["a", "b"]] }),
        ),
        (
            SlideBlock::Picture { name: None },
            json!({ "kind": "picture", "name": null }),
        ),
    ];
    for (block, want) in blocks {
        assert_eq!(to_value(&block).unwrap(), want);
    }

    let encodings = [
        (TextEncoding::Utf8, "utf-8"),
        (TextEncoding::Utf8Bom, "utf-8-bom"),
        (TextEncoding::Utf16Le, "utf-16le"),
        (TextEncoding::Utf16Be, "utf-16be"),
        (TextEncoding::Lossy, "lossy"),
    ];
    for (encoding, name) in encodings {
        assert_eq!(to_value(&encoding).unwrap(), json!(name));
    }
}

#[test]
fn view_kind_names() {
    let kinds = [
        (ViewKind::Code, "code"),
        (ViewKind::Markdown, "markdown"),
        (ViewKind::Html, "html"),
        (ViewKind::Image, "image"),
        (ViewKind::Pdf, "pdf"),
        (ViewKind::Table, "table"),
        (ViewKind::Notebook, "notebook"),
        (ViewKind::Docx, "docx"),
        (ViewKind::Pptx, "pptx"),
        (ViewKind::Other, "other"),
    ];
    for (kind, name) in kinds {
        assert_eq!(to_value(&kind).unwrap(), Value::String(name.into()));
    }
}
