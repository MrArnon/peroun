use peroun_lib::editor::lsp_types::{
    CompletionItem, CompletionList, DIAGNOSTICS_EVENT, Diagnostic, Position, QUIT_EVENT, Range,
    STATUS_EVENT, ServerState, ServerStatus, Severity, Target, TextChange,
};
use peroun_lib::editor::{
    DiffSide, EditBase, EditorText, EntryKind, FolderEntry, FolderList, LineEnds, SaveOutcome,
    SearchFile, SearchHit, SearchQuery, SearchResults, StatusEntry, StatusList, StatusMark,
    WriteEnds,
};
use peroun_lib::viewer::TextEncoding;
use serde_json::{Value, from_value, json, to_value};

fn base() -> EditBase {
    EditBase {
        hash: "ab".repeat(32),
        bytes: 12,
        modified_ms: 1_700_000_000_000,
    }
}

fn base_json() -> Value {
    json!({ "hash": "ab".repeat(32), "bytes": 12, "modifiedMs": 1_700_000_000_000_u64 })
}

fn range() -> Range {
    Range {
        start: Position {
            line: 1,
            character: 2,
        },
        end: Position {
            line: 1,
            character: 6,
        },
    }
}

fn range_json() -> Value {
    json!({ "start": { "line": 1, "character": 2 }, "end": { "line": 1, "character": 6 } })
}

#[test]
fn editor_types_serialise_in_camel_case() {
    let text = EditorText {
        text: "fake = 1\n".into(),
        encoding: TextEncoding::Utf8,
        line_ends: LineEnds::Lf,
        base: base(),
        writable: false,
        read_only: Some("This file is read-only".into()),
    };
    assert_eq!(
        to_value(&text).unwrap(),
        json!({
            "text": "fake = 1\n", "encoding": "utf-8", "lineEnds": "lf", "base": base_json(),
            "writable": false, "readOnly": "This file is read-only"
        })
    );

    assert_eq!(
        to_value(SaveOutcome::Saved { base: base() }).unwrap(),
        json!({ "kind": "saved", "base": base_json() })
    );
    assert_eq!(
        to_value(SaveOutcome::Conflict { disk: None }).unwrap(),
        json!({ "kind": "conflict", "disk": null })
    );
    assert_eq!(
        to_value(SaveOutcome::Conflict { disk: Some(base()) }).unwrap(),
        json!({ "kind": "conflict", "disk": base_json() })
    );

    let list = FolderList {
        root: "/fake/repo".into(),
        entries: vec![FolderEntry {
            name: "src".into(),
            kind: EntryKind::Folder,
            inside: true,
            repo: false,
        }],
        total: 1,
        unreadable: 0,
    };
    assert_eq!(
        to_value(&list).unwrap(),
        json!({
            "root": "/fake/repo",
            "entries": [{ "name": "src", "kind": "folder", "inside": true, "repo": false }],
            "total": 1, "unreadable": 0
        })
    );

    let results = SearchResults {
        files: vec![SearchFile {
            path: "src/alpha.ts".into(),
            hits: vec![SearchHit {
                line: 3,
                column: 4,
                length: 11,
                text: "let fake-needle = 1".into(),
                cut: 0,
            }],
        }],
        matches: 1,
        capped: false,
        timed_out: true,
        error: None,
    };
    assert_eq!(
        to_value(&results).unwrap(),
        json!({
            "files": [{
                "path": "src/alpha.ts",
                "hits": [{ "line": 3, "column": 4, "length": 11, "text": "let fake-needle = 1",
                    "cut": 0 }]
            }],
            "matches": 1, "capped": false, "timedOut": true, "error": null
        })
    );

    let status = StatusList {
        repo: true,
        branch: Some("fake-branch".into()),
        entries: vec![StatusEntry {
            path: "src/beta.ts".into(),
            old_path: Some("src/alpha.ts".into()),
            staged: Some(StatusMark::Renamed),
            unstaged: None,
            untracked: false,
            ignored: false,
            conflicted: true,
        }],
        truncated: false,
    };
    assert_eq!(
        to_value(&status).unwrap(),
        json!({
            "repo": true, "branch": "fake-branch",
            "entries": [{
                "path": "src/beta.ts", "oldPath": "src/alpha.ts", "staged": "renamed",
                "unstaged": null, "untracked": false, "ignored": false, "conflicted": true
            }],
            "truncated": false
        })
    );

    let server = ServerStatus {
        group: "python".into(),
        folder: "/fake/repo".into(),
        root: "/fake/repo/pkg".into(),
        state: ServerState::Indexing,
        message: Some("Indexing".into()),
        progress: Some(40),
        program: Some("/fake/bin/fake-server".into()),
    };
    let mut got = to_value(&server).unwrap();
    let progress = got.as_object_mut().unwrap().remove("progress");
    assert_eq!(progress.and_then(|p| p.as_f64()), Some(40.0));
    assert_eq!(
        got,
        json!({
            "group": "python", "folder": "/fake/repo", "root": "/fake/repo/pkg",
            "state": "indexing", "message": "Indexing", "program": "/fake/bin/fake-server"
        })
    );

    let diagnostic = Diagnostic {
        range: range(),
        severity: Severity::Warning,
        message: "fake warning".into(),
        source: Some("fake-lint".into()),
        code: None,
    };
    assert_eq!(
        to_value(&diagnostic).unwrap(),
        json!({
            "range": range_json(), "severity": "warning", "message": "fake warning",
            "source": "fake-lint", "code": null
        })
    );

    let target = Target {
        path: "/fake/repo/src/gamma.py".into(),
        range: range(),
        known: false,
    };
    assert_eq!(
        to_value(&target).unwrap(),
        json!({ "path": "/fake/repo/src/gamma.py", "range": range_json(), "known": false })
    );

    let completions = CompletionList {
        items: vec![CompletionItem {
            label: "fake_call".into(),
            kind: Some("function".into()),
            detail: Some("fake_call() -> None".into()),
            documentation: None,
            insert: "fake_call($1)".into(),
            snippet: true,
            range: Some(range()),
            sort_text: Some("0001".into()),
            filter_text: None,
            index: 3,
        }],
        incomplete: true,
    };
    assert_eq!(
        to_value(&completions).unwrap(),
        json!({
            "items": [{
                "label": "fake_call", "kind": "function", "detail": "fake_call() -> None",
                "documentation": null, "insert": "fake_call($1)", "snippet": true,
                "range": range_json(), "sortText": "0001", "filterText": null, "index": 3
            }],
            "incomplete": true
        })
    );

    assert_eq!(DIAGNOSTICS_EVENT, "lsp://diagnostics");
    assert_eq!(STATUS_EVENT, "lsp://status");
    assert_eq!(QUIT_EVENT, "editor://quit-requested");
}

fn name<T: serde::Serialize>(value: T) -> Value {
    to_value(value).unwrap()
}

#[test]
fn enum_names() {
    for (value, want) in [
        (LineEnds::Lf, "lf"),
        (LineEnds::Crlf, "crlf"),
        (LineEnds::Mixed, "mixed"),
        (LineEnds::None, "none"),
    ] {
        assert_eq!(name(value), json!(want));
    }
    for (value, want) in [
        (EntryKind::File, "file"),
        (EntryKind::Folder, "folder"),
        (EntryKind::Link, "link"),
    ] {
        assert_eq!(name(value), json!(want));
    }
    for (value, want) in [
        (StatusMark::Added, "added"),
        (StatusMark::Modified, "modified"),
        (StatusMark::Deleted, "deleted"),
        (StatusMark::Renamed, "renamed"),
        (StatusMark::TypeChanged, "typeChanged"),
    ] {
        assert_eq!(name(value), json!(want));
    }
    for (value, want) in [
        (ServerState::None, "none"),
        (ServerState::Consent, "consent"),
        (ServerState::NotFound, "notFound"),
        (ServerState::Starting, "starting"),
        (ServerState::Indexing, "indexing"),
        (ServerState::Ready, "ready"),
        (ServerState::Stopped, "stopped"),
    ] {
        assert_eq!(name(value), json!(want));
    }
    for (value, want) in [
        (Severity::Error, "error"),
        (Severity::Warning, "warning"),
        (Severity::Information, "information"),
        (Severity::Hint, "hint"),
    ] {
        assert_eq!(name(value), json!(want));
    }

    assert!(matches!(
        from_value::<WriteEnds>(json!("lf")).unwrap(),
        WriteEnds::Lf
    ));
    assert!(matches!(
        from_value::<WriteEnds>(json!("crlf")).unwrap(),
        WriteEnds::Crlf
    ));
    assert!(from_value::<WriteEnds>(json!("mixed")).is_err());
    assert!(matches!(
        from_value::<DiffSide>(json!("staged")).unwrap(),
        DiffSide::Staged
    ));
    assert!(matches!(
        from_value::<DiffSide>(json!("unstaged")).unwrap(),
        DiffSide::Unstaged
    ));

    let query: SearchQuery = from_value(json!({
        "text": "fake-needle", "matchCase": true, "wholeWord": false, "regex": true,
        "include": "src/**"
    }))
    .unwrap();
    assert_eq!(query.text, "fake-needle");
    assert!(query.match_case && !query.whole_word && query.regex);
    assert_eq!(query.include.as_deref(), Some("src/**"));
    let query: SearchQuery = from_value(json!({
        "text": "x", "matchCase": false, "wholeWord": true, "regex": false, "include": null
    }))
    .unwrap();
    assert!(query.whole_word && query.include.is_none());

    let position: Position = from_value(json!({ "line": 7, "character": 3 })).unwrap();
    assert_eq!((position.line, position.character), (7, 3));
    let parsed: Range = from_value(range_json()).unwrap();
    assert_eq!(
        (
            parsed.start.line,
            parsed.start.character,
            parsed.end.line,
            parsed.end.character
        ),
        (1, 2, 1, 6)
    );

    let whole: TextChange =
        from_value(json!({ "range": null, "text": "fake whole text" })).unwrap();
    assert!(whole.range.is_none());
    assert_eq!(whole.text, "fake whole text");
    let part: TextChange = from_value(json!({ "range": range_json(), "text": "x" })).unwrap();
    let r = part.range.expect("a range");
    assert_eq!((r.start.character, r.end.character), (2, 6));
}
