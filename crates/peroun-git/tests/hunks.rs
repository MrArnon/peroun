use std::fs;
use std::path::{Path, PathBuf};

use peroun_git::hunks::{Change, ChangeRef, RevertError, changes, revert_text};
use peroun_git::{DiffLine, Hunk};
use serde_json::Value;
use sha2::{Digest, Sha256};

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/viewers-4b/hunks")
}

fn fixture(case: &str) -> Value {
    let path = fixture_dir().join(format!("{case}.json"));
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

fn num(v: &Value) -> u32 {
    u32::try_from(v.as_u64().unwrap_or_else(|| panic!("not a number: {v}"))).unwrap()
}

fn opt_num(v: &Value) -> Option<u32> {
    v.as_u64().map(|n| u32::try_from(n).unwrap())
}

fn op_of(v: &Value) -> char {
    match v.as_str() {
        Some(" ") => ' ',
        Some("-") => '-',
        Some("+") => '+',
        other => panic!("unknown op {other:?}"),
    }
}

fn hunk_of(v: &Value) -> Hunk {
    Hunk {
        id: String::new(),
        old_start: num(&v["oldStart"]),
        old_lines: num(&v["oldLines"]),
        new_start: num(&v["newStart"]),
        new_lines: num(&v["newLines"]),
        header: v["header"].as_str().unwrap().to_string(),
        lines: v["lines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| DiffLine {
                op: op_of(&l["op"]),
                text: l["text"].as_str().unwrap().to_string(),
                old_no: opt_num(&l["oldNo"]),
                new_no: opt_num(&l["newNo"]),
            })
            .collect(),
    }
}

fn hunks_of(case: &str) -> Vec<(Hunk, Value)> {
    fixture(case)["hunks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| (hunk_of(h), h["changes"].clone()))
        .collect()
}

fn reverts_of(case: &str) -> Vec<(String, String)> {
    fixture(case)["reverts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["fingerprint"].as_str().unwrap().to_string(),
                r["after"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

fn numbered(n: u32, line: impl Fn(u32) -> String) -> String {
    (1..=n).map(|i| format!("{}\n", line(i))).collect()
}

// The working file of each fixture case, as the synthetic repositories wrote it.
fn working(case: &str) -> String {
    match case {
        "crlf" => "one\r\nTWO\r\nthree\r\nfour\r\nfive\r\n".to_string(),
        "no-eol" => "a\nB\nc\nd".to_string(),
        "first-last" => numbered(10, |i| match i {
            1 | 10 => format!("LINE {i}"),
            _ => format!("line {i}"),
        }),
        "added" => "new one\nnew two\nnew three\n".to_string(),
        "one-apart" => numbered(7, |i| match i {
            2 | 4 => format!("CHANGED {i}"),
            _ => format!("line {i}"),
        }),
        "three" => numbered(20, |i| match i {
            3 => "third changed".to_string(),
            10 => "tenth changed".to_string(),
            _ => format!("line {i}"),
        })
        .replace("line 17\n", ""),
        "utf16-attr" => "alpha\nBETA\ngamma\n".to_string(),
        other => panic!("no working text for {other}"),
    }
}

const TEXT_CASES: [&str; 6] = [
    "crlf",
    "no-eol",
    "first-last",
    "one-apart",
    "three",
    "utf16-attr",
];

fn built(old_start: u32, new_start: u32, ops: &[(char, &str)]) -> Hunk {
    let (mut old_no, mut new_no) = (old_start, new_start);
    let mut lines = Vec::new();
    for &(op, text) in ops {
        let (o, n) = match op {
            ' ' => (Some(old_no), Some(new_no)),
            '-' => (Some(old_no), None),
            '+' => (None, Some(new_no)),
            other => panic!("bad op {other:?}"),
        };
        old_no += u32::from(o.is_some());
        new_no += u32::from(n.is_some());
        lines.push(DiffLine {
            op,
            text: text.to_string(),
            old_no: o,
            new_no: n,
        });
    }
    let old_lines = u32::try_from(ops.iter().filter(|(op, _)| *op != '+').count()).unwrap();
    let new_lines = u32::try_from(ops.iter().filter(|(op, _)| *op != '-').count()).unwrap();
    Hunk {
        id: String::new(),
        old_start,
        old_lines,
        new_start,
        new_lines,
        header: format!("@@ -{old_start},{old_lines} +{new_start},{new_lines} @@"),
        lines,
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

// The fingerprint rule, written out on its own: the old start, then each removed and added line.
fn fingerprint_of(old_start: u32, lines: &[(char, &str)]) -> String {
    let mut text = old_start.to_string();
    for (op, line) in lines {
        text.push('\n');
        text.push(*op);
        text.push_str(line);
    }
    hex(&Sha256::digest(text.as_bytes()))
}

const ALL_CASES: [&str; 8] = [
    "crlf",
    "no-eol",
    "first-last",
    "added",
    "one-apart",
    "three",
    "utf16-attr",
    "utf16-plain",
];

type Summary = (u32, u32, u32, u32, u32, String);

fn summary(c: &Change) -> Summary {
    (
        c.index,
        c.old_start,
        c.new_start,
        c.removed,
        c.added,
        c.fingerprint.clone(),
    )
}

fn recorded(v: &Value) -> Vec<Summary> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                num(&c["index"]),
                num(&c["oldStart"]),
                num(&c["newStart"]),
                num(&c["removed"]),
                num(&c["added"]),
                c["fingerprint"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

fn reference(c: &Change) -> ChangeRef {
    ChangeRef {
        old_start: c.old_start,
        new_start: c.new_start,
        fingerprint: c.fingerprint.clone(),
    }
}

fn reference_of(old_start: u32, new_start: u32, fingerprint: &str) -> ChangeRef {
    ChangeRef {
        old_start,
        new_start,
        fingerprint: fingerprint.to_string(),
    }
}

fn reverted(result: Result<String, RevertError>, what: &str) -> String {
    match result {
        Ok(text) => text,
        Err(RevertError::Moved) => panic!("{what}: Moved"),
        Err(RevertError::NewFile) => panic!("{what}: NewFile"),
        Err(RevertError::Binary) => panic!("{what}: Binary"),
    }
}

// The removed and added lines of the run at `index`, as the fingerprint takes them.
fn run_lines(hunk: &Hunk, c: &Change) -> Vec<(char, String)> {
    let start = usize::try_from(c.index).unwrap();
    let len = usize::try_from(c.removed + c.added).unwrap();
    hunk.lines[start..start + len]
        .iter()
        .map(|l| (l.op, l.text.clone()))
        .collect()
}

fn fingerprint_of_run(hunk: &Hunk, c: &Change) -> String {
    let lines = run_lines(hunk, c);
    let borrowed: Vec<(char, &str)> = lines.iter().map(|(op, t)| (*op, t.as_str())).collect();
    fingerprint_of(c.old_start, &borrowed)
}

#[test]
fn changes_match_the_fixtures() {
    for case in ALL_CASES {
        let hunks = hunks_of(case);
        for (hunk, want) in &hunks {
            let got = changes(hunk);
            assert_eq!(
                got.iter().map(summary).collect::<Vec<_>>(),
                recorded(want),
                "{case}"
            );
            for c in &got {
                assert_eq!(c.fingerprint, fingerprint_of_run(hunk, c), "{case}");
                assert_eq!(c.fingerprint.len(), 64, "{case}");
                assert!(
                    c.fingerprint
                        .chars()
                        .all(|ch| ch.is_ascii_digit() || ('a'..='f').contains(&ch)),
                    "{case}: {}",
                    c.fingerprint
                );
            }
        }
        if case == "utf16-plain" {
            assert!(hunks.is_empty(), "a binary diff has no hunks");
        }
    }

    let three = hunks_of("three");
    assert_eq!(three.len(), 1, "one whole-file hunk");
    let got = changes(&three[0].0);
    assert_eq!(
        got.iter()
            .map(|c| (c.old_start, c.new_start, c.removed, c.added))
            .collect::<Vec<_>>(),
        [(3, 3, 1, 1), (10, 10, 1, 1), (17, 16, 1, 0)]
    );
}

fn starts(hunk: &Hunk) -> Vec<(u32, u32, u32, u32, u32)> {
    changes(hunk)
        .iter()
        .map(|c| (c.index, c.old_start, c.new_start, c.removed, c.added))
        .collect()
}

#[test]
fn changes_follow_the_ui_rule() {
    let plus_then_minus = built(1, 1, &[(' ', "c1"), ('+', "x"), ('-', "y"), (' ', "c2")]);
    assert_eq!(
        starts(&plus_then_minus),
        [(1, 1, 2, 0, 1), (2, 2, 2, 1, 0)],
        "a `+` run then a `-` run are two changes"
    );

    let minus_alone = built(1, 1, &[(' ', "a"), ('-', "b"), (' ', "c")]);
    assert_eq!(starts(&minus_alone), [(1, 2, 1, 1, 0)]);

    let plus_alone = built(1, 1, &[(' ', "a"), ('+', "b"), (' ', "c")]);
    assert_eq!(starts(&plus_alone), [(1, 1, 2, 0, 1)]);

    let ends = built(
        1,
        1,
        &[('-', "a"), ('+', "A"), (' ', "b"), ('-', "c"), ('+', "C")],
    );
    assert_eq!(starts(&ends), [(0, 1, 1, 1, 1), (3, 3, 3, 1, 1)]);

    let top = built(1, 1, &[('+', "x"), (' ', "a")]);
    assert_eq!(starts(&top), [(0, 0, 1, 0, 1)], "nothing old before it");
    let added = &hunks_of("added")[0].0;
    assert_eq!(starts(added), [(0, 0, 1, 0, 3)]);

    let after_three = built(1, 1, &[(' ', "a"), (' ', "b"), (' ', "c"), ('-', "d")]);
    assert_eq!(starts(&after_three), [(3, 4, 3, 1, 0)]);

    let split = built(
        1,
        1,
        &[('-', "a"), ('-', "b"), ('+', "A"), ('-', "c"), (' ', "d")],
    );
    assert_eq!(
        starts(&split),
        [(0, 1, 1, 2, 1), (3, 3, 1, 1, 0)],
        "a `-` after the `+` lines starts the next change"
    );

    let later = built(5, 5, &[(' ', "e"), ('+', "x"), (' ', "f"), (' ', "g")]);
    assert_eq!(
        starts(&later),
        [(1, 5, 6, 0, 1)],
        "a hunk past the top counts the lines before it"
    );

    for hunk in [
        &plus_then_minus,
        &minus_alone,
        &plus_alone,
        &ends,
        &top,
        &after_three,
        &split,
        &later,
    ] {
        for c in changes(hunk) {
            assert_eq!(
                c.fingerprint,
                fingerprint_of_run(hunk, &c),
                "{}",
                hunk.header
            );
        }
    }
    let context_only = built(1, 1, &[(' ', "a"), (' ', "b")]);
    assert!(changes(&context_only).is_empty());
}

#[test]
fn fingerprints_change_with_the_lines() {
    let one = |ops: &[(char, &str)], old_start: u32| -> String {
        let got = changes(&built(old_start, old_start, ops));
        assert_eq!(got.len(), 1, "{ops:?}");
        got[0].fingerprint.clone()
    };
    let base = one(&[(' ', "a"), ('-', "b"), ('+', "B"), (' ', "c")], 1);
    assert_eq!(base, fingerprint_of(2, &[('-', "b"), ('+', "B")]));

    let edited = one(&[(' ', "a"), ('-', "b"), ('+', "C"), (' ', "c")], 1);
    assert_ne!(edited, base, "one character of an added line");

    let moved = one(
        &[(' ', "z"), (' ', "a"), ('-', "b"), ('+', "B"), (' ', "c")],
        1,
    );
    assert_ne!(moved, base, "the same lines one line lower");
    let shifted = one(&[(' ', "a"), ('-', "b"), ('+', "B"), (' ', "c")], 2);
    assert_ne!(shifted, base, "the same hunk starting a line lower");
    assert_eq!(moved, shifted);

    let context = one(&[(' ', "A"), ('-', "b"), ('+', "B"), (' ', "C")], 1);
    assert_eq!(context, base, "context lines are not part of it");
}

#[test]
fn revert_first_middle_and_last_changes() {
    for case in TEXT_CASES {
        let text = working(case);
        let reverts = reverts_of(case);
        let mut seen = 0;
        for (hunk, want) in hunks_of(case) {
            for (_, old_start, new_start, _, _, fingerprint) in recorded(&want) {
                let after = reverts
                    .iter()
                    .find(|(f, _)| *f == fingerprint)
                    .map(|(_, a)| a.clone())
                    .unwrap_or_else(|| panic!("{case}: no revert for {fingerprint}"));
                let change = reference_of(old_start, new_start, &fingerprint);
                let got = reverted(revert_text(&text, &hunk, &change), case);
                assert_eq!(got, after, "{case} at old line {old_start}");
                seen += 1;
            }
        }
        assert_eq!(seen, reverts.len(), "{case}");
    }

    let text = working("three");
    let (hunk, _) = hunks_of("three").remove(0);
    let all = changes(&hunk);
    assert_eq!(all.len(), 3);
    let first = reverted(revert_text(&text, &hunk, &reference(&all[0])), "first");
    assert!(first.contains("line 3\n") && !first.contains("third changed"));
    assert!(first.contains("tenth changed\n") && !first.contains("line 17\n"));
    let middle = reverted(revert_text(&text, &hunk, &reference(&all[1])), "middle");
    assert!(middle.contains("third changed\n") && middle.contains("line 10\n"));
    assert!(!middle.contains("tenth changed") && !middle.contains("line 17\n"));
    let last = reverted(revert_text(&text, &hunk, &reference(&all[2])), "last");
    assert!(last.contains("third changed\n") && last.contains("tenth changed\n"));
    assert!(last.contains("line 16\nline 17\nline 18\n"));
}

#[test]
fn revert_without_a_final_line_end() {
    let same_text = built(1, 1, &[(' ', "a"), ('-', "b"), ('+', "b")]);
    let got = changes(&same_text);
    assert_eq!(
        got.iter()
            .map(|c| (c.index, c.old_start, c.new_start, c.removed, c.added))
            .collect::<Vec<_>>(),
        [(1, 2, 2, 1, 1)],
        "one removed and one added line with the same text"
    );
    let change = reference(&got[0]);
    for (file, commit) in [
        ("a\nb", "a\nb\n"),
        ("a\nb\n", "a\nb"),
        ("a\r\nb", "a\r\nb\r\n"),
        ("a\r\nb\r\n", "a\r\nb"),
    ] {
        let back = reverted(revert_text(file, &same_text, &change), file);
        assert_eq!(back, commit, "{file:?}");
    }

    let single = built(1, 1, &[('-', "only"), ('+', "only")]);
    let change = reference(&changes(&single)[0]);
    assert_eq!(
        reverted(revert_text("only", &single, &change), "gains"),
        "only\n",
        "a file without a line end takes `\\n`"
    );
    assert_eq!(
        reverted(revert_text("only\n", &single, &change), "loses"),
        "only"
    );

    let (hunk, _) = hunks_of("no-eol").remove(0);
    let got = changes(&hunk);
    assert_eq!(got.len(), 1);
    assert_eq!((got[0].removed, got[0].added), (2, 3));
    let back = reverted(
        revert_text(&working("no-eol"), &hunk, &reference(&got[0])),
        "no-eol",
    );
    assert_eq!(back, "a\nb\nc", "the commit had no final line end");
}

#[test]
fn new_files_are_refused() {
    let (hunk, want) = hunks_of("added").remove(0);
    let (_, old_start, new_start, _, _, fingerprint) = recorded(&want).remove(0);
    let change = reference_of(old_start, new_start, &fingerprint);
    assert!(matches!(
        revert_text(&working("added"), &hunk, &change),
        Err(RevertError::NewFile)
    ));

    let one = built(0, 1, &[('+', "fake new line")]);
    assert_eq!((one.old_start, one.old_lines), (0, 0));
    let change = reference(&changes(&one)[0]);
    assert!(matches!(
        revert_text("fake new line\n", &one, &change),
        Err(RevertError::NewFile)
    ));
}

#[test]
fn moved_changes_are_refused() {
    let (hunk, _) = hunks_of("one-apart").remove(0);
    let all = changes(&hunk);
    assert_eq!(all.len(), 2);
    let edited = working("one-apart").replace("CHANGED 2\n", "CHANGED 2 again\n");
    assert!(matches!(
        revert_text(&edited, &hunk, &reference(&all[0])),
        Err(RevertError::Moved)
    ));
    assert_eq!(
        reverted(revert_text(&edited, &hunk, &reference(&all[1])), "second"),
        edited.replace("CHANGED 4\n", "line 4\n"),
        "the other change still reverts, and the edited line stays"
    );
    assert!(matches!(
        revert_text("line 1\n", &hunk, &reference(&all[1])),
        Err(RevertError::Moved)
    ));
    assert!(matches!(
        revert_text("", &hunk, &reference(&all[0])),
        Err(RevertError::Moved)
    ));

    let unknown = reference_of(2, 2, &"0".repeat(64));
    assert!(matches!(
        revert_text(&working("one-apart"), &hunk, &unknown),
        Err(RevertError::Moved)
    ));
    let (crlf, _) = hunks_of("crlf").remove(0);
    let elsewhere = reference(&changes(&crlf)[0]);
    assert!(matches!(
        revert_text(&working("one-apart"), &hunk, &elsewhere),
        Err(RevertError::Moved)
    ));
}
