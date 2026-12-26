use std::time::{Duration, Instant};

use peroun_lsp::documents::{
    Document, MAX_CHANGES, MAX_DOCUMENT_BYTES, Resync, applied, offset_of,
};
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

/// One change at a time, as the protocol defines it.
fn reference(text: &str, changes: &[TextChange]) -> Result<String, Resync> {
    let mut current = text.to_string();
    for change in changes {
        let Some(range) = change.range else {
            current = change.text.clone();
            continue;
        };
        let start = offset_of(&current, range.start).ok_or(Resync)?;
        let end = offset_of(&current, range.end).ok_or(Resync)?;
        if end < start {
            return Err(Resync);
        }
        current = format!("{}{}{}", &current[..start], change.text, &current[end..]);
    }
    Ok(current)
}

struct Lcg(u64);

impl Lcg {
    fn next(&mut self, below: u32) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        ((self.0 >> 33) % u64::from(below)) as u32
    }
}

#[test]
fn one_pass_matches_applying_one_change_at_a_time() {
    let texts = ["ab\ncd\r\nef😀g\rh\n", "", "x", "é😀\n\n\r\nz"];
    let inserts = ["", "Q", "\n", "😀", "r\r\n", "ab"];
    let mut rng = Lcg(7);
    let mut compared = 0;
    for round in 0..10_000 {
        let text = texts[round % texts.len()];
        let count = 1 + rng.next(6) as usize;
        let mut changes = Vec::new();
        let (mut line, mut character) = (4u32, 9u32);
        for _ in 0..count {
            if rng.next(10) == 0 {
                changes.push(TextChange {
                    range: None,
                    text: inserts[rng.next(6) as usize].to_string(),
                });
                continue;
            }
            // Mostly last to first, sometimes not, sometimes past a line's end.
            if rng.next(4) == 0 {
                (line, character) = (rng.next(5), rng.next(10));
            }
            let end = (line, character);
            let start = (line.saturating_sub(rng.next(2)), rng.next(character + 1));
            (line, character) = start;
            changes.push(edit(start, end, inserts[rng.next(6) as usize]));
        }
        let want = reference(text, &changes);
        let got = applied(text, &changes).map(|t| t.unwrap_or_else(|| text.to_string()));
        if let (Ok(want), Ok(got)) = (&want, &got) {
            compared += 1;
            assert_eq!(got, want, "{text:?} {changes:?}");
        } else {
            assert_eq!(got.is_err(), want.is_err(), "{text:?} {changes:?}");
        }
    }
    assert!(compared > 2_000, "{compared}");
}

#[test]
fn a_change_past_the_line_end_after_a_change_at_that_end_applies_in_order() {
    let mut document = Document {
        text: "abc\nd".to_string(),
        version: 1,
        language_id: "plaintext".to_string(),
    };
    let changes = [edit((0, 9), (0, 9), "XYZW"), edit((0, 5), (0, 5), "!")];
    assert_eq!(document.apply(&changes), Ok(()));
    assert_eq!(document.text, reference("abc\nd", &changes).unwrap());
    assert_eq!(document.text, "abcXY!ZW\nd");
}

#[test]
fn a_thousand_changes_on_a_large_text_take_one_pass() {
    let line = "x".repeat(8_000);
    let text = format!("{line}\n").repeat(1_000);
    let changes: Vec<TextChange> = (0..MAX_CHANGES as u32)
        .rev()
        .map(|n| edit((n, 10), (n, 20), "yy"))
        .collect();
    let began = Instant::now();
    let out = applied(&text, &changes).unwrap().unwrap();
    let took = began.elapsed();
    assert_eq!(out.len(), text.len() - 8 * MAX_CHANGES);
    assert!(out.starts_with(&format!("{}yy{}", "x".repeat(10), "x".repeat(7_980))));
    assert!(took < Duration::from_millis(750), "{took:?}");
}

#[test]
fn too_many_changes_or_runs_ask_for_the_whole_text() {
    let text = "a".repeat(100);
    let many: Vec<TextChange> = (0..=MAX_CHANGES as u32)
        .rev()
        .map(|n| edit((0, n % 100), (0, n % 100), ""))
        .collect();
    assert_eq!(applied(&text, &many), Err(Resync));

    let forward: Vec<TextChange> = (0..40).map(|n| edit((0, n), (0, n), "b")).collect();
    assert_eq!(applied(&text, &forward), Err(Resync));
    let few: Vec<TextChange> = (0..20).map(|n| edit((0, n), (0, n), "b")).collect();
    assert_eq!(
        applied(&text, &few).map(|t| t.map(|t| t.len())),
        Ok(Some(120))
    );

    let big = "b".repeat(MAX_DOCUMENT_BYTES / 2);
    let two = [edit((0, 5), (0, 5), &big), edit((0, 1), (0, 1), &big)];
    assert_eq!(applied(&text, &two), Err(Resync));
}
