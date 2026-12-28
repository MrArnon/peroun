---
id: P9-T08
title: "The search field, controls and the transcript buttons"
plan: plan-9-release-1-0
status: done
depends_on: [P9-T07]
test_commit: fe9d162f4bdafb9d557e1f6c9ef3ec1a451261a5
feat_commit: 34cf80ef4311561a0083b336b45a04cd9067a4c4
---

# P9-T08: The search field, controls and the transcript buttons

Lane C, after P9-T07. Spec: Goals 4 and 7, Research R4, Design 4 and 8, Decisions 32 and 33. Fixes
two of the owner's bugs: the Search panel's "Files to include" fills the whole panel with a
value-like placeholder, and the transcript view's buttons are in the browser's own look. Takes in
the leftover disabled look for `aria-disabled`.

## Causes

- `.search input { flex: 1 1 auto }` (`search.css:18`) also matches the include field, a direct
  child of the full-height column `.search`, so it grows to the panel's height; its placeholder
  `src/**/*.ts`, centred in the tall box, reads as a value.
- `TranscriptView.tsx:107` and `:116` render buttons without a class, and no rule styles a bare
  button beyond its colours (`App.css:288`).

## Files

- Modify: `app/ui/src/search/{SearchPanel.tsx,search.css}`, `app/ui/src/ui/controls.css`,
  `app/ui/src/TranscriptView.tsx`
- Create tests: `app/ui/tests/p9-controls/**`
- Changelog: `changelog.d/search-include-field.fixed.md`, `changelog.d/controls-look.fixed.md`

## Behaviour

- The grow rule is `.search-head input`; the include field is one line, the search box's height
  and padding, with the placeholder "e.g. src/**/*.ts" and its visible label above, as today. Its
  value starts empty.
- `ui/controls.css` (imported by `main.tsx`, so part of the first CSS) gives
  `:where(button, input:not([type="checkbox"], [type="radio"], [type="range"]), select, textarea)`
  the app's control border and shape: `font: inherit`, 1 px `--border-strong` border,
  `--radius-control`, padding 2 px `--space-2`; hover border `--accent-bg`;
  `:focus-visible` the app's focus ring; `:disabled` and `[aria-disabled="true"]` in
  `--disabled-bg` and `--disabled-fg` with the default cursor. Zero specificity, so every existing
  rule wins. Its background and text stay the ones `App.css`'s element rule gives every control
  (`--bg`, `--fg`), which outranks a zero-specificity rule anyway.
- The transcript header's two buttons take `toolbar-button`.
- A sweep: every component's bare buttons and fields, as rendered in the demo's scenes, show the
  app's look; any that still show the browser's (found by the check below) get a class or a rule.

## Interfaces

```ts
// app/ui/tests/p9-controls/bareControls.ts (a helper the release round's headless check reuses)
export function bareControls(root: ParentNode, style: (el: Element) => CSSStyleDeclaration):
  Element[];   // visible controls whose border style is outset or inset, or whose border is the
               // browser's default button border (2 px with the system's ButtonFace background)
```

## Tests

- `include_field_is_one_line_and_empty`: the include field is an `input type="text"` with an empty
  value whose stylesheet rule gives it no growth (`flex` none or not matched by the grow rule).
- `include_placeholder_is_an_example`: its placeholder is "e.g. src/**/*.ts" and its label "Files to
  include".
- `controls_have_the_app_rules`: `controls.css` gives `button`, text inputs, `select` and
  `textarea` a border, radius, padding, focus and disabled rule with the tokens above at zero
  specificity (checked over the parsed stylesheet; jsdom has no browser stylesheet, so a computed
  check there could not fail). `bareControls` itself is tested on synthetic computed styles, and the
  release round runs it headless in every scene, which is what proves no control keeps the
  browser's look.
- `aria_disabled_looks_disabled`: a button with `aria-disabled="true"` gets the disabled tokens.
- `transcript_buttons_use_the_app_style`: both header buttons carry `toolbar-button`.

## Steps

- [x] Test author: the tests above; commit `test(P9-T08)`.
- [x] Implementer until green; `cargo xtask check`; `feat(P9-T08)`.
- [x] Reviewer: spec compliance, the test diff empty, the gate, the initial CSS within its budget.
