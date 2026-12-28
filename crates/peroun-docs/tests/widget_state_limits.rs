use peroun_docs::limits::MAX_SPANS;
use peroun_docs::{Cell, Notebook, Output, read_notebook};
use serde_json::{Value, json};

const VIEW: &str = "application/vnd.jupyter.widget-view+json";
const STATE: &str = "application/vnd.jupyter.widget-state+json";

fn read(outputs: Vec<Value>, state: Value) -> Notebook {
    let bytes = serde_json::to_vec(&json!({
        "nbformat": 4,
        "nbformat_minor": 5,
        "metadata": { "widgets": {
            STATE: { "version_major": 2, "version_minor": 0, "state": state },
        } },
        "cells": [{
            "cell_type": "code",
            "execution_count": 1,
            "metadata": {},
            "source": "fake_cell",
            "outputs": outputs,
        }],
    }))
    .unwrap();
    read_notebook(&bytes).unwrap()
}

fn only(notebook: &Notebook) -> &Output {
    match notebook.cells.as_slice() {
        [Cell::Code { outputs, .. }] if outputs.len() == 1 => &outputs[0],
        other => panic!("expected one output, got {other:?}"),
    }
}

fn view(id: &str) -> Value {
    json!({
        "output_type": "display_data",
        "metadata": {},
        "data": { VIEW: { "version_major": 2, "version_minor": 0, "model_id": id } },
    })
}

fn state_with_pad(pad: Value) -> Value {
    json!({
        "fake-slider": {
            "model_name": "IntSliderModel",
            "state": { "description": "Fake level", "value": 7, "min": 0, "max": 10 },
        },
        "fake-pad": { "model_name": "LayoutModel", "state": { "fake_pad": pad } },
    })
}

#[test]
fn a_state_of_many_small_values_is_too_large() {
    let few = read(
        vec![view("fake-slider")],
        state_with_pad(json!(vec![0; 1_000])),
    );
    assert!(matches!(only(&few), Output::Widget { widget: Some(node), .. } if node.shown));

    let many = read(
        vec![view("fake-slider")],
        state_with_pad(json!(vec![0; 300_000])),
    );
    match only(&many) {
        Output::Widget { widget, reason } => {
            assert!(widget.is_none());
            assert_eq!(reason.as_deref(), Some("saved state too large"));
        }
        other => panic!("expected a widget output, got {other:?}"),
    }
}

#[test]
fn a_model_without_a_name_is_called_unknown() {
    let nb = read(
        vec![view("fake-nameless")],
        json!({ "fake-nameless": { "state": { "value": 1 } } }),
    );
    match only(&nb) {
        Output::Widget {
            widget: Some(node), ..
        } => {
            assert!(!node.shown);
            assert_eq!(node.model, "unknown model");
        }
        other => panic!("expected a widget, got {other:?}"),
    }
}

#[test]
fn a_traceback_line_past_the_span_cap_drops_every_colour() {
    let busy: String = (0..=MAX_SPANS)
        .map(|index| format!("\x1b[3{}mx", index % 2 + 1))
        .collect();
    let error = json!({
        "output_type": "error",
        "ename": "FakeError",
        "evalue": "fake",
        "traceback": ["\x1b[31mFakeError\x1b[0m: fake", busy],
    });
    let nb = read(vec![error], json!({}));
    match only(&nb) {
        Output::Error {
            traceback,
            traceback_spans,
            ..
        } => {
            assert_eq!(traceback[0], "FakeError: fake");
            assert_eq!(traceback[1], "x".repeat(MAX_SPANS + 1));
            assert_eq!(*traceback_spans, None);
        }
        other => panic!("expected an error, got {other:?}"),
    }
}
