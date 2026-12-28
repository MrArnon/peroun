---
id: P4-T32
title: "Notebook widgets and coloured tracebacks"
plan: plan-4b-viewers-follow-up
status: done
depends_on: [P4-T21]
test_commit: 21227991401f2eda49a9a0516693be6b9c87a831
feat_commit: c4178249b9f7ac8d6bbed9f3f0e4ac1f9fa08db3
---

# P4-T32: Notebook widgets and coloured tracebacks

Lane F. Plan: `docs/plans/plan-4b-viewers-follow-up.md`; spec Section 8. Coloured spans and still
widgets in `NotebookView`, tested against mocks of `notebook_read` with outputs in the spec's shapes.

## Files

- Modify: `app/ui/src/viewer/notebook/**`: `Output.tsx`, new `AnsiText.tsx`, `Widget.tsx`,
  `notebook.css`
- Tests: new `app/ui/tests/notebook-widgets/**`
- Changelog: none (P4-T30 carries the line)

## Behaviour

- **Spans.** A text output or traceback with `spans` renders each span as a text node in a span
  with classes `ansi-fg-<n>`, `ansi-bg-<n>`, `ansi-bold`, `ansi-italic`, `ansi-underline`, whose
  colours come from P4-T21's `--ansi-*` tokens; without spans, Plan 4's plain text. Stderr's tint
  stays behind the spans.
- **Widgets.** `Output` of kind `widget` renders `Widget` for its node, and above the cell's first
  widget the note "Saved state; not interactive". Sliders as a disabled `input type=range` with the
  value and bounds beside it as text (range sliders as two values); progress as `progress`;
  number and text fields, text areas and passwords (shown as dots, never a value) as disabled
  inputs; check boxes and toggle buttons as disabled `aria-pressed` buttons or check boxes;
  dropdowns, selects and radio buttons as disabled controls with the options as text and the
  selected marked; toggle button groups as a disabled button group; labels as text; buttons as a
  disabled button with its label; `HTML` and `HTMLMath` as Plan 4's sandboxed frame with the html;
  images as Plan 4's notebook image; boxes as flex rows or columns (`HBox`, `VBox`, `Box` by
  orientation), grid boxes as a column, tabs as a static tab list with every panel shown under its
  title, accordions as headed sections, stacks as their selected child, output widgets as their
  outputs. A node with `shown: false` shows "Widget not shown: <model>"; a `widget: null` output
  "Widget not shown: <reason>".
- Every value and label is a text node; disabled controls carry `aria-disabled` and are skipped by
  Tab, except that the whole widget is one focusable group named by its label.

## Interfaces

From P4-T21 (the spec's types, in `api.ts`):

```ts
type AnsiSpan = { text: string; fg: number | null; bg: number | null; bold: boolean;
  italic: boolean; underline: boolean };
// NotebookOutput: "text" gains spans: AnsiSpan[] | null; "error" gains
//   tracebackSpans: AnsiSpan[][] | null; and
//   | { kind: "widget"; widget: WidgetNode | null; reason: string | null }
type WidgetNode = { model: string; label: string | null; value: string | number | boolean | null;
  min: number | null; max: number | null; options: string[]; selected: number[];
  orientation: "horizontal" | "vertical" | null; titles: string[];
  image: NotebookImage | null; html: string | null; outputs: NotebookOutput[];
  children: WidgetNode[]; shown: boolean };
```

## Tests

- `coloured_spans_use_the_ansi_tokens`: classes per span; the computed colour is the token's.
- `tracebacks_are_coloured`: one line per traceback entry with its spans.
- `plain_text_without_spans`: Plan 4's rendering unchanged when `spans` is null.
- `widgets_draw_as_still_controls`: each model family; every control disabled; the password shows
  no value.
- `containers_and_tabs_lay_out`: an `HBox` of two sliders, a `Tab` with titles and panels, an
  accordion.
- `html_widgets_use_the_frame`: the frame's `sandbox=""` and CSP meta as Plan 4's tests check.
- `widget_values_are_text`: a label `<b>x</b>` shows the characters.
- `missing_widgets_say_why`: both lines.
- `saved_state_note_once_a_cell`: two widgets in one cell, one note.

## Steps

- [ ] Test author (blind): the tests above, in the `test(P4-T32)` commit.
- [ ] Implementer: green without editing tests; `cargo xtask check` (the chunk budget).
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
