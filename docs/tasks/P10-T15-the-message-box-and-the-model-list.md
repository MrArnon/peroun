---
id: P10-T15
title: "The message box and the model list"
plan: plan-10-release-1-1
status: done
depends_on: [P10-T02]
test_commit: 21a4cd8530ad6d0fbd6ba8698bf57853eb07aa23
feat_commit: 1407694fa2ae6ffa3b3b71ba2ae44b6c2a1a2e1d
---

# P10-T15: The message box and the model list

Lane I. Spec: Goals 10 to 13, Research R9, Sections 10 to 13, Decisions 28 to 31.

## What the code does today

The sidecar holds its first model list while a model or effort pick is pending (`listDue`) until
each queued pick has been applied, up to 30 s each. Slash matching reads names only. The message
box's row has one narrow step (420 px), so four panes at 900×700 do not fit its pills. The box
sets its height only when its text changes, so a box filled while its tab was hidden stays at the
height of a hidden box. A paste holding a file drops its text.

## Files

- Modify: `sidecar/src/claude/backend.ts`, `app/ui/src/chat/{Composer.tsx,slashMatch.ts,
  composer-extras.css}`, `app/ui/src/agents/AgentOptions.tsx` (the other agents' pills)
- Tests: new `sidecar/tests/models-sooner.test.ts`, `app/ui/tests/p10-composer/**`; existing slash
  tests that pin the old ranking of a description-only match are changed in `test(P10-T15)` with
  the reason
- Changelog: `changelog.d/models-sooner.fixed.md`, `changelog.d/message-box-fits.fixed.md`,
  `changelog.d/paste-text-and-image.fixed.md`, `changelog.d/slash-descriptions.added.md`

## Behaviour

- **The model list** is emitted as soon as `supportedModels` answers: with a pending model or
  effort, the list's `current` and `effort` are the pending values, and `optionsQueued` keeps the
  pills' pending wording until each pick is applied; `listDue` goes. A pick that fails emits its
  notice as today and a list with the applied value. A pick made after the list is unchanged.
- **Slash commands**: after the three name ranks, a fourth: a command whose description holds every
  word of the query (split on white space; case-insensitive); names keep the agent's order within a
  rank; `SLASH_ROWS_MAX` and "and N more" hold. An empty query lists as today.
- **The tight row**: below `COMPOSER_TIGHT_PX` of the chat view (a container rule, as the narrow
  one), the mode pill shows its icon only (its accessible name and tooltip keep the mode), the
  effort pill hides and its levels show as a group "Effort" at the end of the model pill's menu (a
  `menuitemradio` group, keyboard as the menu's other items), and the model pill's value cuts with
  an ellipsis. The send and stop buttons keep their place; the row stays one row down to
  `COMPOSER_ROW_MIN_PX`.
  The menu's group follows the width the box's resize observer reports for the `.chat-view`
  (below `COMPOSER_TIGHT_PX`: tight), so tests drive it through a mocked `ResizeObserver`; the
  CSS rule and that width agree at the same value.
- **The other agents' pills** (`agents/AgentOptions.tsx`) follow the same tight step: their values
  cut with an ellipsis and the row stays one row down to `COMPOSER_ROW_MIN_PX`.
- **The box's height**: measured when its text changes (as today), when its width changes, and when
  it becomes visible, through one resize observer on the box; a box of width 0 is skipped.
- **Paste**: when the clipboard holds files and `text/plain`, the text goes in at the caret (as the
  browser would insert it, undo included, via `insertText`), and the files are attached as today;
  the text is left out when, trimmed and split into lines, it equals the files' names. Without
  files the browser's own paste runs, as today.
- Budgets: the first chunk grows by at most 150 B.

## Interfaces

```ts
export function slashMatches<C extends { name: string; description?: string }>(commands: C[],
  query: string): { shown: C[]; more: number };          // chat/slashMatch.ts
export const COMPOSER_TIGHT_PX = 300;                    // releaseLimits.ts (P10-T02)
export const COMPOSER_ROW_MIN_PX = 180;
```

## Tests

Sidecar, `sidecar/tests/models-sooner.test.ts`, the fake query of Plan 9's tests with a
`setModel` that never answers: `the_list_shows_before_a_pending_pick_applies` (well before 30 s,
injected clock), `the_pending_pick_is_current_in_the_list`,
`a_failed_pick_returns_the_applied_value`.

UI, `app/ui/tests/p10-composer/`: `descriptions_match_after_names`, `every_word_must_appear`,
`rows_stay_capped`, `tight_row_below_300_px` (the container rule exists with the value and hides the
effort pill), `effort_joins_the_model_menu_when_tight`,
`the_mode_pill_keeps_its_name_when_icon_only`,
`a_hidden_box_is_measured_when_shown`, `a_width_change_measures_again`,
`paste_keeps_text_and_image`,
`paste_of_names_only_attaches`. The row at 180, 240 and 300 px and four panes at 900×700 are
P10-T19's headless checks.

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P10-T15)`.
- [ ] Implementer until green; the first chunk within 150 B; `cargo xtask check`; `feat(P10-T15)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.

## From P10-S1

P10-S1's rulings (spec, Amendments from P10-S1) hold over the passages above.

- **Budget (P1).** The first chunk grows by at most 200 B (P10-S1's prototype: 157 B).

## Record

- **First chunk.** By the gate's measure (`xtask::budget`'s encoder, `flate2` best, on
  `vite build app/ui`): 167,776 B at `7c3dd479`, 168,039 B with this task (chunk-name hashes move
  it by about 13 B), so about +263 B against the 200 B allowance; a ruling is asked for this line.
  Cost by part (each removed alone, hash-normalised): the paste text about 73 B, the effort group
  in the model menu about 54 B, the menu's Enter about 10 B, the description rank about 30 B,
  the one resize observer with the tight state and the measure on show and width the rest. The
  effort group cannot be lazy: the frozen tight test reads it synchronously after a resize.
  Trims taken: one observer, on the box only (its width follows the view's below the composer's
  760 px), the effort pill's props shared with its group, the group's levels rendered directly,
  the mode pill's tooltip built from its accessible label, the effort pill hidden by its
  accessible name in CSS instead of a class prop. Initial CSS 10,372 B to 10,443 B.
- **Model list.** The sidecar shows picks sent and not yet answered in the list (`current`,
  `effort`) and sends an `optionsQueued` with them after each list, so the pills keep the pending
  wording; a failed pick's notice is followed by a list with the applied value.
- **Effort group.** Its levels send even when checked (the shown level is the agent's last report,
  not the pick waiting on it).
