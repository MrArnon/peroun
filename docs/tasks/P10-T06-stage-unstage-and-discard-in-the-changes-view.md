---
id: P10-T06
title: "Stage, unstage and discard in the Changes view"
plan: plan-10-release-1-1
status: done
depends_on: [P10-T05]
test_commit: 97286a0ac79877f7b554b6f5f95391ee3ae139af
feat_commit: b2da09c8dbe5fc004ae0f9d44e1d0e28bf23b256
---

# P10-T06: Stage, unstage and discard in the Changes view

Lane B, after P10-T05. Spec: Section 5.1, Decisions 9 and 10; Plan 5b's P5-T25 rebased on 1.0.0
(no "Forget filter approval"), with hunks added. The tests mock `api.ts` and `editor/editorApi.ts`.

## Files

- Modify: `app/ui/src/changes/{ChangesView,FileRows,SideSwitch,HunkView}.tsx`,
  `app/ui/src/changes/{sides.ts,changes.css}`
- Create: `app/ui/src/changes/{StageButtons,StepStatus}.tsx`
- Tests: new `app/ui/tests/p10-stage/**`
- Changelog: `changelog.d/source-control-staging-view.added.md`

## Behaviour

- **Row actions.** Each row shows, on hover and on focus, icon buttons with names and tooltips:
  "Stage" (a not-staged or untracked row; "Mark as resolved" for a conflict), "Unstage" (a staged
  row), "Discard" (a not-staged or untracked row, never a conflict); in "All" a row with both sides
  shows every one that applies. The row's context menu holds the same items, through
  `explorer/ContextMenu.tsx` and `MenuChoice` imported unchanged. Keys on a focused row: S, U and
  Delete (⌫ or Delete on a Mac keyboard); the menu shows each as its hint.
- **List actions.** Above each list: "Stage all", "Unstage all", "Discard all" for the rows the list
  shows, each disabled when no row qualifies.
- **Hunk actions.** In "Not staged" each hunk header row shows "Stage hunk" and "Discard hunk"; in
  "Staged", "Unstage hunk"; "All" shows none and a note "Pick Not staged or Staged to act on parts
  of
  a file". An untracked, binary or too-large file and a conflict show no hunk actions. A hunk action
  sends the shown path, the hunk's index and its `id`, nothing else.
- **Calls.** `gitStage`, `gitUnstage`, `gitDiscard` with the rows' paths relative to the folder,
  and the three hunk calls. While one runs, its button shows a spinner and the view's other
  actions wait; `cancelled` changes nothing and says nothing; `done` refreshes the view and calls
  `repoChanged(cwd)`; `failed` shows its reason above the list (`role="alert"`), with "Show
  output" opening the masked output in a region below it (`StepStatus`, which P10-T07 reuses).
- **Unsaved text.** A discard of a file (or a hunk of a file) with unsaved text in an editor
  (`dirtyPaths()`) is stopped before the call: "beta.ts has unsaved changes; save or discard them
  first".
- A disabled action uses `aria-disabled="true"` with its reason as its description.
- **Counts** beside each choice of the switch follow the refresh.

**Accessibility:** a row becomes an `li` holding its show button and its action buttons as
siblings (a button may not hold buttons); Tab moves through them in order, as through the rows
today; the action buttons' names include the file ("Stage beta.ts", "Stage hunk 2 of beta.ts");
the result line is announced once.

## Interfaces

Copied from P10-T02:

```ts
// in changes/scmApi.ts (P10-T02)
export const gitStage: (cwd: string, paths: string[]) => Promise<GitStep>;
export const gitUnstage: (cwd: string, paths: string[]) => Promise<GitStep>;
export const gitDiscard: (cwd: string, paths: string[]) => Promise<GitStep>;
export const gitStageHunk: (cwd: string, path: string, index: number, hunkId: string) =>
  Promise<GitStep>;                                    // also gitUnstageHunk, gitDiscardHunk
type GitStep = { kind: "done"; summary: string | null; output: string }
  | { kind: "failed"; code: "signIn" | "diverged" | "rejected" | "hook" | "busy" | "timeout"
      | "changed" | "other"; reason: string; hook: string | null; output: string }
  | { kind: "cancelled" };
export function repoChanged(root: string): void;       // workspace/repoSignal.ts
export function dirtyPaths(): string[];                // editor/dirty.ts
```

## Tests

UI, `app/ui/tests/p10-stage/`: `rows_offer_the_actions_their_side_allows`,
`conflicted_rows_offer_mark_as_resolved_only`, `keys_stage_unstage_and_discard`,
`list_actions_send_every_shown_row`, `list_actions_disable_without_rows`,
`hunk_buttons_follow_the_side`, `all_shows_no_hunk_buttons`, `hunk_actions_send_index_and_id`,
`a_running_step_holds_the_other_actions`, `cancelled_steps_change_nothing`,
`done_refreshes_and_signals_the_repository`, `errors_show_as_an_alert_with_the_output`,
`row_buttons_are_siblings_not_nested`, `unsaved_files_are_not_discarded`,
`button_names_include_the_file`.

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P10-T06)`.
- [ ] Implementer until green; `cargo xtask check`; `feat(P10-T06)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
