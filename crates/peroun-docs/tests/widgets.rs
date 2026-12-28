use std::fmt::Debug;
use std::path::PathBuf;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use peroun_docs::limits::{MAX_WIDGET_DEPTH, MAX_WIDGET_STATE, MAX_WIDGET_TEXT, MAX_WIDGETS};
use peroun_docs::{
    Cell, MAX_IMAGE_BYTES, MAX_NOTEBOOK_IMAGES, Notebook, Output, Stream, read_notebook,
};
use serde_json::{Map, Value, json};

const VIEW: &str = "application/vnd.jupyter.widget-view+json";
const STATE: &str = "application/vnd.jupyter.widget-state+json";

macro_rules! node {
    ($output:expr) => {
        match $output {
            Output::Widget {
                widget: Some(node), ..
            } => node,
            other => panic!("expected a widget, got {other:?}"),
        }
    };
}

fn fixture(name: &str) -> Notebook {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/viewers-4b/notebooks")
        .join(name);
    read_notebook(&std::fs::read(path).unwrap()).unwrap()
}

fn cell<'a>(notebook: &'a Notebook, source: &str) -> &'a [Output] {
    notebook
        .cells
        .iter()
        .find_map(|cell| match cell {
            Cell::Code {
                source: s, outputs, ..
            } if s == source => Some(&outputs[..]),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no cell {source:?}"))
}

fn only<'a>(notebook: &'a Notebook, source: &str) -> &'a Output {
    match cell(notebook, source) {
        [output] => output,
        other => panic!("expected one output in {source:?}, got {other:?}"),
    }
}

fn all_outputs(notebook: &Notebook) -> Vec<&Output> {
    notebook
        .cells
        .iter()
        .flat_map(|cell| match cell {
            Cell::Code { outputs, .. } => outputs.iter().collect(),
            _ => Vec::new(),
        })
        .collect()
}

/// Numbers in a field's debug text, whatever number type the field uses.
fn nums<T: Debug>(field: &T) -> Vec<f64> {
    let text = format!("{field:?}");
    let chars: Vec<char> = text.chars().collect();
    let mut found = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let starts = chars[index].is_ascii_digit()
            && (index == 0 || !(chars[index - 1].is_alphanumeric() || chars[index - 1] == '_'));
        if !starts {
            index += 1;
            continue;
        }
        let start = index;
        while index < chars.len() && (chars[index].is_ascii_digit() || chars[index] == '.') {
            index += 1;
        }
        let token: String = chars[start..index].iter().collect();
        found.push(token.trim_end_matches('.').parse().unwrap());
    }
    found
}

fn assert_nums<T: Debug>(field: &T, expected: &[f64]) {
    let found = nums(field);
    assert_eq!(
        found.len(),
        expected.len(),
        "{field:?} against {expected:?}"
    );
    for (got, want) in found.iter().zip(expected) {
        assert!((got - want).abs() < 1e-9, "{field:?} against {expected:?}");
    }
}

fn lower<T: Debug>(field: &T) -> String {
    format!("{field:?}").to_lowercase()
}

fn assert_text<T: Debug>(field: &T, expected: &str) {
    let text = format!("{field:?}");
    assert!(
        text.contains(&format!("{expected:?}")),
        "{text} against {expected:?}"
    );
}

fn assert_absent<T: Debug>(field: &T) {
    let text = lower(field);
    assert!(text.contains("none") || text.contains("null"), "{text}");
}

#[derive(Debug)]
struct Seen {
    depth: usize,
    shown: bool,
    label: Option<String>,
}

fn walk(outputs: &[&Output]) -> Vec<Seen> {
    let mut stack = Vec::new();
    for output in outputs {
        if let Output::Widget {
            widget: Some(node), ..
        } = output
        {
            stack.push((&**node, 1usize));
        }
    }
    let mut seen = Vec::new();
    while let Some((node, depth)) = stack.pop() {
        seen.push(Seen {
            depth,
            shown: node.shown,
            label: node.label.clone(),
        });
        for child in &node.children {
            stack.push((child, depth + 1));
        }
        for output in &node.outputs {
            if let Output::Widget {
                widget: Some(inner),
                ..
            } = output
            {
                stack.push((&**inner, depth + 1));
            }
        }
    }
    seen
}

fn shown_count(notebook: &Notebook) -> usize {
    walk(&all_outputs(notebook))
        .iter()
        .filter(|seen| seen.shown)
        .count()
}

fn model(name: &str, attrs: Value) -> Value {
    let mut state = Map::new();
    state.insert("_model_name".into(), json!(name));
    state.insert("_model_module".into(), json!("@jupyter-widgets/controls"));
    state.insert("_model_module_version".into(), json!("2.0.0"));
    if let Value::Object(attrs) = attrs {
        state.extend(attrs);
    }
    json!({
        "model_name": name,
        "model_module": "@jupyter-widgets/controls",
        "model_module_version": "2.0.0",
        "state": state,
    })
}

fn reference(id: &str) -> String {
    format!("IPY_MODEL_{id}")
}

fn view(id: &str) -> Value {
    json!({
        "output_type": "display_data",
        "metadata": {},
        "data": {
            VIEW: { "version_major": 2, "version_minor": 0, "model_id": id },
            "text/plain": ["FakeWidget()"],
        },
    })
}

fn code(source: &str, outputs: Vec<Value>) -> Value {
    json!({
        "cell_type": "code",
        "execution_count": 1,
        "metadata": {},
        "source": source,
        "outputs": outputs,
    })
}

fn widget_metadata(state: Value) -> Value {
    json!({ STATE: { "version_major": 2, "version_minor": 0, "state": state } })
}

fn notebook_bytes(cells: Vec<Value>, widgets: Value) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "nbformat": 4,
        "nbformat_minor": 5,
        "metadata": { "widgets": widgets },
        "cells": cells,
    }))
    .unwrap()
}

fn read(cells: Vec<Value>, state: Value) -> Notebook {
    read_notebook(&notebook_bytes(cells, widget_metadata(state))).unwrap()
}

fn slider(id: &str) -> (String, Value) {
    let attrs = json!({ "description": "Fake level", "value": 7, "min": 0, "max": 10 });
    (id.to_string(), model("IntSliderModel", attrs))
}

fn label(text: &str) -> Value {
    model("LabelModel", json!({ "description": "", "value": text }))
}

#[test]
fn views_resolve_to_saved_state() {
    let (id, state) = slider("fake-slider-0001");
    let notebook = read(
        vec![code("fake_slider", vec![view(&id)])],
        json!({ id.clone(): state }),
    );
    let output = only(&notebook, "fake_slider");
    if let Output::Widget { reason, .. } = output {
        assert_eq!(*reason, None);
    }
    let node = node!(output);
    assert_eq!(node.model, "IntSlider");
    assert!(node.shown);
    assert_eq!(node.label.as_deref(), Some("Fake level"));
    assert_nums(&node.value, &[7.0]);
    assert_nums(&node.min, &[0.0]);
    assert_nums(&node.max, &[10.0]);
    assert!(node.children.is_empty());

    let notebook = fixture("upsilon-widgets.ipynb");
    let node = node!(only(&notebook, "fake_int_slider"));
    assert_eq!(node.model, "IntSlider");
    assert!(node.shown);
    assert_eq!(node.label.as_deref(), Some("Fake level"));
    assert_nums(&node.value, &[7.0]);
    assert_nums(&node.min, &[0.0]);
    assert_nums(&node.max, &[10.0]);
    assert!(lower(&node.orientation).contains("horizontal"));

    let [first, second] = cell(&notebook, "two_in_one_cell") else {
        panic!("expected two widgets in one cell");
    };
    assert_eq!(node!(first).model, "IntSlider");
    let second = node!(second);
    assert_eq!(second.model, "FloatSlider");
    assert_eq!(second.label.as_deref(), Some("Fake ratio"));
    assert_nums(&second.value, &[0.25]);
    assert!(lower(&second.orientation).contains("vertical"));
}

fn check_choice(
    notebook: &Notebook,
    source: &str,
    model: &str,
    label: &str,
    options: &[&str],
    selected: &[f64],
) {
    let node = node!(only(notebook, source));
    assert_eq!(node.model, model, "{source}");
    assert!(node.shown, "{source}");
    assert_eq!(node.label.as_deref(), Some(label), "{source}");
    assert_eq!(node.options, options, "{source}");
    assert_nums(&node.selected, selected);
}

fn check_number(
    notebook: &Notebook,
    source: &str,
    model: &str,
    label: &str,
    value: &[f64],
    bounds: Option<(f64, f64)>,
) {
    let node = node!(only(notebook, source));
    assert_eq!(node.model, model, "{source}");
    assert!(node.shown, "{source}");
    assert_eq!(node.label.as_deref(), Some(label), "{source}");
    assert_nums(&node.value, value);
    if let Some((min, max)) = bounds {
        assert_nums(&node.min, &[min]);
        assert_nums(&node.max, &[max]);
    }
}

#[test]
fn every_listed_model() {
    let notebook = fixture("upsilon-widgets.ipynb");
    let nb = &notebook;
    check_number(
        nb,
        "fake_int_slider",
        "IntSlider",
        "Fake level",
        &[7.0],
        Some((0.0, 10.0)),
    );
    check_number(
        nb,
        "fake_float_slider",
        "FloatSlider",
        "Fake ratio",
        &[0.25],
        Some((0.0, 1.0)),
    );
    check_number(
        nb,
        "fake_int_range",
        "IntRangeSlider",
        "Fake range",
        &[2.0, 8.0],
        Some((0.0, 10.0)),
    );
    check_number(
        nb,
        "fake_float_range",
        "FloatRangeSlider",
        "Fake band",
        &[0.1, 0.9],
        Some((0.0, 1.0)),
    );
    check_number(
        nb,
        "fake_int_progress",
        "IntProgress",
        "Fake load",
        &[3.0],
        Some((0.0, 4.0)),
    );
    check_number(
        nb,
        "fake_float_progress",
        "FloatProgress",
        "Fake share",
        &[0.5],
        Some((0.0, 1.0)),
    );
    check_number(nb, "fake_int_text", "IntText", "Fake count", &[42.0], None);
    check_number(
        nb,
        "fake_bounded_float",
        "BoundedFloatText",
        "Fake price",
        &[9.5],
        Some((0.0, 10.0)),
    );
    for (source, orientation) in [
        ("fake_float_slider", "vertical"),
        ("fake_int_range", "horizontal"),
        ("fake_selection_slider", "horizontal"),
    ] {
        assert!(
            lower(&node!(only(nb, source)).orientation).contains(orientation),
            "{source}"
        );
    }

    for (source, model, label, value) in [
        ("fake_text", "Text", "Fake name", "alpha"),
        (
            "fake_textarea",
            "Textarea",
            "Fake note",
            "line one\nline two",
        ),
    ] {
        let node = node!(only(nb, source));
        assert_eq!((node.model.as_str(), node.shown), (model, true));
        assert_eq!(node.label.as_deref(), Some(label));
        assert_text(&node.value, value);
    }
    for (source, model, label, value) in [
        ("fake_checkbox", "Checkbox", "Fake flag", "true"),
        ("fake_toggle", "ToggleButton", "Fake switch", "false"),
    ] {
        let node = node!(only(nb, source));
        assert_eq!((node.model.as_str(), node.shown), (model, true));
        assert_eq!(node.label.as_deref(), Some(label));
        assert!(
            lower(&node.value).contains(value),
            "{source}: {:?}",
            node.value
        );
    }

    check_choice(
        nb,
        "fake_dropdown",
        "Dropdown",
        "Fake pick",
        &["alpha", "beta", "gamma"],
        &[1.0],
    );
    check_choice(
        nb,
        "fake_radio",
        "RadioButtons",
        "Fake mode",
        &["on", "off"],
        &[0.0],
    );
    check_choice(
        nb,
        "fake_select",
        "Select",
        "Fake item",
        &["one", "two", "three"],
        &[2.0],
    );
    check_choice(
        nb,
        "fake_select_multiple",
        "SelectMultiple",
        "Fake items",
        &["one", "two", "three"],
        &[0.0, 2.0],
    );
    check_choice(
        nb,
        "fake_toggle_buttons",
        "ToggleButtons",
        "Fake size",
        &["S", "M", "L"],
        &[1.0],
    );
    check_choice(
        nb,
        "fake_selection_slider",
        "SelectionSlider",
        "Fake step",
        &["low", "mid", "high"],
        &[2.0],
    );
    check_choice(
        nb,
        "fake_selection_range",
        "SelectionRangeSlider",
        "Fake span",
        &["a", "b", "c", "d"],
        &[1.0, 3.0],
    );

    let label = node!(only(nb, "fake_label"));
    assert_eq!((label.model.as_str(), label.shown), ("Label", true));
    assert_text(&label.value, "Fake label text");
    let button = node!(only(nb, "fake_button"));
    assert_eq!((button.model.as_str(), button.shown), ("Button", true));
    assert_eq!(button.label.as_deref(), Some("Fake run"));
    let html = node!(only(nb, "fake_html"));
    assert_eq!((html.model.as_str(), html.shown), ("HTML", true));
    assert_eq!(
        html.html.as_deref(),
        Some("<b>Fake bold</b> <img src=\"http://127.0.0.1:47801/widget-html.png\">")
    );
    let math = node!(only(nb, "fake_html_math"));
    assert_eq!((math.model.as_str(), math.shown), ("HTMLMath", true));
    assert_eq!(math.html.as_deref(), Some("Fake formula $x^2$"));

    every_listed_model_image_and_containers(nb);
    every_listed_model_built();
}

fn fixture_json(name: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/viewers-4b/notebooks")
        .join(name);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn models<'a>(nodes: impl IntoIterator<Item = &'a String>) -> Vec<&'a str> {
    nodes.into_iter().map(String::as_str).collect()
}

fn every_listed_model_image_and_containers(nb: &Notebook) {
    let saved = fixture_json("upsilon-widgets.ipynb");
    let buffer = saved["metadata"]["widgets"][STATE]["state"]
        .as_object()
        .unwrap()
        .values()
        .find(|entry| entry["model_name"] == "ImageModel")
        .map(|entry| entry["buffers"][0]["data"].as_str().unwrap().to_string())
        .unwrap();
    let image = node!(only(nb, "fake_image"));
    assert_eq!((image.model.as_str(), image.shown), ("Image", true));
    let picture = image.image.as_ref().expect("the image widget's picture");
    assert_eq!(picture.media_type, "image/png");
    assert_eq!(
        STANDARD.decode(&picture.data_base64).unwrap(),
        STANDARD.decode(&buffer).unwrap()
    );

    let hbox = node!(only(nb, "fake_hbox"));
    assert_eq!((hbox.model.as_str(), hbox.shown), ("HBox", true));
    assert_eq!(
        models(hbox.children.iter().map(|c| &c.model)),
        ["IntSlider", "Checkbox"]
    );
    assert_nums(&hbox.children[0].value, &[7.0]);
    let vbox = node!(only(nb, "fake_vbox"));
    assert_eq!(
        models(vbox.children.iter().map(|c| &c.model)),
        ["Text", "HBox"]
    );
    assert_eq!(
        models(vbox.children[1].children.iter().map(|c| &c.model)),
        ["IntSlider", "Checkbox"]
    );
    let grid = node!(only(nb, "fake_grid"));
    assert_eq!(grid.model, "GridBox");
    assert_eq!(
        models(grid.children.iter().map(|c| &c.model)),
        ["Label", "Button", "IntText"]
    );
    let tab = node!(only(nb, "fake_tab"));
    assert_eq!(tab.model, "Tab");
    assert_eq!(tab.titles, ["First tab", "Second tab"]);
    assert_eq!(
        models(tab.children.iter().map(|c| &c.model)),
        ["Dropdown", "RadioButtons"]
    );
    let accordion = node!(only(nb, "fake_accordion"));
    assert_eq!(accordion.model, "Accordion");
    assert_eq!(accordion.titles, ["Open part", "Closed part"]);
    assert_eq!(
        models(accordion.children.iter().map(|c| &c.model)),
        ["Select", "ToggleButtons"]
    );
    for container in [hbox, vbox, grid, tab, accordion] {
        assert!(container.shown && container.children.iter().all(|c| c.shown));
    }

    let output = node!(only(nb, "fake_output"));
    assert_eq!((output.model.as_str(), output.shown), ("Output", true));
    match &output.outputs[..] {
        [
            Output::Text {
                stream: Some(Stream::Stdout),
                text: first,
                ..
            },
            Output::Text {
                stream: None,
                text: second,
                ..
            },
        ] => {
            assert_eq!(first, "Fake output inside the widget\n");
            assert_eq!(second, "Fake result");
        }
        other => panic!("expected the output widget's two outputs, got {other:?}"),
    }
}

fn every_listed_model_built() {
    let secret = "fake-secret-not-real-0000";
    let state = json!({
        "fake-log": model("FloatLogSliderModel", json!({
            "description": "Fake scale", "value": 100.0, "min": 0.0, "max": 4.0, "base": 10.0,
            "orientation": "horizontal" })),
        "fake-float-text": model("FloatTextModel", json!({ "description": "Fake weight", "value": 3.5 })),
        "fake-bounded-int": model("BoundedIntTextModel", json!({
            "description": "Fake seats", "value": 6, "min": 1, "max": 9 })),
        "fake-password": model("PasswordModel", json!({ "description": "Fake key", "value": secret })),
        "fake-valid": model("ValidModel", json!({ "description": "Fake check", "value": true })),
        "fake-first": label("Fake first page"),
        "fake-second": label("Fake second page"),
        "fake-box": model("BoxModel", json!({ "children": [reference("fake-first")] })),
        "fake-stack": model("StackModel", json!({
            "children": [reference("fake-first"), reference("fake-second")], "selected_index": 1 })),
    });
    let ids = [
        "fake-log",
        "fake-float-text",
        "fake-bounded-int",
        "fake-password",
        "fake-valid",
        "fake-box",
        "fake-stack",
    ];
    let cells = ids.iter().map(|id| code(id, vec![view(id)])).collect();
    let nb = &read(cells, state);

    let log = node!(only(nb, "fake-log"));
    assert_eq!((log.model.as_str(), log.shown), ("FloatLogSlider", true));
    assert_eq!(log.label.as_deref(), Some("Fake scale"));
    assert_nums(&log.value, &[100.0]);
    check_number(
        nb,
        "fake-float-text",
        "FloatText",
        "Fake weight",
        &[3.5],
        None,
    );
    check_number(
        nb,
        "fake-bounded-int",
        "BoundedIntText",
        "Fake seats",
        &[6.0],
        Some((1.0, 9.0)),
    );

    let password = node!(only(nb, "fake-password"));
    assert_eq!(
        (password.model.as_str(), password.shown),
        ("Password", true)
    );
    assert_eq!(password.label.as_deref(), Some("Fake key"));
    assert_absent(&password.value);
    assert!(
        !format!("{password:?}").contains("fake-secret"),
        "{password:?}"
    );
    assert!(!format!("{nb:?}").contains("fake-secret"));

    let valid = node!(only(nb, "fake-valid"));
    assert_eq!((valid.model.as_str(), valid.shown), ("Valid", true));
    assert!(lower(&valid.value).contains("true"));

    let boxed = node!(only(nb, "fake-box"));
    assert_eq!((boxed.model.as_str(), boxed.shown), ("Box", true));
    assert_eq!(models(boxed.children.iter().map(|c| &c.model)), ["Label"]);
    let stack = node!(only(nb, "fake-stack"));
    assert_eq!((stack.model.as_str(), stack.shown), ("Stack", true));
    assert_eq!(
        models(stack.children.iter().map(|c| &c.model)),
        ["Label", "Label"]
    );
    assert_text(&stack.children[1].value, "Fake second page");
}

#[test]
fn containers_nest_within_depth() {
    assert_eq!(MAX_WIDGET_DEPTH, 8);
    let state = json!({
        "fake-outer": model("VBoxModel", json!({ "children": [reference("fake-tab")] })),
        "fake-tab": model("TabModel", json!({
            "children": [reference("fake-row")], "titles": ["Fake only tab"], "selected_index": 0 })),
        "fake-row": model("HBoxModel", json!({ "children": [reference("fake-leaf")] })),
        "fake-leaf": label("Fake leaf"),
    });
    let nb = read(vec![code("fake_nested", vec![view("fake-outer")])], state);
    let outer = node!(only(&nb, "fake_nested"));
    assert_eq!(outer.model, "VBox");
    let tab = &outer.children[0];
    assert_eq!(
        (tab.model.as_str(), tab.titles.clone()),
        ("Tab", vec!["Fake only tab".to_string()])
    );
    let row = &tab.children[0];
    assert_eq!(row.model, "HBox");
    assert_eq!(models(row.children.iter().map(|c| &c.model)), ["Label"]);
    assert_text(&row.children[0].value, "Fake leaf");

    for levels in [MAX_WIDGET_DEPTH, MAX_WIDGET_DEPTH + 1] {
        let mut state = Map::new();
        for level in 1..levels {
            let child = reference(&format!("fake-level-{}", level + 1));
            state.insert(
                format!("fake-level-{level}"),
                model("VBoxModel", json!({ "children": [child] })),
            );
        }
        let leaf = model(
            "LabelModel",
            json!({ "description": "Fake deepest", "value": "deep" }),
        );
        state.insert(format!("fake-level-{levels}"), leaf);
        let nb = read(
            vec![code("fake_deep", vec![view("fake-level-1")])],
            Value::Object(state),
        );
        let seen = walk(&all_outputs(&nb));
        let shown: Vec<&Seen> = seen.iter().filter(|seen| seen.shown).collect();
        let deepest = shown.iter().map(|seen| seen.depth).max().unwrap();
        assert_eq!(deepest, MAX_WIDGET_DEPTH, "{levels} levels: {seen:?}");
        let leaf_shown = shown
            .iter()
            .any(|seen| seen.label.as_deref() == Some("Fake deepest"));
        assert_eq!(
            leaf_shown,
            levels == MAX_WIDGET_DEPTH,
            "{levels} levels: {seen:?}"
        );
    }
}

fn reason_of(output: &Output) -> (bool, Option<&str>) {
    match output {
        Output::Widget { widget, reason } => (widget.is_some(), reason.as_deref()),
        other => panic!("expected a widget output, got {other:?}"),
    }
}

#[test]
fn missing_state_is_said() {
    let notebook = fixture("upsilon-no-state.ipynb");
    assert_eq!(
        reason_of(only(&notebook, "fake_no_state")),
        (false, Some("no saved state"))
    );

    let notebook = fixture("upsilon-widgets.ipynb");
    assert_eq!(
        reason_of(only(&notebook, "fake_missing")),
        (false, Some("no saved state"))
    );

    let (id, state) = slider("fake-slider-0002");
    let mut widgets = widget_metadata(json!({ id.clone(): state }));
    widgets[STATE]["version_major"] = json!(3);
    let cells = vec![code("fake_future", vec![view(&id)])];
    let notebook = read_notebook(&notebook_bytes(cells, widgets)).unwrap();
    let (has_widget, reason) = reason_of(only(&notebook, "fake_future"));
    assert!(!has_widget);
    assert!(
        reason.is_some_and(|reason| reason.ends_with("unknown saved state")),
        "{reason:?}"
    );
}

#[test]
fn unknown_models_are_named() {
    let notebook = fixture("upsilon-widgets.ipynb");
    let node = node!(only(&notebook, "fake_unknown"));
    assert!(!node.shown);
    assert!(
        node.model == "FakeChart" || node.model == "FakeChartModel",
        "{}",
        node.model
    );
    assert!(node.children.is_empty());

    let state = json!({
        "fake-row": model("HBoxModel", json!({ "children": [reference("fake-other"), reference("fake-leaf")] })),
        "fake-other": model("FakeGaugeModel", json!({ "value": 3 })),
        "fake-leaf": label("Fake beside"),
    });
    let nb = read(vec![code("fake_mixed", vec![view("fake-row")])], state);
    let row = node!(only(&nb, "fake_mixed"));
    assert!(row.shown);
    let [other, leaf] = &row.children[..] else {
        panic!("expected two children, got {:?}", row.children);
    };
    assert!(!other.shown);
    assert!(
        other.model == "FakeGauge" || other.model == "FakeGaugeModel",
        "{}",
        other.model
    );
    assert!(leaf.shown);
    assert_eq!(leaf.model, "Label");
}

#[test]
fn loops_are_cut() {
    let notebook = fixture("upsilon-widgets.ipynb");
    let outer = node!(only(&notebook, "fake_loop"));
    assert_eq!((outer.model.as_str(), outer.shown), ("VBox", true));
    let [inner] = &outer.children[..] else {
        panic!("expected one child, got {:?}", outer.children);
    };
    assert_eq!((inner.model.as_str(), inner.shown), ("HBox", true));
    let [first, repeated] = &inner.children[..] else {
        panic!("expected two children, got {:?}", inner.children);
    };
    assert_eq!((first.model.as_str(), first.shown), ("Label", true));
    assert_eq!((repeated.model.as_str(), repeated.shown), ("loop", false));
    assert!(repeated.children.is_empty());

    let state = json!({
        "fake-self": model("VBoxModel", json!({ "children": [reference("fake-self")] })),
        "fake-twice": model("HBoxModel", json!({
            "children": [reference("fake-leaf"), reference("fake-leaf")] })),
        "fake-leaf": label("Fake twice"),
    });
    let cells = vec![
        code("fake_self", vec![view("fake-self")]),
        code("fake_twice", vec![view("fake-twice")]),
    ];
    let nb = read(cells, state);
    let own = node!(only(&nb, "fake_self"));
    assert!(own.shown);
    let [cut] = &own.children[..] else {
        panic!("expected one child, got {:?}", own.children);
    };
    assert_eq!((cut.model.as_str(), cut.shown), ("loop", false));
    let twice = node!(only(&nb, "fake_twice"));
    assert_eq!(twice.children.len(), 2);
    assert!(
        twice
            .children
            .iter()
            .all(|child| child.shown && child.model == "Label")
    );
}

fn padded_state(pad: usize) -> Value {
    let (id, slider) = slider("fake-slider-0003");
    json!({
        id: slider,
        "fake-pad": model("LayoutModel", json!({ "fake_pad": "x".repeat(pad) })),
    })
}

/// Pads the state so that `measure` of it is `target` bytes of JSON.
fn state_of_size(target: usize, measure: impl Fn(&Value) -> usize) -> Value {
    let base = measure(&padded_state(0));
    let state = padded_state(target - base);
    assert_eq!(measure(&state), target);
    state
}

#[test]
fn widget_bounds_hold() {
    assert_eq!(MAX_WIDGETS, 500);
    for count in [MAX_WIDGETS, MAX_WIDGETS + 1] {
        let mut state = Map::new();
        let mut views = Vec::new();
        for index in 0..count {
            let id = format!("fake-label-{index:04}");
            state.insert(id.clone(), label(&format!("Fake label {index}")));
            views.push(view(&id));
        }
        let nb = read(vec![code("fake_many", views)], Value::Object(state));
        assert_eq!(cell(&nb, "fake_many").len(), count);
        assert_eq!(shown_count(&nb), MAX_WIDGETS, "{count} widgets");
    }

    assert_eq!(MAX_WIDGET_STATE, 16 * 1024 * 1024);
    let json_len = |value: &Value| serde_json::to_vec(value).unwrap().len();
    let cells = || vec![code("fake_sized", vec![view("fake-slider-0003")])];

    let state = state_of_size(MAX_WIDGET_STATE, |state| {
        json_len(&widget_metadata(state.clone()))
    });
    let nb = read(cells(), state);
    let node = node!(only(&nb, "fake_sized"));
    assert!(node.shown);
    assert_nums(&node.value, &[7.0]);

    let state = state_of_size(MAX_WIDGET_STATE + 1, json_len);
    let nb = read(cells(), state);
    let (has_widget, reason) = reason_of(only(&nb, "fake_sized"));
    assert!(!has_widget);
    assert!(
        reason.is_some_and(|reason| reason.ends_with("saved state too large")),
        "{reason:?}"
    );
}

fn image_output(bytes: usize) -> Value {
    json!({
        "output_type": "display_data",
        "metadata": {},
        "data": { "image/png": STANDARD.encode(vec![0u8; bytes]) },
    })
}

fn image_widget_state(bytes: usize) -> Value {
    let mut entry = model(
        "ImageModel",
        json!({ "format": "png", "width": "40", "height": "40" }),
    );
    entry["buffers"] = json!([{
        "path": ["value"],
        "data": STANDARD.encode(vec![7u8; bytes]),
        "encoding": "base64",
    }]);
    json!({ "fake-picture": entry })
}

fn widget_picture(output: &Output) -> Option<String> {
    match output {
        Output::Widget {
            widget: Some(node), ..
        } => {
            assert_eq!(node.model, "Image");
            node.image.as_ref().map(|image| {
                assert_eq!(image.media_type, "image/png");
                image.data_base64.clone()
            })
        }
        Output::Omitted { .. } => None,
        other => panic!("expected the image widget, got {other:?}"),
    }
}

#[test]
fn widget_images_count_toward_image_bounds() {
    let each = 19_900_000 / 4;
    let widget_bytes = 3 * 1024 * 1024 / 2;
    assert!(each <= MAX_IMAGE_BYTES && widget_bytes <= MAX_IMAGE_BYTES);
    assert!(4 * each < MAX_NOTEBOOK_IMAGES);
    assert!(4 * each + widget_bytes > MAX_NOTEBOOK_IMAGES);
    let images = || (0..4).map(|_| image_output(each)).collect::<Vec<_>>();
    let is_image =
        |output: &Output| matches!(output, Output::Image(image) if image.media_type == "image/png");

    let nb = read(
        vec![code("fake_picture", vec![view("fake-picture")])],
        image_widget_state(widget_bytes),
    );
    let kept = widget_picture(only(&nb, "fake_picture")).expect("the picture alone is kept");
    assert_eq!(STANDARD.decode(kept).unwrap(), vec![7u8; widget_bytes]);
    assert!(!nb.truncated);

    let cells = vec![
        code("fake_images", images()),
        code("fake_picture", vec![view("fake-picture")]),
    ];
    let nb = read(cells, image_widget_state(widget_bytes));
    assert!(cell(&nb, "fake_images").iter().all(is_image));
    assert_eq!(widget_picture(only(&nb, "fake_picture")), None);
    assert!(nb.truncated);

    let cells = vec![
        code("fake_picture", vec![view("fake-picture")]),
        code("fake_images", images()),
    ];
    let nb = read(cells, image_widget_state(widget_bytes));
    assert!(widget_picture(only(&nb, "fake_picture")).is_some());
    let outputs = cell(&nb, "fake_images");
    assert!(outputs[..3].iter().all(is_image));
    assert_eq!(
        outputs[3],
        Output::Omitted {
            media_types: vec!["image/png".to_string()]
        }
    );
    assert!(nb.truncated);
}

#[test]
fn values_are_cut_to_text() {
    assert_eq!(MAX_WIDGET_TEXT, 1_000);
    let kept = "ä".repeat(1_000);
    let value = format!("{kept}{}", "b".repeat(1_000));
    assert_eq!(value.chars().count(), 2_000);
    let state = json!({ "fake-long": model("TextModel", json!({ "description": "Fake long", "value": value })) });
    let nb = read(vec![code("fake_long", vec![view("fake-long")])], state);
    let node = node!(only(&nb, "fake_long"));
    assert!(node.shown);
    let shown = format!("{:?}", node.value);
    assert!(shown.contains(&kept), "{shown}");
    assert!(!shown.contains("bb"), "{shown}");
}
