---
id: P4-T30
title: "Notebook widgets and coloured output in the core"
plan: plan-4b-viewers-follow-up
status: done
depends_on: [P4-T29]
test_commit: 0d85097ff6faf766ca953ca5285fb7a237acbec7
feat_commit: 2598e6864625b037aed54c5483ea029415d8fccb
---

# P4-T30: Notebook widgets and coloured output in the core

Lane D, after P4-T29. Plan: `docs/plans/plan-4b-viewers-follow-up.md`; spec Section 8. ANSI colour
spans for notebook text outputs and tracebacks, and widget views resolved from the notebook's
saved widget state into a bounded tree.

## Files

- Modify: `crates/peroun-docs/src/{ansi,widgets,notebook}.rs`
- Tests: new `crates/peroun-docs/tests/{ansi_spans,widgets}.rs` (notebooks from
  `fixtures/viewers-4b/notebooks/`, P4-S2 E7, and ones the tests build)
- Changelog: `changelog.d/viewers-notebook-widgets.added.md` ("Notebooks show widgets from their
  saved state and keep the colours of tracebacks and output.")

## Behaviour

- **Spans.** `ansi::spans(text)`: `None` when the text holds no SGR sequence (`ESC [ … m`). Else
  the text split at SGR sequences into spans carrying `fg`, `bg` (0–15), `bold`, `italic`,
  `underline`: 30–37 and 90–97 set `fg` 0–7 and 8–15, 40–47 and 100–107 `bg`, 39 and 49 clear them,
  1/22, 3/23, 4/24 the styles, 0 or an empty list resets; `38;5;n` and `48;5;n` map n 0–15 as is,
  16–231 through the 6×6×6 cube and 232–255 the grey ramp to the nearest of the 16 standard colours
  (by squared distance over the standard 16-colour table P4-T21 put in `limits.rs` as `ANSI_RGB`,
  the first of equal distances winning; each theme's colours come from its `--ansi-*` tokens);
  `38;2;r;g;b` the same way. Every other escape sequence (cursor moves, OSC, private modes) is
  removed, as `strip_ansi` removes it; `\r` keeps Plan 4's handling. Spans with equal styles next
  to each other are merged; past `MAX_SPANS` the answer is `None` and the plain text stays.
- `read_notebook` fills `Output::Text.spans` (stream and `text/plain` results) and
  `Output::Error.traceback_spans` (one span list per traceback line) with `spans`; `text` and
  `traceback` stay the stripped text Plan 4 sends.
- **Widgets.** An output whose data holds `application/vnd.jupyter.widget-view+json` with a
  `model_id` becomes `Output::Widget`: `widgets::resolve(view, state, budget)` looks the model up in
  `metadata.widgets["application/vnd.jupyter.widget-state+json"].state` (version 2 of the schema;
  another version is "Widget not shown: unknown saved state") and builds a `WidgetNode` from its
  `model_name` and `state`: `description` as `label`; `value`, `min`, `max`; `_options_labels` as
  `options` and `index` as `selected` (a list for multiple selection); `orientation`; `_titles` or
  `titles` for tabs and accordions; `children` and `child` as model references
  (`"IPY_MODEL_<id>"`) resolved the same way; an `Image` model's `value` from the state's `buffers`
  (base64) as a `NotebookImage` when its `format` is png, jpeg or gif, spending the notebook's
  `ImageBudget`; `HTML` and `HTMLMath` values as `html` (shown in the sandboxed frame by the view);
  an `Output` model's `outputs` read as notebook outputs (recursively, within the same bounds).
  P4-S2 E7's fixtures hold the saved shapes: `index` is a number, or a list for `SelectMultiple`
  and `SelectionRangeSlider`; a range slider's `value` is a pair; `Tab` and `Accordion` keep
  `titles` and `selected_index`; an image's bytes are the `buffers` entry whose `path` is
  `["value"]` (`encoding: "base64"`).
- **Models drawn.** `IntSlider`, `FloatSlider`, `FloatLogSlider`, `IntRangeSlider`,
  `FloatRangeSlider`, `IntProgress`, `FloatProgress`, `IntText`, `FloatText`, `BoundedIntText`,
  `BoundedFloatText`, `Text`, `Textarea`, `Password` (value never sent: `value: null`), `Checkbox`,
  `ToggleButton`, `Valid`, `Dropdown`, `RadioButtons`, `Select`, `SelectMultiple`,
  `ToggleButtons`, `SelectionSlider`, `SelectionRangeSlider`, `Label`, `HTML`, `HTMLMath`,
  `Button`, `Image`, `Box`, `HBox`, `VBox`, `GridBox`, `Tab`, `Accordion`, `Stack`, `Output`
  (the `Model` suffix the state carries removed). Any other model: `shown: false` and its name.
  No state for the view: `widget: None`, `reason: "no saved state"`.
- **Bounds.** At most `MAX_WIDGETS` nodes a notebook and `MAX_WIDGET_DEPTH` levels; the state at
  most `MAX_WIDGET_STATE` bytes of JSON (else every widget says "Widget not shown: saved state too
  large"); a value cut to `MAX_WIDGET_TEXT` characters; a reference seen higher in the same branch
  is cut (`shown: false`, "loop").

## Interfaces

Copied verbatim from P4-T21:

```rust
pub struct AnsiSpan { pub text: String, pub fg: Option<u8>, pub bg: Option<u8>, pub bold: bool,
    pub italic: bool, pub underline: bool }
pub fn spans(text: &str) -> Option<Vec<AnsiSpan>>;
pub fn resolve(view: &serde_json::Value, state: Option<&serde_json::Value>,
    budget: &mut ImageBudget) -> Output;
pub struct ImageBudget { pub left: usize }
```

`Output::Text { stream, text, spans }`, `Output::Error { name, value, traceback,
traceback_spans }`, `Output::Widget { widget: Option<WidgetNode>, reason: Option<String> }`, and
`WidgetNode` mirror the spec's types (P4-T21). Limits and `ANSI_RGB` are in
`crates/peroun-docs/src/limits.rs`.

## Tests

- `sgr_colours_and_styles`: each of 30–37, 90–97, 40–47, 100–107, 1, 3, 4 and their resets.
- `bright_256_and_true_colours_map_to_sixteen`: `38;5;196` is bright red (9), `38;5;244` a grey,
  `38;2;0;0;255` blue (4), against `ANSI_RGB`.
- `resets_and_other_sequences`: `0`, `ESC[m`, cursor moves and OSC titles removed; equal spans
  merged; a traceback's lines keep their colours line by line.
- `spans_are_capped`: `MAX_SPANS` spans kept, one more gives `None` with the plain text.
- `views_resolve_to_saved_state`: a slider view with its state gives value, bounds and label.
- `every_listed_model`: each listed model's fixture gives the node the fixture README records;
  `Password` never carries its value.
- `containers_nest_within_depth`: an `HBox` in a `Tab` in a `VBox`; nine levels keep eight.
- `missing_state_is_said`, `unknown_models_are_named`, `loops_are_cut`.
- `widget_bounds_hold`: `MAX_WIDGETS` and `MAX_WIDGET_STATE` at N and N + 1.
- `widget_images_count_toward_image_bounds`: an image widget after 19.9 MB of output images is
  dropped with the notebook's image line.
- `values_are_cut_to_text`: a 2,000-character text value is cut to 1,000.

## Steps

- [ ] Test author (blind): the tests above, in the `test(P4-T30)` commit.
- [ ] Implementer: green without editing tests; Plan 4's notebook tests still pass; `cargo xtask
  check`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
