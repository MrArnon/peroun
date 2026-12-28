use std::path::PathBuf;

use peroun_docs::ansi::{AnsiSpan, spans};
use peroun_docs::limits::{ANSI_RGB, MAX_SPANS};
use peroun_docs::{Cell, Notebook, Output, Stream, read_notebook, strip_ansi};
use serde_json::json;

const E: &str = "\u{1b}[";

fn styled(
    text: &str,
    fg: Option<u8>,
    bg: Option<u8>,
    bold: bool,
    italic: bool,
    underline: bool,
) -> AnsiSpan {
    AnsiSpan {
        text: text.to_string(),
        fg,
        bg,
        bold,
        italic,
        underline,
    }
}

fn plain(text: &str) -> AnsiSpan {
    styled(text, None, None, false, false, false)
}

fn fg(text: &str, colour: u8) -> AnsiSpan {
    styled(text, Some(colour), None, false, false, false)
}

fn bg(text: &str, colour: u8) -> AnsiSpan {
    styled(text, None, Some(colour), false, false, false)
}

fn joined(spans: &[AnsiSpan]) -> String {
    spans.iter().map(|span| span.text.as_str()).collect()
}

fn nearest(rgb: [u8; 3]) -> u8 {
    let mut best = 0;
    let mut best_distance = u32::MAX;
    for (index, standard) in ANSI_RGB.iter().enumerate() {
        let distance: u32 = (0..3)
            .map(|channel| {
                let delta = i32::from(rgb[channel]) - i32::from(standard[channel]);
                (delta * delta) as u32
            })
            .sum();
        if distance < best_distance {
            best = index as u8;
            best_distance = distance;
        }
    }
    best
}

fn xterm_rgb(code: u8) -> [u8; 3] {
    let level = |step: u8| if step == 0 { 0 } else { 55 + 40 * step };
    if code >= 232 {
        let grey = 8 + 10 * (code - 232);
        [grey, grey, grey]
    } else {
        let cube = code - 16;
        [level(cube / 36), level(cube / 6 % 6), level(cube % 6)]
    }
}

fn expected_index(code: u8) -> u8 {
    if code < 16 {
        code
    } else {
        nearest(xterm_rgb(code))
    }
}

fn fixture(name: &str) -> Notebook {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/viewers-4b/notebooks")
        .join(name);
    read_notebook(&std::fs::read(path).unwrap()).unwrap()
}

fn code_outputs(notebook: &Notebook, index: usize) -> &[Output] {
    match notebook.cells.get(index) {
        Some(Cell::Code { outputs, .. }) => outputs,
        other => panic!("expected a code cell at {index}, got {other:?}"),
    }
}

fn span_with<'a>(spans: &'a [AnsiSpan], text: &str) -> &'a AnsiSpan {
    spans
        .iter()
        .find(|span| span.text == text)
        .unwrap_or_else(|| panic!("no span {text:?} in {spans:?}"))
}

fn span_containing<'a>(spans: &'a [AnsiSpan], text: &str) -> &'a AnsiSpan {
    spans
        .iter()
        .find(|span| span.text.contains(text))
        .unwrap_or_else(|| panic!("no span holding {text:?} in {spans:?}"))
}

#[test]
fn sgr_colours_and_styles() {
    let around = |code: &str, reset: &str| spans(&format!("p{E}{code}mx{E}{reset}my"));
    for code in 30..=37u8 {
        let expected = vec![plain("p"), fg("x", code - 30), plain("y")];
        assert_eq!(
            around(&code.to_string(), "39"),
            Some(expected),
            "SGR {code}"
        );
    }
    for code in 90..=97u8 {
        let expected = vec![plain("p"), fg("x", code - 90 + 8), plain("y")];
        assert_eq!(
            around(&code.to_string(), "39"),
            Some(expected),
            "SGR {code}"
        );
    }
    for code in 40..=47u8 {
        let expected = vec![plain("p"), bg("x", code - 40), plain("y")];
        assert_eq!(
            around(&code.to_string(), "49"),
            Some(expected),
            "SGR {code}"
        );
    }
    for code in 100..=107u8 {
        let expected = vec![plain("p"), bg("x", code - 100 + 8), plain("y")];
        assert_eq!(
            around(&code.to_string(), "49"),
            Some(expected),
            "SGR {code}"
        );
    }
    let bold = styled("x", None, None, true, false, false);
    let italic = styled("x", None, None, false, true, false);
    let underline = styled("x", None, None, false, false, true);
    for (code, reset, span) in [
        ("1", "22", bold),
        ("3", "23", italic),
        ("4", "24", underline),
    ] {
        let expected = vec![plain("p"), span, plain("y")];
        assert_eq!(
            around(code, reset),
            Some(expected),
            "SGR {code} and {reset}"
        );
    }

    assert_eq!(
        spans(&format!("{E}1;3;4;31;42mall{E}22mrest{E}39;49mbare{E}0m")),
        Some(vec![
            styled("all", Some(1), Some(2), true, true, true),
            styled("rest", Some(1), Some(2), false, true, true),
            styled("bare", None, None, false, true, true),
        ])
    );
    assert_eq!(
        spans(&format!("{E}31m{E}44mboth")),
        Some(vec![styled("both", Some(1), Some(4), false, false, false)])
    );
}

#[test]
fn bright_256_and_true_colours_map_to_sixteen() {
    assert_eq!(nearest([255, 0, 0]), 9);
    assert_eq!(expected_index(196), 9);
    assert_eq!(expected_index(244), 8);
    assert_eq!(nearest([0, 0, 255]), 4);

    assert_eq!(
        spans(&format!("{E}38;5;196mfake red{E}0m")),
        Some(vec![fg("fake red", 9)])
    );
    assert_eq!(
        spans(&format!("{E}38;5;244mfake grey{E}0m")),
        Some(vec![fg("fake grey", 8)])
    );
    assert_eq!(
        spans(&format!("{E}38;2;0;0;255mfake blue{E}0m")),
        Some(vec![fg("fake blue", 4)])
    );

    for code in 0..=255u8 {
        let index = expected_index(code);
        assert_eq!(
            spans(&format!("{E}38;5;{code}mx")),
            Some(vec![fg("x", index)]),
            "38;5;{code}"
        );
        assert_eq!(
            spans(&format!("{E}48;5;{code}mx")),
            Some(vec![bg("x", index)]),
            "48;5;{code}"
        );
    }

    for r in (0..=255u8).step_by(51) {
        for g in (0..=255u8).step_by(51) {
            for b in (0..=255u8).step_by(51) {
                let index = nearest([r, g, b]);
                assert_eq!(
                    spans(&format!("{E}38;2;{r};{g};{b}mx")),
                    Some(vec![fg("x", index)]),
                    "38;2;{r};{g};{b}"
                );
                assert_eq!(
                    spans(&format!("{E}48;2;{r};{g};{b}mx")),
                    Some(vec![bg("x", index)]),
                    "48;2;{r};{g};{b}"
                );
            }
        }
    }
    for (rgb, colour) in [([10, 10, 10], 0), ([0, 128, 128], nearest([0, 128, 128]))] {
        let [r, g, b] = rgb;
        assert_eq!(
            spans(&format!("{E}38;2;{r};{g};{b}mx")),
            Some(vec![fg("x", colour)])
        );
    }
}

#[test]
fn resets_and_other_sequences() {
    assert_eq!(spans("fake plain text"), None);
    assert_eq!(spans(&format!("fake{E}2K{E}1A{E}G moves")), None);
    assert_eq!(spans("\u{1b}]0;fake title\u{7}fake osc"), None);

    for reset in ["0", ""] {
        assert_eq!(
            spans(&format!("{E}1;31;42ma{E}{reset}mb")),
            Some(vec![
                styled("a", Some(1), Some(2), true, false, false),
                plain("b")
            ]),
            "reset {reset:?}"
        );
    }
    assert_eq!(
        spans(&format!(
            "{E}31ma{E}2K{E}1A{E}Gb{E}?25lc{E}?25h\u{1b}]0;fake title\u{7}d{E}0me"
        )),
        Some(vec![fg("abcd", 1), plain("e")])
    );
    assert_eq!(
        spans(&format!("{E}31ma{E}31mb{E}1m{E}22mc{E}0m{E}0md")),
        Some(vec![fg("abc", 1), plain("d")])
    );

    let notebook = fixture("phi-ansi.ipynb");
    let [
        Output::Text {
            stream,
            text,
            spans: Some(stream_spans),
        },
    ] = code_outputs(&notebook, 0)
    else {
        panic!(
            "expected coloured stdout, got {:?}",
            code_outputs(&notebook, 0)
        );
    };
    assert_eq!(*stream, Some(Stream::Stdout));
    assert!(!text.contains('\u{1b}'), "{text:?}");
    assert_eq!(&joined(stream_spans), text);
    assert!(!text.contains("fake title"));
    assert_eq!(*span_with(stream_spans, "red"), fg("red", 1));
    assert_eq!(*span_with(stream_spans, "green"), fg("green", 2));
    assert_eq!(
        *span_with(stream_spans, "bold blue"),
        styled("bold blue", Some(4), None, true, false, false)
    );
    assert_eq!(*span_with(stream_spans, " not bold"), fg(" not bold", 4));
    assert_eq!(
        *span_with(stream_spans, "red background"),
        bg("red background", 1)
    );
    assert_eq!(*span_with(stream_spans, "256 red"), fg("256 red", 9));
    assert_eq!(*span_with(stream_spans, "256 grey"), fg("256 grey", 8));
    assert_eq!(
        *span_with(stream_spans, "true near black"),
        fg("true near black", 0)
    );
    assert_eq!(
        *span_with(stream_spans, "true teal background"),
        bg("true teal background", nearest([0, 128, 128]))
    );
    assert_eq!(
        *span_with(stream_spans, "all three"),
        styled("all three", None, None, true, true, true)
    );
    for text in ["cursor moves removed", "hidden cursor", "osc removed"] {
        let span = span_containing(stream_spans, text);
        assert_eq!((span.fg, span.bg, span.bold), (None, None, false), "{text}");
    }
    for (index, span) in stream_spans.iter().enumerate().skip(1) {
        let before = &stream_spans[index - 1];
        let same = (
            before.fg,
            before.bg,
            before.bold,
            before.italic,
            before.underline,
        ) == (span.fg, span.bg, span.bold, span.italic, span.underline);
        assert!(!same, "equal spans not merged: {before:?} {span:?}");
    }

    let [
        Output::Text {
            stream: None,
            text,
            spans: Some(result_spans),
        },
    ] = code_outputs(&notebook, 1)
    else {
        panic!(
            "expected a coloured result, got {:?}",
            code_outputs(&notebook, 1)
        );
    };
    assert_eq!(text, "FakeFrame(rows=3)");
    assert_eq!(
        *result_spans,
        vec![
            styled("FakeFrame", None, None, true, false, false),
            plain("(rows="),
            fg("3", 6),
            plain(")"),
        ]
    );

    let [
        Output::Text {
            stream: Some(Stream::Stderr),
            spans: Some(warning),
            ..
        },
    ] = code_outputs(&notebook, 3)
    else {
        panic!(
            "expected coloured stderr, got {:?}",
            code_outputs(&notebook, 3)
        );
    };
    assert_eq!(*warning, vec![fg("FakeWarning", 3), plain(": invented\n")]);

    traceback_lines_keep_their_colours();
}

fn traceback_lines_keep_their_colours() {
    let notebook = fixture("phi-ansi.ipynb");
    let [
        Output::Error {
            name,
            traceback,
            traceback_spans: Some(lines),
            ..
        },
    ] = code_outputs(&notebook, 2)
    else {
        panic!(
            "expected a coloured error, got {:?}",
            code_outputs(&notebook, 2)
        );
    };
    assert_eq!(name, "ValueError");
    assert_eq!(lines.len(), traceback.len());
    for (line, text) in lines.iter().zip(traceback) {
        assert!(!text.contains('\u{1b}'), "{text:?}");
        assert_eq!(&joined(line), text);
    }
    let dashes = "-".repeat(75);
    assert_eq!(lines[0], vec![fg(&dashes, 1)]);
    assert_eq!(
        lines[1],
        vec![
            fg("ValueError", 1),
            plain("                                Traceback (most recent call last)"),
        ]
    );
    assert_eq!(lines[2], vec![plain("Cell "), fg("In[3], line 1", 2)]);
    assert_eq!(
        lines[3],
        vec![
            fg("----> 1", 2),
            plain(" "),
            styled("raise", Some(expected_index(28)), None, true, false, false),
            plain(" "),
            styled(
                "ValueError",
                Some(expected_index(167)),
                None,
                true,
                false,
                false
            ),
            plain("("),
            fg("\"fake failure\"", expected_index(124)),
            plain(")"),
        ]
    );
    assert_eq!(lines[5], vec![fg("ValueError", 1), plain(": fake failure")]);
    assert_eq!(
        strip_ansi(&format!("{E}0;31mValueError{E}0m")),
        "ValueError"
    );
}

fn alternating(count: usize) -> String {
    (0..count)
        .map(|index| {
            if index % 2 == 0 {
                format!("{E}31mx")
            } else {
                format!("{E}32mx")
            }
        })
        .collect()
}

#[test]
fn spans_are_capped() {
    let kept = spans(&alternating(MAX_SPANS)).expect("spans at the bound");
    assert_eq!(kept.len(), MAX_SPANS);
    assert_eq!(kept[0], fg("x", 1));
    assert_eq!(
        kept[MAX_SPANS - 1],
        fg("x", if MAX_SPANS % 2 == 1 { 1 } else { 2 })
    );
    assert_eq!(spans(&alternating(MAX_SPANS + 1)), None);

    let notebook_with = |text: String| {
        let bytes = serde_json::to_vec(&json!({
            "nbformat": 4,
            "nbformat_minor": 5,
            "metadata": {},
            "cells": [{
                "cell_type": "code",
                "execution_count": 1,
                "metadata": {},
                "source": "fake_colours()",
                "outputs": [{ "output_type": "stream", "name": "stdout", "text": text }],
            }],
        }))
        .unwrap();
        read_notebook(&bytes).unwrap()
    };
    let notebook = notebook_with(alternating(MAX_SPANS));
    let [
        Output::Text {
            spans: Some(kept), ..
        },
    ] = code_outputs(&notebook, 0)
    else {
        panic!("expected spans at the bound");
    };
    assert_eq!(kept.len(), MAX_SPANS);

    let notebook = notebook_with(alternating(MAX_SPANS + 1));
    let [Output::Text { text, spans, .. }] = code_outputs(&notebook, 0) else {
        panic!("expected a text output");
    };
    assert_eq!(*spans, None);
    assert_eq!(*text, "x".repeat(MAX_SPANS + 1));
}
