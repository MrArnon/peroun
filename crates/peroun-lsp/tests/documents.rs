use peroun_lsp::documents::{Document, MAX_DOCUMENT_BYTES, Resync, offset_of};
use peroun_lsp::types::{Position, Range, TextChange};

fn at(line: u32, character: u32) -> Position {
    Position { line, character }
}

fn edit(start: (u32, u32), end: (u32, u32), text: &str) -> TextChange {
    TextChange {
        range: Some(Range {
            start: at(start.0, start.1),
            end: at(end.0, end.1),
        }),
        text: text.to_string(),
    }
}

fn whole(text: &str) -> TextChange {
    TextChange {
        range: None,
        text: text.to_string(),
    }
}

fn doc(text: &str) -> Document {
    Document {
        text: text.to_string(),
        version: 1,
        language_id: "plaintext".to_string(),
    }
}

#[test]
fn utf16_positions_map_to_bytes() {
    let text = "aé😀b\nc";
    assert_eq!(offset_of(text, at(0, 0)), Some(0));
    assert_eq!(offset_of(text, at(0, 1)), Some(1));
    assert_eq!(offset_of(text, at(0, 2)), Some(3));
    assert_eq!(offset_of(text, at(0, 3)), None);
    assert_eq!(offset_of(text, at(0, 4)), Some(7));
    assert_eq!(&text[7..8], "b");
    assert_eq!(offset_of(text, at(0, 5)), Some(8));
    assert_eq!(offset_of(text, at(0, 40)), Some(8));
    assert_eq!(offset_of(text, at(1, 0)), Some(9));
    assert_eq!(offset_of(text, at(1, 1)), Some(10));
    assert_eq!(offset_of(text, at(1, 9)), Some(10));
    assert_eq!(offset_of(text, at(2, 0)), None);

    assert_eq!(offset_of("ab\r\ncd", at(1, 1)), Some(5));
    assert_eq!(offset_of("ab\n", at(1, 0)), Some(3));
    assert_eq!(offset_of("", at(0, 0)), Some(0));
}

#[test]
fn changes_apply_in_order() {
    let mut document = doc("hello world");
    let changes = [edit((0, 5), (0, 5), ",big"), edit((0, 3), (0, 7), "")];
    assert_eq!(document.apply(&changes), Ok(()));
    assert_eq!(document.text, "helig world");

    let mut document = doc("aé😀b\nc");
    assert_eq!(document.apply(&[edit((0, 2), (1, 0), "X")]), Ok(()));
    assert_eq!(document.text, "aéXc");

    let mut document = doc("one\ntwo\n");
    let changes = [edit((2, 0), (2, 0), "three\n"), edit((0, 0), (1, 0), "")];
    assert_eq!(document.apply(&changes), Ok(()));
    assert_eq!(document.text, "two\nthree\n");

    let changes = [
        edit((0, 0), (0, 3), "four"),
        whole("replaced"),
        edit((0, 8), (0, 8), "!"),
    ];
    assert_eq!(document.apply(&changes), Ok(()));
    assert_eq!(document.text, "replaced!");
    assert_eq!(document.language_id, "plaintext");
}

#[test]
fn bad_changes_ask_for_resync_and_change_nothing() {
    let original = "ab\ncd\n😀z";
    let bad = [
        vec![edit((5, 0), (5, 0), "x")],
        vec![edit((0, 2), (0, 1), "x")],
        vec![edit((1, 1), (0, 0), "x")],
        vec![edit((2, 1), (2, 2), "x")],
        vec![
            edit((0, 0), (0, 1), "first applies"),
            edit((9, 0), (9, 0), "then fails"),
        ],
        vec![whole(&"a".repeat(MAX_DOCUMENT_BYTES + 1))],
    ];
    for changes in bad {
        let mut document = doc(original);
        assert_eq!(document.apply(&changes), Err(Resync));
        assert_eq!(document.text, original);
        assert_eq!(document.version, 1);
    }

    let mut document = doc(&"a".repeat(MAX_DOCUMENT_BYTES - 1));
    assert_eq!(document.apply(&[edit((0, 0), (0, 0), "bb")]), Err(Resync));
    assert_eq!(document.text.len(), MAX_DOCUMENT_BYTES - 1);
    assert_eq!(document.apply(&[edit((0, 0), (0, 0), "b")]), Ok(()));
    assert_eq!(document.text.len(), MAX_DOCUMENT_BYTES);
}
