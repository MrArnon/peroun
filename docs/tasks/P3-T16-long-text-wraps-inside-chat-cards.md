---
id: P3-T16
title: "Long text wraps inside chat cards"
plan: plan-3b-feedback
status: done
depends_on: [P3-T13]
test_commit: 5cc72ba589b54c22dc21ce58656e9995fb33e123
feat_commit: e3c8903e9dc3795548707d06f3a33fcd5a4c50ec
---

# P3-T16: Long text wraps inside chat cards

Lane A, second task (after P3-T13, which owns the same file). Plan:
`docs/plans/plan-3b-feedback.md`.

## Files

- Modify: `app/ui/src/App.css`
- Tests: `app/ui/tests/layout/card-text-css.test.ts`
- Changelog: `changelog.d/long-text-wraps.fixed.md`

## Behaviour

Nothing in a chat card is wider than the card. A word too long for its line (a path, a URL, a
hash, a long identifier) breaks where it must, at any pane width down to the narrowest pane of
the 720 px window.

- **Question cards.** A `fieldset` keeps the browser's `min-width: min-content` unless told
  otherwise, so one long option used to set the whole card's width and push text past its edge.
  `.question-group` can now shrink to the card. Each option's description sits on its own line
  under its label, indented, instead of running on after it. The "Other" answer field is as wide
  as the card, never wider.
- **All cards** (permission, question, plan, blocked prompt): the card can shrink in its flex or
  grid parent and breaks long words. The card title ("Permission requested: <tool>") wraps too.
- **Card inputs** (the permission card's input, the blocked prompt, a tool's input and output):
  keep their line breaks (`pre-wrap`) and also break long words, so a long path wraps instead of
  needing a sideways scroll. Their height limit and vertical scroll stay.
- **Plan cards and Markdown in replies.** Code blocks (`pre`) and tables stay within the card and
  scroll sideways inside their own box when a line or a row is too wide; code inside them does not
  wrap, so it stays readable. Inline code and links wrap with the text.
- **Tool cards and user messages.** An expanded tool card's details, and the user's own message
  bubble, break long words; the one-line tool summary keeps its ellipsis.
- Diffs keep their own sideways scroll (`.diff` is unchanged).

## Interfaces

CSS only, in `App.css`, using existing tokens. The declarations the tests read:

| Selector | Declarations |
| --- | --- |
| `.question-group` | `min-width: 0` (keeps its margin, border and padding) |
| `.option-description` | `display: block`, `margin-left` set (indented under the option) |
| `.question-group input[type="text"]` | `box-sizing: border-box`, `width: 100%`, `max-width: 100%` |
| `.card` | `min-width: 0`, `overflow-wrap: anywhere` |
| `.card-input` | `white-space: pre-wrap` (kept), `overflow-wrap: anywhere` |
| `.markdown pre` | `overflow-x: auto` (kept), `max-width: 100%` |
| `.markdown table` | `display: block`, `max-width: 100%`, `overflow-x: auto` |
| `.markdown pre code` | `white-space: pre`, `overflow-wrap: normal` |
| `.tool-detail` | `min-width: 0`, `overflow-wrap: anywhere` |
| `.msg-bubble` | `min-width: 0`, `overflow-wrap: anywhere` |

The `.question-group input[type="text"]` rule is new; the others exist and gain the
declarations. Selectors are written exactly as above, each in its own rule.

## Rulings

1. `overflow-wrap: anywhere`, not `word-break: break-all`: ordinary words still break only at
   spaces; only a word that cannot fit is broken.
2. Wrapping is visual only. The text, its accessible name and `aria-describedby` links of the
   question options stay as they are.
3. jsdom does no layout, so the tests check the CSS contract. P3-T18 adds a demo scene with long
   paths and URLs in each card kind and checks it in the browser at 900×700 and 1280×800.

## Tests

UI, `app/ui/tests/layout/card-text-css.test.ts`, reading `app/ui/src/App.css` as text with a
helper that finds a rule by its exact selector, as `app/ui/tests/layout-css.test.ts` does. Where a
selector has more than one rule (for example `.markdown pre` is also part of a shared margin
rule), the test looks at the rule whose selector is exactly the one named.

- `question_fieldset_can_shrink`: `.question-group` has `min-width: 0`.
- `option_description_sits_under_its_option`: `.option-description` has `display: block` and a
  `margin-left`.
- `other_answer_field_fits`: `.question-group input[type="text"]` has `box-sizing: border-box`,
  `width: 100%` and `max-width: 100%`.
- `cards_wrap_long_words`: `.card` has `min-width: 0` and `overflow-wrap: anywhere`, and still has
  its `border` (the existing `diffs_cards_dots_and_alerts_are_styled` check).
- `card_inputs_wrap_paths`: `.card-input` has `white-space: pre-wrap` and
  `overflow-wrap: anywhere`.
- `markdown_blocks_scroll_inside_the_card`: `.markdown pre` has `overflow-x: auto` and
  `max-width: 100%`; `.markdown table` has `display: block`, `max-width: 100%` and
  `overflow-x: auto`; `.markdown pre code` has `white-space: pre` and `overflow-wrap: normal`.
- `tool_details_and_bubbles_wrap`: `.tool-detail` and `.msg-bubble` each have `min-width: 0` and
  `overflow-wrap: anywhere`; `.tool-summary` still has `white-space: nowrap` and
  `text-overflow: ellipsis`; `.diff-line` still has `white-space: pre`.

## Steps

- [x] Write the tests above in a sparse worktree without implementation sources.
- [x] Run `npm run --workspace app/ui test:run -- tests/layout/card-text-css.test.ts`; it fails.
  Commit `test(P3-T16): …`.
- [x] Add the declarations in the table.
- [x] The command passes, and so do `tests/layout` and `tests/layout-css.test.ts`.
- [x] `cargo xtask check` passes.
- [x] Changelog fragment ("Long paths, URLs and words wrap inside question, permission, plan and
  tool cards instead of running past them; wide code blocks and tables scroll inside the card.")
  and `feat(P3-T16): …`.
