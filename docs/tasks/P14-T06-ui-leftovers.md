---
id: P14-T06
title: "UI leftovers: the Node answer, the interrupted line and the keep-awake note"
plan: plan-14-release-1-3-1
status: todo
depends_on: [P14-T02]
test_commit: null
feat_commit: null
---

# P14-T06: UI leftovers: the Node answer, the interrupted line and the keep-awake note

Lane D, branch `lane/p14-d` from `lane/p14-int` after P14-T02's merge. Spec L1 to L4 (items 2
to 5): the UI Minors of 1.3.0's final review. First-chunk share: at most 200 B by the gate's
encoder.

## Files

- Modify: `app/ui/src/workspace/EmptyState.tsx` (L1), `workspace/NodePanel.tsx` (L1's event),
  `agents/InterruptedLine.tsx` (L2's body), `workspace/settings13/KeepAwakeRows.tsx` (L3),
  `workspace/RowMarks.tsx` and `workspace/interruptedMarks.tsx` (L4)
- Changelog: `changelog.d/known-limits-ui.fixed.md`

## Behaviour

- **L1**: after "Check again" answers, `NodePanel` dispatches `peroun-node-status` on `window`
  with the answer as `detail`; `NodeStart` listens while mounted, shows the new answer (hides
  itself when it is not urgent) and clears the module's kept question, so the next mount asks
  `nodeStatus(false)` again.
- **L2**: "Resume" and "Resume and continue" dismiss the record only after the handler's promise
  resolves; a rejection keeps the line, shows the error's text under it, and the buttons work
  again, focus staying on the pressed button (spec DR-U Minor 9); a handler that answers `void`
  behaves as today.
- **L3**: while the keep-awake rows are mounted they follow `power://state` and show its `note`
  (a later failure appears, a cleared note goes) in a `role="status"` line (DR-U Minor 9); the
  listener is removed on unmount.
- **L4**: `rowMarkIds` includes the interrupted id only when `InterruptedMark` would render (the
  same record lookup); a row with no record names no missing id.

## Tests

`app/ui/tests/p14-leftovers/` (`../../src/api` mocked as `tests/p13-node/` and
`tests/p13-interrupted/` do):

- `node-answer.test.tsx`: `a_check_again_answer_reaches_the_start_area`;
  `a_later_mount_asks_again`; `a_fixed_node_hides_the_start_line`.
- `interrupted-resume.test.tsx`: `the_record_stays_until_the_resume_starts`;
  `a_refused_resume_keeps_the_line_with_its_error` (focus kept on the button);
  `a_void_handler_dismisses_as_before`.
- `awake-note.test.tsx`: `a_later_note_shows_in_settings` (announced as a status);
  `a_cleared_note_goes`; `the_listener_is_removed_on_unmount`.
- `row-marks.test.tsx`: `no_record_names_no_mark`; `a_record_names_its_mark`.

## Gate

`cd app/ui && npx vitest run && npx tsc --noEmit`; `cargo xtask check --fast` (the first chunk
within its 200 B share).

## Record

- **First chunk** by the gate's encoder (`xtask::budget::measure`, from a scratch program):
  173,181 B at the base `d4211709`, **173,276 B** after (+95 B of the 200 B share). Room under
  173,610 B: 334 B.
- **Lazy chunks**, base then after: `NodePanel` 1,611 / 1,687 B, `InterruptedLine` 959 /
  1,071 B, `SettingsView` 5,970 / 6,011 B; budgets unchanged.
- **Harness fix**: `row-marks.test.tsx` mocks `sessionParent` (the opened transcript asks it);
  without it the pane shows an error with a second "Dismiss" button.
