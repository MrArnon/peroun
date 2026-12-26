use peroun_lsp::types::{
    COMPLETION_ITEM_OVERHEAD, Completion, Diagnostic, Hover, Location, MAX_COMPLETION_BYTES,
    MAX_COMPLETION_ITEMS, MAX_DETAIL_CHARS, MAX_DIAGNOSTICS, MAX_HOVER_CHARS, MAX_LABEL_CHARS,
    MAX_MESSAGE_CHARS, MAX_TARGETS, Position, Range, Severity, clean_text, completions_from,
    diagnostics_from, hover_from, locations_from,
};
use serde_json::{Value, json};

fn bytes(value: &Value) -> Vec<u8> {
    serde_json::to_vec(value).unwrap()
}

fn range(a: (u32, u32), b: (u32, u32)) -> Range {
    Range {
        start: Position {
            line: a.0,
            character: a.1,
        },
        end: Position {
            line: b.0,
            character: b.1,
        },
    }
}

fn range_json(a: (u32, u32), b: (u32, u32)) -> Value {
    json!({ "start": { "line": a.0, "character": a.1 }, "end": { "line": b.0, "character": b.1 } })
}

#[test]
fn completion_is_capped() {
    let many: Vec<Value> = (0..1_500)
        .map(|i| json!({ "label": format!("fake{i}") }))
        .collect();
    let list = completions_from(&bytes(&Value::Array(many.clone())));
    assert_eq!(list.items.len(), MAX_COMPLETION_ITEMS);
    assert!(list.incomplete);
    assert_eq!(list.items[0].label, "fake0");
    assert_eq!(list.items[999].label, "fake999");

    let list = completions_from(&bytes(&json!({ "isIncomplete": false, "items": many })));
    assert_eq!(list.items.len(), MAX_COMPLETION_ITEMS);
    assert!(list.incomplete);

    let item = json!({
        "label": "é".repeat(300),
        "detail": "d".repeat(600),
        "documentation": { "kind": "markdown", "value": "fake documentation" },
    });
    let list = completions_from(&bytes(&json!({ "isIncomplete": false, "items": [item] })));
    assert!(!list.incomplete);
    assert_eq!(list.items.len(), 1);
    assert_eq!(list.items[0].label, "é".repeat(MAX_LABEL_CHARS));
    assert_eq!(list.items[0].detail, Some("d".repeat(MAX_DETAIL_CHARS)));
    assert!(list.items.iter().all(|item| item.documentation.is_none()));

    let list = completions_from(&bytes(
        &json!({ "isIncomplete": true, "items": [{ "label": "x" }] }),
    ));
    assert!(list.incomplete);
}

#[test]
fn completion_bytes_are_budgeted() {
    let item = json!({ "label": "l".repeat(200), "detail": "d".repeat(500) });
    let items: Vec<Value> = (0..1_000).map(|_| item.clone()).collect();
    let list = completions_from(&bytes(&json!({ "isIncomplete": false, "items": items })));
    let weight = 200 + 500 + 200 + COMPLETION_ITEM_OVERHEAD;
    assert_eq!(weight, 964);
    assert_eq!(MAX_COMPLETION_BYTES / weight, 543);
    assert!(543 * weight <= MAX_COMPLETION_BYTES && 544 * weight > MAX_COMPLETION_BYTES);
    assert_eq!(list.items.len(), 543);
    assert!(list.incomplete);
    assert_eq!(list.items[0].insert, "l".repeat(200));
    assert_eq!(list.items[0].sort_text, None);
    assert_eq!(list.items[0].filter_text, None);
}

#[test]
fn completion_edits_stay_on_one_line() {
    let raw = json!([
        {
            "label": "fakeTwoLines",
            "insertText": "fakeInsert",
            "textEdit": { "range": range_json((0, 1), (1, 0)), "newText": "fakeEdit" },
        },
        {
            "label": "fakeLabelOnly",
            "textEdit": { "range": range_json((3, 4), (5, 0)), "newText": "fakeEdit" },
        },
        {
            "label": "fakeOneLine",
            "insertText": "ignored",
            "textEdit": { "range": range_json((2, 3), (2, 5)), "newText": "fakeNew" },
        },
        { "label": "fakeSnippet", "insertText": "fake(${1:x})", "insertTextFormat": 2 },
        { "label": "fakePlain", "insertTextFormat": 1 },
    ]);
    let items = completions_from(&bytes(&raw)).items;
    assert_eq!(items.len(), 5);
    assert_eq!(
        (items[0].insert.as_str(), items[0].range),
        ("fakeInsert", None)
    );
    assert_eq!(
        (items[1].insert.as_str(), items[1].range),
        ("fakeLabelOnly", None)
    );
    assert_eq!(
        (items[2].insert.as_str(), items[2].range),
        ("fakeNew", Some(range((2, 3), (2, 5))))
    );
    assert_eq!(items[3].insert, "fake(${1:x})");
    assert!(items[3].snippet);
    assert!(!items[0].snippet && !items[2].snippet && !items[4].snippet);
    assert_eq!(items[4].insert, "fakePlain");
}

fn markdown(contents: Value) -> String {
    hover_from(&bytes(&json!({ "contents": contents })))
        .expect("a hover")
        .markdown
}

#[test]
fn hover_markup_becomes_one_string() {
    assert_eq!(
        markdown(json!({ "kind": "markdown", "value": "**fake** hover" })),
        "**fake** hover"
    );
    assert_eq!(
        markdown(json!("fake *plain string*")),
        "fake *plain string*"
    );

    let plain = markdown(json!({ "kind": "plaintext", "value": "fake <plain> *text*" }));
    assert!(plain.starts_with("```"), "{plain}");
    assert!(plain.trim_end().ends_with("```"), "{plain}");
    assert!(plain.contains("fake <plain> *text*"), "{plain}");

    let code = markdown(json!({ "language": "python", "value": "def fake(): pass" }));
    assert!(code.starts_with("```python"), "{code}");
    assert!(code.contains("def fake(): pass"), "{code}");

    let list =
        markdown(json!(["fake **first**", { "language": "rust", "value": "fn fake_second()" }]));
    let first = list.find("fake **first**").expect("the first part");
    let second = list.find("fn fake_second()").expect("the second part");
    assert!(first < second, "{list}");
    assert!(list.contains("```rust"), "{list}");

    let raw = json!({
        "contents": { "kind": "markdown", "value": "fake" },
        "range": range_json((1, 2), (1, 6)),
    });
    assert_eq!(
        hover_from(&bytes(&raw)),
        Some(Hover {
            markdown: "fake".to_string(),
            range: Some(range((1, 2), (1, 6)))
        })
    );

    let long = markdown(json!({ "kind": "markdown", "value": "é".repeat(40_000) }));
    assert_eq!(long.chars().count(), MAX_HOVER_CHARS);

    let dirty =
        markdown(json!({ "kind": "markdown", "value": "fa\u{1b}[31mke\u{0} one\ttab\nline" }));
    assert_eq!(dirty, "fa[31mke one\ttab\nline");

    assert_eq!(hover_from(b"null"), None);
    assert_eq!(clean_text("a\u{1b}b\u{0}c\u{7}d\te\nf", 100), "abcd\te\nf");
    assert_eq!(clean_text("éé😀x", 3), "éé😀");
}

fn diagnostic(i: usize) -> Value {
    json!({ "range": range_json((0, 0), (0, 1)), "severity": 2, "message": format!("fake {i}") })
}

#[test]
fn diagnostics_are_capped() {
    let many: Vec<Value> = (0..1_200).map(diagnostic).collect();
    let raw = json!({ "uri": "file:///fake/alpha.py", "version": 7, "diagnostics": many });
    let (uri, version, items) = diagnostics_from(&bytes(&raw)).expect("diagnostics");
    assert_eq!(uri, "file:///fake/alpha.py");
    assert_eq!(version, Some(7));
    assert_eq!(items.len(), MAX_DIAGNOSTICS);
    assert_eq!(items[999].message, "fake 999");

    let raw = json!({ "uri": "file:///fake/beta.py", "diagnostics": [
        { "range": range_json((1, 0), (1, 3)), "severity": 1, "message": "m".repeat(5_000),
          "source": "fake-source", "code": 42 },
        { "range": range_json((2, 0), (2, 1)), "severity": 2, "message": "w", "code": "FAKE1" },
        { "range": range_json((3, 0), (3, 1)), "severity": 3, "message": "i" },
        { "range": range_json((4, 0), (4, 1)), "severity": 4, "message": "h" },
    ]});
    let (uri, version, items) = diagnostics_from(&bytes(&raw)).expect("diagnostics");
    assert_eq!((uri.as_str(), version), ("file:///fake/beta.py", None));
    assert_eq!(items[0].message.chars().count(), MAX_MESSAGE_CHARS);
    assert_eq!(
        items[0],
        Diagnostic {
            range: range((1, 0), (1, 3)),
            severity: Severity::Error,
            message: "m".repeat(MAX_MESSAGE_CHARS),
            source: Some("fake-source".to_string()),
            code: Some("42".to_string()),
        }
    );
    let severities: Vec<Severity> = items.iter().map(|d| d.severity).collect();
    assert_eq!(
        severities,
        [
            Severity::Error,
            Severity::Warning,
            Severity::Information,
            Severity::Hint
        ]
    );
    assert_eq!(items[1].code.as_deref(), Some("FAKE1"));
    assert_eq!(items[2].code, None);
}

#[test]
fn locations_from_each_shape() {
    let one = json!({ "uri": "file:///fake/a.ts", "range": range_json((1, 2), (1, 6)) });
    let expected = Location {
        uri: "file:///fake/a.ts".to_string(),
        range: range((1, 2), (1, 6)),
    };
    assert_eq!(locations_from(&bytes(&one)), vec![expected.clone()]);

    let other = json!({ "uri": "file:///fake/b.ts", "range": range_json((3, 0), (3, 1)) });
    let list = locations_from(&bytes(&json!([one, other])));
    assert_eq!(list.len(), 2);
    assert_eq!(list[0], expected);
    assert_eq!(list[1].uri, "file:///fake/b.ts");

    let links = json!([{
        "originSelectionRange": range_json((0, 0), (0, 3)),
        "targetUri": "file:///fake/c.ts",
        "targetRange": range_json((5, 0), (9, 1)),
        "targetSelectionRange": range_json((5, 4), (5, 8)),
    }]);
    assert_eq!(
        locations_from(&bytes(&links)),
        vec![Location {
            uri: "file:///fake/c.ts".to_string(),
            range: range((5, 0), (9, 1))
        }]
    );

    let many: Vec<Value> = (0..150)
        .map(|i| {
            let uri = format!("file:///fake/{i}.ts");
            json!({ "uri": uri, "range": range_json((0, 0), (0, 1)) })
        })
        .collect();
    assert_eq!(
        locations_from(&bytes(&Value::Array(many))).len(),
        MAX_TARGETS
    );
    assert!(locations_from(b"null").is_empty());
    assert!(locations_from(b"[]").is_empty());
}

#[test]
fn unknown_fields_are_ignored() {
    let raw = json!({
        "isIncomplete": false,
        "fakeListExtra": { "deep": [1, 2, { "x": null }] },
        "itemDefaults": { "commitCharacters": ["."] },
        "items": [{
            "label": "fakeOne",
            "kind": 3,
            "detail": "fake detail",
            "sortText": "b",
            "filterText": "fakeOne",
            "data": { "fakeKey": [1, 2, 3] },
            "tags": [1],
            "commitCharacters": ["("],
            "additionalTextEdits": [{ "range": range_json((0, 0), (0, 0)), "newText": "x" }],
            "fakeExtra": "ignored",
        }],
    });
    let list = completions_from(&bytes(&raw));
    assert!(!list.incomplete);
    assert_eq!(
        list.items,
        vec![Completion {
            label: "fakeOne".to_string(),
            kind: Some("function".to_string()),
            detail: Some("fake detail".to_string()),
            documentation: None,
            insert: "fakeOne".to_string(),
            snippet: false,
            range: None,
            sort_text: Some("b".to_string()),
            filter_text: Some("fakeOne".to_string()),
        }]
    );
    let variable = completions_from(&bytes(&json!([{ "label": "fakeVar", "kind": 6 }])));
    assert_eq!(variable.items[0].kind.as_deref(), Some("variable"));

    let hover = json!({
        "contents": { "kind": "markdown", "value": "fake", "fakeExtra": 1 },
        "fakeOther": [],
    });
    assert_eq!(
        hover_from(&bytes(&hover)).map(|h| h.markdown),
        Some("fake".to_string())
    );

    let published = json!({
        "uri": "file:///fake/a.py",
        "fakeExtra": { "a": 1 },
        "diagnostics": [{
            "range": range_json((0, 0), (0, 1)),
            "severity": 3,
            "message": "fake",
            "codeDescription": { "href": "https://fake.invalid/doc" },
            "tags": [1, 2],
            "relatedInformation": [{ "location": { "uri": "file:///fake/b.py",
                "range": range_json((1, 0), (1, 1)) }, "message": "fake related" }],
            "data": { "fake": true },
        }],
    });
    let (_, _, items) = diagnostics_from(&bytes(&published)).expect("diagnostics");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].message, "fake");
    assert_eq!(items[0].severity, Severity::Information);

    let location =
        json!({ "uri": "file:///fake/a.ts", "range": range_json((0, 0), (0, 1)), "fake": 1 });
    assert_eq!(locations_from(&bytes(&location)).len(), 1);
}

#[test]
fn undecodable_input_answers_nothing() {
    for raw in [
        &b"{not json"[..],
        b"",
        b"[1, 2]",
        b"\"fake\"",
        b"{\"contents\": 5}",
    ] {
        assert_eq!(hover_from(raw), None, "{}", String::from_utf8_lossy(raw));
        assert!(
            locations_from(raw).is_empty(),
            "{}",
            String::from_utf8_lossy(raw)
        );
        assert!(
            completions_from(raw).items.is_empty(),
            "{}",
            String::from_utf8_lossy(raw)
        );
    }
    for raw in [
        &b"{not json"[..],
        b"[1, 2]",
        b"{\"uri\": 5, \"diagnostics\": []}",
        b"null",
    ] {
        assert_eq!(
            diagnostics_from(raw),
            None,
            "{}",
            String::from_utf8_lossy(raw)
        );
    }
    let truncated = br#"{"uri":"file:///fake/a.py","diagnostics":[{"range":"#;
    assert_eq!(diagnostics_from(truncated), None);
}
