---
id: P5-T13
title: "Staged and unstaged in the Changes view"
plan: plan-5-editor
status: done
depends_on: [P5-T02]
test_commit: ab18bce0465d869415cbc246973fd6ffc6580716
feat_commit: c897f82dbafe7c3a4a5cc299f15bf90b8de0b160
---

# P5-T13: Staged and unstaged in the Changes view

Lane H. The Changes view gains a switch between all changes (as in 0.7.0), the staged ones and
the ones not staged, each list with its counts and each row's diff of its own side.

## Files

- Modify: `app/ui/src/changes/{ChangesView,FileRows}.tsx`, `app/ui/src/changes/changes.css`
- Create: `app/ui/src/changes/{SideSwitch.tsx,sides.ts}`
- Not modified: `changes/{wordPairs.ts,HunkView.tsx,visible.tsx}` (Plan 4's shared parts) and
  `changes/types.ts`
- Tests: `app/ui/tests/changes-staged/**`, with `../../src/api` mocked (`gitChanges`,
  `gitFileDiff`) and `../../src/editor/editorApi` mocked (`gitStatus`, `gitFileDiffSide`)
- Changelog: `changelog.d/staged-changes.added.md` ("The Changes view shows staged and not staged
  changes apart.")

## Behaviour

- **The switch** (`SideSwitch.tsx`): a radio group above the list, "All", "Staged <n>" and "Not
  staged <n>", the counts from `gitStatus(cwd)` (staged: entries with a `staged` mark; not
  staged: entries with an `unstaged` mark or `untracked`; conflicted entries count in both).
  "All" is the 0.7.0 view, unchanged, with `gitChanges` and `gitFileDiff`. The choice is kept per
  window (module state), not per session.
- **Lists** (`sides.ts`): `rowsFor(status, side)` gives the rows of a side in path order: path, old
  path for a rename, the mark's letter and name; ignored entries never show. A file with both
  marks is in both lists. A conflicted file shows "In conflict" instead of a letter, in both lists;
  its diff is `gitFileDiff` (against the last commit).
- **Diffs.** Opening a row asks `gitFileDiffSide(cwd, path, side)` and shows it in Plan 4's
  `HunkView` style; `binary`, `tooLarge` and the core's errors show as the 0.7.0 view shows them.
- **Refresh.** As 0.7.0 (turn end, "Refresh"), and when a file inside `cwd` turns from dirty to
  clean in the registry (a save); the status and the open diffs are read again.
- **Not a repository.** `repo: false` hides the switch, as the 0.7.0 view says the folder has no
  repository.
- "Open" on a row opens the viewer in diff mode as in 0.7.0.

**Accessibility:** the switch is a radio group labelled "Show"; each count is part of its label.

**Budget:** within `ChangesView`'s 16 KiB.

## Interfaces

```ts
// changes/sides.ts
export type Side = "all" | "staged" | "unstaged";
export type SideRow = { path: string; oldPath: string | null; mark: StatusMark | "untracked"
  | "conflicted" };
export function rowsFor(status: StatusList, side: "staged" | "unstaged"): SideRow[];
export function countsOf(status: StatusList): { staged: number; unstaged: number };
```

## Tests

UI, `app/ui/tests/changes-staged/`:

- `switch_shows_all_staged_and_not_staged`: three radios; "All" shows the `gitChanges` list as
  before; "Staged" and "Not staged" show the `gitStatus` rows of their side.
- `counts_beside_each_choice`: a status with 2 staged, 3 not staged (one untracked) and 1
  conflicted → "Staged 3" and "Not staged 4"; `countsOf` gives the same.
- `rows_fetch_their_side`: opening a staged row calls `gitFileDiffSide(cwd, path, "staged")` and
  shows its hunks.
- `file_in_both_lists`: one entry with both marks appears in both lists.
- `renames_show_the_old_path`.
- `conflicts_say_so`: a conflicted entry shows "In conflict" and its diff comes from `gitFileDiff`.
- `ignored_entries_never_show`.
- `choice_is_kept_per_window`: a second Changes view starts on the last choice.
- `refresh_after_a_save`: a path in `cwd` turning clean in the registry reads the status again.
- `not_a_repository_hides_the_switch`.
- `all_keeps_the_old_view`: with "All", the 0.7.0 tests' rows and diff render as before.

## Steps

- [ ] Write the tests above in a sparse worktree; run `npm run --workspace app/ui test:run --
  tests/changes-staged`; they fail. Commit `test(P5-T13): …`.
- [ ] The switch, the side lists, the side diffs, the refresh.
- [ ] The tests pass; `cargo xtask check` passes; `ChangesView` within 16 KiB.
- [ ] `feat(P5-T13): …`.
