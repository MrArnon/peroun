---
id: P9-T07
title: "The editor's find bar"
plan: plan-9-release-1-0
status: done
depends_on: [P9-T02]
test_commit: 6089a86008688e10c8bad08a4f12a4f997beb8fd
feat_commit: 9dfba150d741ab0f248ec2543e9ff336e5f86be4
---

# P9-T07: The editor's find bar

Lane C, first. Spec: Goal 6, Research R5, Design 7, Decision 4 for the cause (fixed in P9-T13). The
owner's screenshot shows the editor's find and replace as plain browser inputs and buttons
("next", "previous", "all", "match case", "regexp", "by word", "replace", "replace all", "×").

## Cause

The editor library's own panel is styled by style elements it adds at run time, which the app's page
policy refuses (R5; P9-T13 fixes the policy). Even styled, the library's panel is a row of text
buttons unlike the rest of the app. This task replaces it with Peroun's own panel; P9-T13 makes
every run-time style apply.

## Files

- Modify: `app/ui/src/editor/{setup.ts,library.ts,EditorView.tsx,editor.css}` (the library
  re-exports the search calls the panel uses)
- Create: `app/ui/src/editor/findPanel.ts`
- Create tests: `app/ui/tests/p9-find/**`; delete `app/ui/tests/interfaces-9/lane-c.test.ts`
- Changelog: `changelog.d/editor-find-bar.changed.md`

## Behaviour

- The editor's search extension is set up with `createPanel` building Peroun's panel at the top of
  the editor:
  - Row 1: the find field (`aria-label="Find"`, placeholder "Find", the library's `main-field`
    attribute, so the library focuses it, and its value from `getSearchQuery` when the panel opens),
    toggle buttons Aa ("Match case"), ab ("Whole word"), .* ("Regular expression") with
    `aria-pressed`, the match count ("3 of 12", "No matches", nothing while the field is empty) in a
    `status` region, icon buttons "Previous match" (`chevron-down` turned up in CSS) and "Next
    match" (`chevron-down`), "Select all matches", and "Close" (×).
  - Row 2, only while the editor is in edit mode: the replace field (`aria-label="Replace"`),
    "Replace" and "Replace all" as compact text buttons.
- The fields drive the library's query (`setSearchQuery` with `SearchQuery`); the buttons call the
  library's `findPrevious`, `findNext`, `selectMatches`, `replaceNext`, `replaceAll` and
  `closeSearchPanel`. The keys stay the library's: Enter next, Shift+Enter previous, Escape closes
  and returns focus to the text, Mod+F opens the panel and focuses the find field with the selection
  as its value.
- Look: one or two compact rows on `--surface-bg` with a bottom border, fields and buttons in the
  app's control look (tokens, `--radius-control`, focus ring), icons from `ui/icons` (no new glyph),
  light and dark. No text button keeps the browser's look.
- The match count follows each change of the query or the text, at most every animation frame.

## Interfaces

```ts
// app/ui/src/editor/findPanel.ts
export function findPanel(lib: Lib, opts: { editable: () => boolean }):
  (view: EditorView) => Panel;   // the library's Panel: { dom, top, mount?, update?, destroy? }
export function matchCount(state: EditorState, query: SearchQuery, cap?: number):
  { current: number | null; total: number; capped: boolean };
```

`matchCount` stops counting at `cap` (default 1,000) and then reads "1,000+".

## Tests

- `find_bar_is_peroun_s_own`: opening search shows the panel with the named controls above, and no
  element of the library's own panel (`.cm-search` children named "next", "previous").
- `mod_f_focuses_the_find_field_with_the_selection`: with a word selected, Mod+F opens the panel
  and the find field has focus and that word.
- `find_bar_keys_match_the_library`: Enter moves to the next match, Shift+Enter to the previous,
  Escape closes and focuses the text.
- `toggles_set_the_query`: each toggle sets its flag on the library's query and its `aria-pressed`.
- `match_count_reads_n_of_m`: three matches with the second selected read "2 of 3"; none reads
  "No matches"; past the cap "1,000+".
- `replace_row_only_in_edit_mode`: a read-only editor shows no replace row; edit mode shows it and
  "Replace all" replaces every match.
- `find_bar_controls_are_named`: every control has an accessible name and the toggles a pressed
  state.
- `find_bar_uses_tokens_in_both_themes`: the panel's rules use the app's tokens only (no literal
  colours), checked over the stylesheet.

## Steps

- [x] Test author: the tests above; commit `test(P9-T07)`.
- [x] Implementer until green; `cargo xtask check`; `feat(P9-T07)`.
- [x] Reviewer: spec compliance, the test diff empty, the gate, the `EditorView` budget.
